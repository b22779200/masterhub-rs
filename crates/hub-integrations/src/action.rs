use crate::{DiscordAction, IntegrationError, ObsAction, StreamlabsAction, TwitchAction};
use hub_actions::{ActionKind, ActionSafetyClass};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationKind {
    Obs,
    Discord,
    Streamlabs,
    Twitch,
}

impl IntegrationKind {
    /// The `plugin_id` used in [`ActionKind::ExternalPlugin`].
    pub fn plugin_id(self) -> &'static str {
        match self {
            Self::Obs => "obs",
            Self::Discord => "discord",
            Self::Streamlabs => "streamlabs",
            Self::Twitch => "twitch",
        }
    }
}

/// One action of any supported service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "service", content = "action", rename_all = "snake_case")]
pub enum IntegrationAction {
    Obs(ObsAction),
    Discord(DiscordAction),
    Streamlabs(StreamlabsAction),
    Twitch(TwitchAction),
}

impl IntegrationAction {
    pub fn kind(&self) -> IntegrationKind {
        match self {
            Self::Obs(_) => IntegrationKind::Obs,
            Self::Discord(_) => IntegrationKind::Discord,
            Self::Streamlabs(_) => IntegrationKind::Streamlabs,
            Self::Twitch(_) => IntegrationKind::Twitch,
        }
    }

    /// Always asks once after an import: every one of these acts in another app or account,
    /// and many are seen by an audience.
    pub fn safety_class(&self) -> ActionSafetyClass {
        ActionSafetyClass::RequiresImportConsent
    }

    pub fn validate(&self) -> Result<(), IntegrationError> {
        match self {
            Self::Obs(action) => action.validate(),
            Self::Discord(action) => action.validate(),
            Self::Streamlabs(action) => action.validate(),
            Self::Twitch(action) => action.validate(),
        }
    }

    /// Copy for sharing: the action type and public fields such as scene names.
    ///
    /// A text field that looks like it holds a path or credential becomes [`crate::REDACTED`].
    pub fn sanitized_for_export(&self) -> Self {
        match self {
            Self::Obs(action) => Self::Obs(action.sanitized_for_export()),
            Self::Discord(action) => Self::Discord(action.sanitized_for_export()),
            Self::Streamlabs(action) => Self::Streamlabs(action.sanitized_for_export()),
            Self::Twitch(action) => Self::Twitch(action.sanitized_for_export()),
        }
    }

    /// The form that a key binding in a profile stores.
    pub fn to_action_kind(&self) -> Result<ActionKind, serde_json::Error> {
        let mut payload = match self {
            Self::Obs(action) => serde_json::to_value(action),
            Self::Discord(action) => serde_json::to_value(action),
            Self::Streamlabs(action) => serde_json::to_value(action),
            Self::Twitch(action) => serde_json::to_value(action),
        }?;
        let action = match payload["type"].take() {
            Value::String(name) => name,
            _ => String::new(),
        };
        if let Value::Object(fields) = &mut payload {
            fields.remove("type");
        }
        Ok(ActionKind::ExternalPlugin {
            plugin_id: self.kind().plugin_id().to_string(),
            action,
            payload,
        })
    }

