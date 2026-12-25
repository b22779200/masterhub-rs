//! Full sessions against an in-memory stand-in for the Discord app. No Discord is needed.

use hub_integrations::{
    ConnectionError, ConnectionState, DiscordAction, DiscordFrame, DiscordFrameDecoder, DiscordIpc,
    DiscordOpcode, DiscordRpcClient, IntegrationAction, IntegrationError, IntegrationPlugin,
    IntegrationRegistry, Secret, StreamlabsAction, VoiceMode, MAX_QUEUED_ACTIONS,
};
use serde_json::{json, Value};

const APP: &str = "100000000000000001";
const TOKEN: &str = "example-token";
const CHANNEL: &str = "100000000000000002";

/// Discord as described in its documentation, as far as these tests need it.
struct MockDiscord {
    decoder: DiscordFrameDecoder,
    muted: bool,
    deaf: bool,
    mode: &'static str,
    input: u64,
    output: u64,
    channel: Option<String>,
    forced_moves: usize,
    commands: Vec<Value>,
}

impl MockDiscord {
    fn new() -> Self {
        Self {
            decoder: DiscordFrameDecoder::new(),
            muted: false,
            deaf: false,
            mode: "VOICE_ACTIVITY",
            input: 100,
            output: 100,
            channel: None,
            forced_moves: 0,
            commands: Vec::new(),
        }
    }

    fn on_bytes(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.decoder.push(bytes);
        let mut out = Vec::new();
        while let Some(frame) = self.decoder.next_frame().unwrap() {
            let message: Value = serde_json::from_str(&frame.payload).unwrap();
            let answer = match frame.opcode {
                DiscordOpcode::Handshake => {
                    assert_eq!(message, json!({ "v": 1, "client_id": APP }));
                    ready()
                }
                DiscordOpcode::Frame => self.on_command(&message),
                other => panic!("unexpected {other:?}"),
            };
            out.extend(frame_bytes(DiscordOpcode::Frame, &answer));
        }
        out
    }

    fn on_command(&mut self, message: &Value) -> Value {
        self.commands.push(message.clone());
        let args = &message["args"];
        let result = match message["cmd"].as_str().unwrap() {
            "AUTHENTICATE" if args["access_token"] == TOKEN => {
                Ok(json!({ "user": { "username": "private-name" } }))
            }
            "AUTHENTICATE" => Err(4009),
            "GET_VOICE_SETTINGS" => Ok(self.settings()),
            "SET_VOICE_SETTINGS" => {
                self.muted = args["mute"].as_bool().unwrap_or(self.muted);
                self.deaf = args["deaf"].as_bool().unwrap_or(self.deaf);
                self.input = args["input"]["volume"].as_u64().unwrap_or(self.input);
                self.output = args["output"]["volume"].as_u64().unwrap_or(self.output);
                match args["mode"]["type"].as_str() {
                    Some("PUSH_TO_TALK") => self.mode = "PUSH_TO_TALK",
                    Some("VOICE_ACTIVITY") => self.mode = "VOICE_ACTIVITY",
                    Some(other) => panic!("unknown mode {other}"),
                    None => {}
                }
                Ok(self.settings())
            }
            "SELECT_VOICE_CHANNEL" => {
                let wanted = args["channel_id"].as_str().map(str::to_string);
                let forced = args["force"] == true;
                if wanted.is_some() && self.channel.is_some() && !forced {
                    Err(5003)
                } else {
                    self.forced_moves += usize::from(forced);
                    self.channel = wanted;
                    Ok(json!({ "name": "private-channel" }))
                }
            }
            other => panic!("unknown command {other}"),
        };
        let (evt, data) = match result {
            Ok(data) => (Value::Null, data),
            Err(code) => (
                json!("ERROR"),
                json!({ "code": code, "message": "private-text" }),
            ),
        };
        json!({ "cmd": message["cmd"], "evt": evt, "data": data, "nonce": message["nonce"] })
    }

    fn settings(&self) -> Value {
        json!({
            "mute": self.muted,
            "deaf": self.deaf,
            "mode": { "type": self.mode },
            "input": { "volume": self.input },
            "output": { "volume": self.output },
        })
    }
}

