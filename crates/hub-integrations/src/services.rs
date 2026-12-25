//! Action models for Discord, Streamlabs and Twitch.

use crate::redact::public_text;
use crate::IntegrationError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Longest marker description that Twitch accepts.
const MAX_MARKER_CHARS: usize = 140;
/// Longest chat message that Twitch accepts.
const MAX_CHAT_CHARS: usize = 500;
/// Longest ad break for most Twitch channels.
const MAX_AD_SECONDS: u16 = 180;

pub(crate) fn required(name: &'static str, text: &str) -> Result<(), IntegrationError> {
    if text.trim().is_empty() {
        Err(IntegrationError::MissingField(name))
    } else {
        Ok(())
    }
}

fn at_most(name: &'static str, value: usize, max: usize) -> Result<(), IntegrationError> {
    if value > max {
        Err(IntegrationError::OutOfRange(name))
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceMode {
    PushToTalk,
    VoiceActivity,
}

/// `Debug` leaves out the channel, so that a log does not point to a private server.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DiscordAction {
    ToggleMute,
    SetMute {
        muted: bool,
    },
    ToggleDeafen,
    SetDeafen {
        deafened: bool,
    },
    /// `channel_id` points to a private server, so an export clears it and the next user
    /// has to pick a channel.
    SelectVoiceChannel {
        channel_id: String,
    },
    LeaveVoiceChannel,
    /// Switches between push-to-talk and voice activity.
    ToggleVoiceMode,
    SetVoiceMode {
        mode: VoiceMode,
    },
    /// Microphone volume, 0 to 100.
    SetInputVolume {
        percent: u8,
    },
    /// Speaker volume, 0 to 200.
    SetOutputVolume {
        percent: u8,
    },
}

impl DiscordAction {
    pub fn validate(&self) -> Result<(), IntegrationError> {
        match self {
            Self::SelectVoiceChannel { channel_id } => {
                required("channel_id", channel_id)?;
                channel_id
                    .parse::<u64>()
                    .map(|_| ())
                    .map_err(|_| IntegrationError::OutOfRange("channel_id"))
            }
            Self::SetInputVolume { percent } => at_most("percent", (*percent).into(), 100),
            Self::SetOutputVolume { percent } => at_most("percent", (*percent).into(), 200),
            Self::ToggleMute
            | Self::SetMute { .. }
            | Self::ToggleDeafen
            | Self::SetDeafen { .. }
            | Self::LeaveVoiceChannel
            | Self::ToggleVoiceMode
            | Self::SetVoiceMode { .. } => Ok(()),
        }
    }

    pub fn sanitized_for_export(&self) -> Self {
        match self {
            Self::SelectVoiceChannel { .. } => Self::SelectVoiceChannel {
                channel_id: String::new(),
            },
            other => other.clone(),
        }
    }
}

impl fmt::Debug for DiscordAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let public = serde_json::to_string(&self.sanitized_for_export()).map_err(|_| fmt::Error)?;
        write!(f, "DiscordAction({public})")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamlabsAction {
    SwitchScene { scene: String },
    ToggleStream,
    ToggleRecord,
    ToggleSourceMute { source: String },
    SetSourceVolume { source: String, percent: u8 },
}

impl StreamlabsAction {
    pub fn validate(&self) -> Result<(), IntegrationError> {
        match self {
            Self::SwitchScene { scene } => required("scene", scene),
            Self::ToggleSourceMute { source } => required("source", source),
            Self::SetSourceVolume { source, percent } => {
                required("source", source)?;
                at_most("percent", (*percent).into(), 100)
            }
            Self::ToggleStream | Self::ToggleRecord => Ok(()),
        }
    }

    pub fn sanitized_for_export(&self) -> Self {
        match self {
            Self::SwitchScene { scene } => Self::SwitchScene {
                scene: public_text(scene),
            },
            Self::ToggleSourceMute { source } => Self::ToggleSourceMute {
                source: public_text(source),
            },
            Self::SetSourceVolume { source, percent } => Self::SetSourceVolume {
                source: public_text(source),
                percent: *percent,
            },
            Self::ToggleStream | Self::ToggleRecord => self.clone(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TwitchAction {
    CreateMarker {
        #[serde(default)]
        description: String,
    },
    CreateClip,
    SendChatMessage {
        message: String,
    },
    RunAd {
        seconds: u16,
    },
    SnoozeNextAd,
}

impl fmt::Debug for TwitchAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TwitchAction(<redacted>)")
    }
}

impl TwitchAction {
    pub fn validate(&self) -> Result<(), IntegrationError> {
        match self {
            Self::CreateMarker { description } => {
                at_most("description", description.chars().count(), MAX_MARKER_CHARS)
            }
            Self::SendChatMessage { message } => {
                required("message", message)?;
                at_most("message", message.chars().count(), MAX_CHAT_CHARS)
            }
            Self::RunAd { seconds } if !(1..=MAX_AD_SECONDS).contains(seconds) => {
                Err(IntegrationError::OutOfRange("seconds"))
            }
            Self::RunAd { .. } | Self::CreateClip | Self::SnoozeNextAd => Ok(()),
        }
    }

    pub fn sanitized_for_export(&self) -> Self {
        match self {
            Self::CreateMarker { description } => Self::CreateMarker {
                description: public_text(description),
            },
            Self::SendChatMessage { message } => Self::SendChatMessage {
                message: public_text(message),
            },
            Self::CreateClip | Self::RunAd { .. } | Self::SnoozeNextAd => self.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IntegrationError::{MissingField, OutOfRange};

    #[test]
    fn discord_limits_are_checked() {
        let channel = |id: &str| DiscordAction::SelectVoiceChannel {
            channel_id: id.to_string(),
        };
        assert_eq!(channel("123456789012345678").validate(), Ok(()));
        assert_eq!(channel("").validate(), Err(MissingField("channel_id")));
        assert_eq!(channel("general").validate(), Err(OutOfRange("channel_id")));
        let input = |percent| DiscordAction::SetInputVolume { percent }.validate();
        let output = |percent| DiscordAction::SetOutputVolume { percent }.validate();
        assert_eq!((input(100), output(200)), (Ok(()), Ok(())));
        assert_eq!(input(101), Err(OutOfRange("percent")));
        assert_eq!(output(201), Err(OutOfRange("percent")));
    }

    #[test]
    fn twitch_limits_count_characters_not_bytes() {
        let chat = |message: String| TwitchAction::SendChatMessage { message }.validate();
        assert_eq!(chat("嗨".repeat(500)), Ok(()));
        assert_eq!(chat("嗨".repeat(501)), Err(OutOfRange("message")));
        assert_eq!(chat(" ".to_string()), Err(MissingField("message")));
        let marker = |description: String| TwitchAction::CreateMarker { description }.validate();
        assert_eq!(marker(String::new()), Ok(()));
        assert_eq!(marker("x".repeat(141)), Err(OutOfRange("description")));
        let ad = |seconds| TwitchAction::RunAd { seconds }.validate();
        assert_eq!((ad(1), ad(180)), (Ok(()), Ok(())));
        assert_eq!((ad(0), ad(181)), (Err(OutOfRange("seconds")), ad(0)));
    }

    #[test]
    fn exported_voice_channel_has_to_be_picked_again() {
        let action = DiscordAction::SelectVoiceChannel {
            channel_id: "123456789012345678".to_string(),
        };
        assert_eq!(
            action.sanitized_for_export().validate(),
            Err(MissingField("channel_id"))
        );
        assert_eq!(
            format!("{action:?}"),
            r#"DiscordAction({"type":"select_voice_channel","channel_id":""})"#
        );
    }
}
