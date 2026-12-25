//! JSON messages: `{"cmd", "args", "nonce"}` out, `{"cmd", "evt", "data", "nonce"}` in.

use crate::session::{Answer, Next, Protocol};
use crate::{DiscordAction, IntegrationError, VoiceMode};
use serde::Deserialize;
use serde_json::{json, Value};

/// The user is in another voice channel. Discord then wants `force` for the move.
const ALREADY_IN_CHANNEL: u16 = 5003;

pub(super) enum Incoming {
    Ready {
        version: u64,
    },
    Answer {
        nonce: Option<u64>,
        answer: Answer,
    },
    /// Events. This client asks for none.
    Other,
}

#[derive(Deserialize)]
struct Envelope {
    cmd: String,
    evt: Option<String>,
    nonce: Option<String>,
    #[serde(default)]
    data: Value,
}

/// Keeps nothing of a text that Discord sends, because it holds names and channels.
pub(super) fn decode(text: &str) -> Result<Incoming, IntegrationError> {
    const MALFORMED: IntegrationError = IntegrationError::MalformedMessage;
    let Envelope {
        cmd,
        evt,
        nonce,
        data,
    } = serde_json::from_str(text).map_err(|_| MALFORMED)?;
    let is_error = evt.as_deref() == Some("ERROR");
    if cmd == "DISPATCH" && !is_error {
        return Ok(match evt.as_deref() {
            Some("READY") => Incoming::Ready {
                version: data["v"].as_u64().ok_or(MALFORMED)?,
            },
            _ => Incoming::Other,
        });
    }
    let nonce = match nonce {
        Some(nonce) => Some(
            nonce
                .parse()
                .map_err(|_| IntegrationError::UnexpectedMessage)?,
        ),
        None => None,
    };
    let answer = if is_error {
        let code = data["code"].as_u64().and_then(|code| code.try_into().ok());
        Err(IntegrationError::Rejected(code.ok_or(MALFORMED)?))
    } else {
        Ok(data)
    };
    Ok(Incoming::Answer { nonce, answer })
}

pub(crate) struct Command {
    name: &'static str,
    args: Value,
}

impl Command {
    pub(super) fn authenticate(token: &str) -> Self {
        Self {
            name: "AUTHENTICATE",
            args: json!({ "access_token": token }),
        }
    }

    fn set(settings: Value) -> Self {
        Self {
            name: "SET_VOICE_SETTINGS",
            args: settings,
        }
    }
}

/// A setting that has to be read before it can be switched.
pub(crate) enum Toggle {
    Mute,
    Deafen,
    Mode,
}

pub(crate) enum Step {
    Done,
    Read(Toggle),
    EnterChannel(String),
}

pub(crate) struct Rpc;

impl Protocol for Rpc {
    type Action = DiscordAction;
    type Request = Command;
    type Step = Step;

    fn start(action: DiscordAction) -> (Command, Step) {
        let toggle = |what| {
            let command = Command {
                name: "GET_VOICE_SETTINGS",
                args: json!({}),
            };
            (command, Step::Read(what))
        };
        let settings = match action {
            DiscordAction::ToggleMute => return toggle(Toggle::Mute),
            DiscordAction::ToggleDeafen => return toggle(Toggle::Deafen),
            DiscordAction::ToggleVoiceMode => return toggle(Toggle::Mode),
            DiscordAction::SelectVoiceChannel { channel_id } => {
                let command = Command {
                    name: "SELECT_VOICE_CHANNEL",
                    args: json!({ "channel_id": channel_id }),
                };
                return (command, Step::EnterChannel(channel_id));
            }
            DiscordAction::LeaveVoiceChannel => {
                let command = Command {
                    name: "SELECT_VOICE_CHANNEL",
                    args: json!({ "channel_id": null }),
                };
                return (command, Step::Done);
            }
            DiscordAction::SetMute { muted } => json!({ "mute": muted }),
            DiscordAction::SetDeafen { deafened } => json!({ "deaf": deafened }),
            DiscordAction::SetVoiceMode { mode } => mode_setting(mode),
            DiscordAction::SetInputVolume { percent } => json!({ "input": { "volume": percent } }),
            DiscordAction::SetOutputVolume { percent } => {
                json!({ "output": { "volume": percent } })
            }
        };
        (Command::set(settings), Step::Done)
    }

    fn next(step: Step, answer: Answer) -> Result<Next<Self>, IntegrationError> {
        const MALFORMED: IntegrationError = IntegrationError::MalformedMessage;
        let current = match (step, answer) {
            // Pressing the key for a channel is the wish to be moved there.
            (Step::EnterChannel(id), Err(IntegrationError::Rejected(ALREADY_IN_CHANNEL))) => {
                let command = Command {
                    name: "SELECT_VOICE_CHANNEL",
                    args: json!({ "channel_id": id, "force": true }),
                };
                return Ok(Next::Send(command, Step::Done));
            }
            (_, Err(error)) => return Err(error),
            (Step::Done | Step::EnterChannel(_), Ok(_)) => return Ok(Next::Done),
            (Step::Read(what), Ok(current)) => (what, current),
        };
        let settings = match current {
            (Toggle::Mute, now) => json!({ "mute": !now["mute"].as_bool().ok_or(MALFORMED)? }),
            (Toggle::Deafen, now) => json!({ "deaf": !now["deaf"].as_bool().ok_or(MALFORMED)? }),
            (Toggle::Mode, now) => mode_setting(match now["mode"]["type"].as_str() {
                Some("PUSH_TO_TALK") => VoiceMode::VoiceActivity,
                Some("VOICE_ACTIVITY") => VoiceMode::PushToTalk,
                _ => return Err(MALFORMED),
            }),
        };
        Ok(Next::Send(Command::set(settings), Step::Done))
    }

    fn encode(command: Command, id: u64) -> String {
        json!({ "cmd": command.name, "args": command.args, "nonce": id.to_string() }).to_string()
    }
}

fn mode_setting(mode: VoiceMode) -> Value {
    let name = match mode {
        VoiceMode::PushToTalk => "PUSH_TO_TALK",
        VoiceMode::VoiceActivity => "VOICE_ACTIVITY",
    };
    json!({ "mode": { "type": name } })
}