fn ready() -> Value {
    json!({ "cmd": "DISPATCH", "evt": "READY", "nonce": null, "data": { "v": 1 } })
}

fn frame_bytes(opcode: DiscordOpcode, payload: &Value) -> Vec<u8> {
    DiscordFrame::new(opcode, payload.to_string())
        .encode()
        .unwrap()
}

/// Moves bytes both ways, in small pieces, until neither side has anything to say.
fn pump(link: &mut DiscordIpc, discord: &mut MockDiscord) -> Result<(), ConnectionError> {
    loop {
        let bytes = link.take_outgoing()?;
        if bytes.is_empty() {
            return Ok(());
        }
        for piece in discord.on_bytes(&bytes).chunks(7) {
            link.receive(piece)?;
        }
    }
}

fn link(token: &str) -> DiscordIpc {
    let client = DiscordRpcClient::new(Some(Secret::new(token)));
    DiscordIpc::new(APP, client).unwrap()
}

fn connected() -> (DiscordIpc, MockDiscord) {
    let (mut link, mut discord) = (link(TOKEN), MockDiscord::new());
    link.opened();
    assert_eq!(link.client().state(), ConnectionState::Connecting);
    pump(&mut link, &mut discord).unwrap();
    assert_eq!(link.client().state(), ConnectionState::Ready);
    discord.commands.clear();
    (link, discord)
}

fn run(
    link: &mut DiscordIpc,
    discord: &mut MockDiscord,
    action: DiscordAction,
) -> Result<(), IntegrationError> {
    let id = link.client().execute(&IntegrationAction::Discord(action))?;
    pump(link, discord).unwrap();
    let result = link.client().next_result().expect("a result");
    assert_eq!(result.id, id);
    result.result
}

fn enter(channel: &str) -> DiscordAction {
    DiscordAction::SelectVoiceChannel {
        channel_id: channel.to_string(),
    }
}

#[test]
fn every_action_changes_what_it_says() {
    use DiscordAction::*;
    let (mut link, mut discord) = connected();
    let mut run = |action| {
        assert_eq!(run(&mut link, &mut discord, action), Ok(()));
        let now = &discord;
        (now.muted, now.deaf, now.mode, now.input, now.output)
    };
    let (open, talk) = ("VOICE_ACTIVITY", "PUSH_TO_TALK");
    assert_eq!(run(ToggleMute), (true, false, open, 100, 100));
    assert_eq!(run(ToggleMute), (false, false, open, 100, 100));
    assert_eq!(run(SetMute { muted: true }), (true, false, open, 100, 100));
    assert_eq!(run(ToggleDeafen), (true, true, open, 100, 100));
    assert_eq!(
        run(SetDeafen { deafened: false }),
        (true, false, open, 100, 100)
    );
    assert_eq!(run(ToggleVoiceMode), (true, false, talk, 100, 100));
    assert_eq!(run(ToggleVoiceMode), (true, false, open, 100, 100));
    let mode = VoiceMode::PushToTalk;
    assert_eq!(run(SetVoiceMode { mode }), (true, false, talk, 100, 100));
    assert_eq!(
        run(SetInputVolume { percent: 35 }),
        (true, false, talk, 35, 100)
    );
    assert_eq!(
        run(SetOutputVolume { percent: 150 }),
        (true, false, talk, 35, 150)
    );
}

#[test]
fn a_change_sends_only_the_field_it_means() {
    let (mut link, mut discord) = connected();
    run(&mut link, &mut discord, DiscordAction::ToggleMute).unwrap();
    let sent: Vec<_> = (discord.commands.iter())
        .map(|command| (command["cmd"].as_str().unwrap(), command["args"].clone()))
        .collect();
    assert_eq!(
        sent,
        [
            ("GET_VOICE_SETTINGS", json!({})),
            ("SET_VOICE_SETTINGS", json!({ "mute": true })),
        ]
    );
}

#[test]
fn force_is_used_only_after_discord_asks_for_it() {
    let (mut link, mut discord) = connected();
    assert_eq!(run(&mut link, &mut discord, enter(CHANNEL)), Ok(()));
    assert_eq!(discord.forced_moves, 0);
    let other = "100000000000000003";
    assert_eq!(run(&mut link, &mut discord, enter(other)), Ok(()));
    assert_eq!(discord.channel.as_deref(), Some(other));
    assert_eq!(discord.forced_moves, 1);
    let leave = DiscordAction::LeaveVoiceChannel;
    assert_eq!(run(&mut link, &mut discord, leave), Ok(()));
    assert_eq!(discord.channel, None);
}