    /// Reads back [`Self::to_action_kind`]. Payload fields that the action does not know,
    /// for example a password in a hand-edited profile, are dropped.
    pub fn from_action_kind(kind: &ActionKind) -> Result<Self, IntegrationError> {
        let ActionKind::ExternalPlugin {
            plugin_id,
            action,
            payload,
        } = kind
        else {
            return Err(IntegrationError::UnknownAction);
        };
        let mut fields = match payload {
            Value::Object(fields) => fields.clone(),
            Value::Null => serde_json::Map::new(),
            _ => return Err(IntegrationError::UnknownAction),
        };
        fields.insert("type".to_string(), action.as_str().into());
        serde_json::from_value(json!({ "service": plugin_id, "action": fields }))
            .map_err(|_| IntegrationError::UnknownAction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyModifiers, Visibility, VoiceMode, REDACTED};

    /// Every action, with `text` in every free-text field.
    fn all_actions(text: &str) -> Vec<IntegrationAction> {
        let text = || text.to_string();
        let obs = [
            ObsAction::SetProgramScene { scene: text() },
            ObsAction::SetPreviewScene { scene: text() },
            ObsAction::TriggerTransition,
            ObsAction::StartStream,
            ObsAction::StopStream,
            ObsAction::ToggleStream,
            ObsAction::StartRecord,
            ObsAction::StopRecord,
            ObsAction::ToggleRecord,
            ObsAction::PauseRecord,
            ObsAction::ResumeRecord,
            ObsAction::ToggleRecordPause,
            ObsAction::StartReplayBuffer,
            ObsAction::StopReplayBuffer,
            ObsAction::ToggleReplayBuffer,
            ObsAction::SaveReplayBuffer,
            ObsAction::StartVirtualCam,
            ObsAction::StopVirtualCam,
            ObsAction::ToggleVirtualCam,
            ObsAction::ToggleInputMute { input: text() },
            ObsAction::SetInputMute {
                input: text(),
                muted: true,
            },
            ObsAction::SetInputVolume {
                input: text(),
                db: -6.5,
            },
            ObsAction::AdjustInputVolume {
                input: text(),
                delta_db: 1.0,
            },
            ObsAction::SetSceneItemVisibility {
                scene: text(),
                source: text(),
                visibility: Visibility::Toggle,
            },
            ObsAction::TriggerHotkeyByName { name: text() },
            ObsAction::TriggerHotkeyByKeys {
                key_id: text(),
                modifiers: KeyModifiers::default(),
            },
        ];
        let discord = [
            DiscordAction::ToggleMute,
            DiscordAction::SetMute { muted: true },
            DiscordAction::ToggleDeafen,
            DiscordAction::SetDeafen { deafened: false },
            DiscordAction::SelectVoiceChannel { channel_id: text() },
            DiscordAction::LeaveVoiceChannel,
            DiscordAction::ToggleVoiceMode,
            DiscordAction::SetVoiceMode {
                mode: VoiceMode::PushToTalk,
            },
            DiscordAction::SetInputVolume { percent: 80 },
            DiscordAction::SetOutputVolume { percent: 120 },
        ];
        let streamlabs = [
            StreamlabsAction::SwitchScene { scene: text() },
            StreamlabsAction::ToggleStream,
            StreamlabsAction::ToggleRecord,
            StreamlabsAction::ToggleSourceMute { source: text() },
            StreamlabsAction::SetSourceVolume {
                source: text(),
                percent: 50,
            },
        ];
        let twitch = [
            TwitchAction::CreateMarker {
                description: text(),
            },
            TwitchAction::CreateClip,
            TwitchAction::SendChatMessage { message: text() },
            TwitchAction::RunAd { seconds: 60 },
            TwitchAction::SnoozeNextAd,
        ];
        (obs.map(IntegrationAction::Obs).into_iter())
            .chain(discord.map(IntegrationAction::Discord))
            .chain(streamlabs.map(IntegrationAction::Streamlabs))
            .chain(twitch.map(IntegrationAction::Twitch))
            .collect()
    }

    #[test]
    fn every_action_survives_json_and_profile_bindings() {
        for action in all_actions("Scene 1") {
            let json = serde_json::to_string(&action).unwrap();
            assert_eq!(
                serde_json::from_str::<IntegrationAction>(&json).unwrap(),
                action
            );
            let bound = action.to_action_kind().unwrap();
            assert_eq!(IntegrationAction::from_action_kind(&bound), Ok(action));
        }
    }

    #[test]
    fn the_stored_form_is_stable() {
        let action = IntegrationAction::Obs(ObsAction::SetProgramScene {
            scene: "開場".to_string(),
        });
        assert_eq!(
            serde_json::to_value(&action).unwrap(),
            json!({ "service": "obs", "action": { "type": "set_program_scene", "scene": "開場" } })
        );
        assert_eq!(
            action.to_action_kind().unwrap(),
            ActionKind::ExternalPlugin {
                plugin_id: "obs".to_string(),
                action: "set_program_scene".to_string(),
                payload: json!({ "scene": "開場" }),
            }
        );
    }

    #[test]
    fn every_action_needs_import_consent_in_both_forms() {
        for action in all_actions("x") {
            let expected = ActionSafetyClass::RequiresImportConsent;
            assert_eq!(action.safety_class(), expected);
            assert_eq!(action.to_action_kind().unwrap().safety_class(), expected);
        }
    }

    #[test]
    fn export_hides_private_text_in_every_field_of_every_action() {
        for private in [
            "C:\\Users\\example\\AppData\\obs.json",
            "oauth:abc",
            "obsws://127.0.0.1:4455/abc",
        ] {
            for action in all_actions(private) {
                let json = serde_json::to_string(&action.sanitized_for_export()).unwrap();
                for part in ["example", "abc", "AppData"] {
                    assert!(!json.contains(part), "{json}");
                }
            }
        }
        let name = IntegrationAction::Obs(ObsAction::ToggleInputMute {
            input: "~/mic".to_string(),
        });
        let json = serde_json::to_string(&name.sanitized_for_export()).unwrap();
        assert!(json.contains(REDACTED));
    }

    #[test]
    fn export_keeps_action_types_and_public_names() {
        for action in all_actions("Scene 1") {
            let clean = action.sanitized_for_export();
            if let IntegrationAction::Discord(DiscordAction::SelectVoiceChannel { channel_id }) =
                clean
            {
                assert_eq!(channel_id, "");
            } else {
                assert_eq!(clean, action);
            }
        }
    }

    #[test]
    fn unknown_payload_fields_are_dropped_and_unknown_actions_refused() {
        let kind = |plugin: &str, action: &str, payload| ActionKind::ExternalPlugin {
            plugin_id: plugin.to_string(),
            action: action.to_string(),
            payload,
        };
        let smuggled = kind(
            "obs",
            "set_program_scene",
            json!({ "scene": "Live", "password": "hunter2" }),
        );
        let action = IntegrationAction::from_action_kind(&smuggled).unwrap();
        let bound = serde_json::to_string(&action.to_action_kind().unwrap()).unwrap();
        assert!(!bound.contains("hunter2") && bound.contains("Live"));

        assert!(
            IntegrationAction::from_action_kind(&kind("obs", "start_stream", json!(null))).is_ok()
        );
        for bad in [
            kind("other", "start_stream", json!({})),
            kind("obs", "format_disk", json!({})),
            kind("obs", "set_program_scene", json!({})),
            kind("obs", "start_stream", json!([1])),
            ActionKind::SetBrightness { level: 1 },
        ] {
            assert_eq!(
                IntegrationAction::from_action_kind(&bad),
                Err(IntegrationError::UnknownAction)
            );
        }
    }
}