#[test]
fn quick_presses_do_not_read_the_same_state() {
    let (mut link, mut discord) = connected();
    let press = IntegrationAction::Discord(DiscordAction::ToggleMute);
    for _ in 0..3 {
        link.client().execute(&press).unwrap();
    }
    assert_eq!(link.client().diagnostics().pending_actions, 3);
    pump(&mut link, &mut discord).unwrap();
    assert!(discord.muted);
    assert_eq!(discord.commands.len(), 6);
    assert_eq!(link.client().diagnostics().pending_actions, 0);
}

#[test]
fn a_refused_action_does_not_stop_the_next() {
    let (mut link, _) = connected();
    let press = IntegrationAction::Discord(DiscordAction::ToggleMute);
    link.client().execute(&press).unwrap();
    link.client().execute(&press).unwrap();
    link.take_outgoing().unwrap();
    // Without a nonce it belongs to the only open request.
    let refusal =
        json!({ "cmd": "DISPATCH", "evt": "ERROR", "nonce": null, "data": { "code": 4006 } });
    link.receive(&frame_bytes(DiscordOpcode::Frame, &refusal))
        .unwrap();
    let result = link.client().next_result().unwrap().result;
    assert_eq!(result, Err(IntegrationError::Rejected(4006)));
    assert!(!link.take_outgoing().unwrap().is_empty());
}

#[test]
fn a_missing_or_refused_token_needs_the_user() {
    let auth_failed = Err(IntegrationError::AuthFailed.into());
    let mut without = DiscordIpc::new(APP, DiscordRpcClient::new(None)).unwrap();
    for link in [&mut without, &mut link("old-token")] {
        link.opened();
        assert_eq!(pump(link, &mut MockDiscord::new()), auth_failed);
        link.closed();
        assert_eq!(link.client().state(), ConnectionState::AuthFailed);
        link.client().set_token(Some(Secret::new(TOKEN)));
        assert_eq!(link.client().state(), ConnectionState::Disconnected);
        link.opened();
        assert_eq!(pump(link, &mut MockDiscord::new()), Ok(()));
        assert_eq!(link.client().state(), ConnectionState::Ready);
    }
}

#[test]
fn close_codes_are_told_apart() {
    for (code, error, state) in [
        (
            4000,
            IntegrationError::AuthFailed.into(),
            ConnectionState::AuthFailed,
        ),
        (
            1000,
            ConnectionError::Closed(Some(1000)),
            ConnectionState::Disconnected,
        ),
    ] {
        let (mut link, _) = connected();
        let press = IntegrationAction::Discord(DiscordAction::ToggleMute);
        link.client().execute(&press).unwrap();
        let close = json!({ "code": code, "message": "private-text" });
        let result = link.receive(&frame_bytes(DiscordOpcode::Close, &close));
        assert_eq!(result, Err(error));
        assert_eq!(link.client().state(), state);
        let result = link.client().next_result().unwrap().result;
        assert_eq!(result, Err(IntegrationError::ConnectionLost));
        assert_eq!(link.take_outgoing(), Ok(Vec::new()));
    }
}

#[test]
fn pings_are_answered_with_the_same_data() {
    let (mut link, _) = connected();
    let data = json!({ "n": 7 });
    link.receive(&frame_bytes(DiscordOpcode::Ping, &data))
        .unwrap();
    assert_eq!(
        link.take_outgoing().unwrap(),
        frame_bytes(DiscordOpcode::Pong, &data)
    );
}

#[test]
fn unexpected_and_broken_messages_end_the_connection() {
    let frame = |text: &str| {
        DiscordFrame::new(DiscordOpcode::Frame, text)
            .encode()
            .unwrap()
    };
    for (bytes, expected) in [
        (frame("{"), IntegrationError::MalformedMessage.into()),
        (
            frame(r#"{"cmd":"GET_VOICE_SETTINGS","nonce":"999","data":{}}"#),
            IntegrationError::UnexpectedMessage.into(),
        ),
        (
            frame_bytes(DiscordOpcode::Handshake, &json!({})),
            ConnectionError::Protocol("handshake from the server"),
        ),
    ] {
        let (mut link, _) = connected();
        assert_eq!(link.receive(&bytes), Err(expected));
        assert_eq!(link.client().state(), ConnectionState::Disconnected);
        assert!(link.client().diagnostics().last_error.is_some());
    }
    // Events that nobody asked for are no reason to stop.
    let (mut link, _) = connected();
    let event = r#"{"cmd":"DISPATCH","evt":"VOICE_SETTINGS_UPDATE","data":{}}"#;
    link.receive(&frame(event)).unwrap();
    assert_eq!(link.client().state(), ConnectionState::Ready);
}

#[test]
fn a_newer_protocol_version_is_refused_before_the_token_goes_out() {
    let mut link = link(TOKEN);
    link.opened();
    link.take_outgoing().unwrap();
    let mut greeting = ready();
    greeting["data"]["v"] = 2.into();
    let result = link.receive(&frame_bytes(DiscordOpcode::Frame, &greeting));
    assert_eq!(result, Err(IntegrationError::UnsupportedVersion.into()));
    assert_eq!(link.take_outgoing(), Ok(Vec::new()));
}

#[test]
fn actions_are_checked_before_they_are_queued() {
    let (mut link, _) = connected();
    let client = link.client();
    let run = |client: &mut DiscordRpcClient, action| client.execute(&action);
    assert_eq!(
        run(client, IntegrationAction::Discord(enter("general"))),
        Err(IntegrationError::OutOfRange("channel_id"))
    );
    let foreign = IntegrationAction::Streamlabs(StreamlabsAction::ToggleStream);
    assert!(matches!(
        run(client, foreign),
        Err(IntegrationError::WrongService(_))
    ));
    let press = IntegrationAction::Discord(DiscordAction::ToggleMute);
    for _ in 0..=MAX_QUEUED_ACTIONS {
        run(client, press.clone()).unwrap();
    }
    assert_eq!(run(client, press.clone()), Err(IntegrationError::QueueFull));
    link.closed();
    assert_eq!(
        run(link.client(), press),
        Err(IntegrationError::NotReady(ConnectionState::Disconnected))
    );
    for id in ["", "my-app"] {
        assert!(DiscordIpc::new(id, DiscordRpcClient::new(None)).is_err());
    }
}

#[test]
fn nothing_private_shows_in_debug_or_diagnostics() {
    let mut link = link(TOKEN);
    let mut discord = MockDiscord::new();
    link.opened();
    let hello = link.take_outgoing().unwrap();
    // The token is now waiting to be sent.
    link.receive(&discord.on_bytes(&hello)).unwrap();
    let mut shown = format!("{link:?}");
    pump(&mut link, &mut discord).unwrap();
    let action = IntegrationAction::Discord(enter(CHANNEL));
    link.client().execute(&action).unwrap();
    shown += &format!("{action:?} {link:#?}");
    link.take_outgoing().unwrap();
    let refusal = json!({
        "cmd": "SELECT_VOICE_CHANNEL",
        "evt": "ERROR",
        "nonce": null,
        "data": { "code": 4005, "message": format!("private-text {CHANNEL}") },
    });
    let frame = DiscordFrame::new(DiscordOpcode::Frame, refusal.to_string());
    link.receive(&frame.encode().unwrap()).unwrap();
    let result = link.client().next_result();
    let diagnostics = link.client().diagnostics();
    shown += &format!("{frame:?} {result:?} {diagnostics:?}");
    shown += &serde_json::to_string(&diagnostics).unwrap();
    for private in [TOKEN, CHANNEL, APP, "private"] {
        assert!(!shown.contains(private), "{private} in {shown}");
    }
}

#[test]
fn the_client_fits_the_registry() {
    let mut registry = IntegrationRegistry::new();
    registry.register(Box::new(DiscordRpcClient::new(None)));
    let press = IntegrationAction::Discord(DiscordAction::ToggleMute);
    assert_eq!(
        registry.execute(&press),
        Err(IntegrationError::NotReady(ConnectionState::Disconnected))
    );
}
