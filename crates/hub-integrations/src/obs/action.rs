use super::message::Request;
use crate::redact::public_text;
use crate::services::required;
use crate::IntegrationError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Range that OBS accepts for a volume.
pub const MIN_VOLUME_DB: f64 = -100.0;
pub const MAX_VOLUME_DB: f64 = 26.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Show,
    Hide,
    Toggle,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    /// macOS only.
    pub command: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ObsAction {
    SetProgramScene {
        scene: String,
    },
    /// Needs studio mode.
    SetPreviewScene {
        scene: String,
    },
    /// Sends the preview to the program output. Needs studio mode.
    TriggerTransition,
    StartStream,
    StopStream,
    ToggleStream,
    StartRecord,
    StopRecord,
    ToggleRecord,
    PauseRecord,
    ResumeRecord,
    ToggleRecordPause,
    StartReplayBuffer,
    StopReplayBuffer,
    ToggleReplayBuffer,
    /// The replay buffer must be running.
    SaveReplayBuffer,
    StartVirtualCam,
    StopVirtualCam,
    ToggleVirtualCam,
    ToggleInputMute {
        input: String,
    },
    SetInputMute {
        input: String,
        muted: bool,
    },
    SetInputVolume {
        input: String,
        db: f64,
    },
    /// One knob step. Stops at 0 dB, the top of the OBS mixer slider, so that turning a knob
    /// too far cannot boost the sound.
    AdjustInputVolume {
        input: String,
        delta_db: f64,
    },
    SetSceneItemVisibility {
        scene: String,
        source: String,
        visibility: Visibility,
    },
    TriggerHotkeyByName {
        name: String,
    },
    /// `key_id` is an OBS key name such as `OBS_KEY_F13`.
    TriggerHotkeyByKeys {
        key_id: String,
        #[serde(default)]
        modifiers: KeyModifiers,
    },
}

/// What to do with the response to the request in progress.
pub(super) enum Step {
    /// The action is complete.
    Done,
    ReadVolume {
        input: String,
        delta_db: f64,
    },
    FindItem {
        scene: String,
        visibility: Visibility,
    },
    ReadItemVisibility {
        scene: String,
        item_id: u64,
    },
}

impl ObsAction {
    pub fn validate(&self) -> Result<(), IntegrationError> {
        match self {
            Self::SetProgramScene { scene } | Self::SetPreviewScene { scene } => {
                required("scene", scene)
            }
            Self::ToggleInputMute { input } | Self::SetInputMute { input, .. } => {
                required("input", input)
            }
            Self::SetInputVolume { input, db } => {
                required("input", input)?;
                in_range("db", *db, MIN_VOLUME_DB, MAX_VOLUME_DB)
            }
            Self::AdjustInputVolume { input, delta_db } => {
                required("input", input)?;
                in_range("delta_db", *delta_db, MIN_VOLUME_DB, -MIN_VOLUME_DB)
            }
            Self::SetSceneItemVisibility { scene, source, .. } => {
                required("scene", scene)?;
                required("source", source)
            }
            Self::TriggerHotkeyByName { name } => required("name", name),
            Self::TriggerHotkeyByKeys { key_id, .. } => required("key_id", key_id),
            Self::TriggerTransition
            | Self::StartStream
            | Self::StopStream
            | Self::ToggleStream
            | Self::StartRecord
            | Self::StopRecord
            | Self::ToggleRecord
            | Self::PauseRecord
            | Self::ResumeRecord
            | Self::ToggleRecordPause
            | Self::StartReplayBuffer
            | Self::StopReplayBuffer
            | Self::ToggleReplayBuffer
            | Self::SaveReplayBuffer
            | Self::StartVirtualCam
            | Self::StopVirtualCam
            | Self::ToggleVirtualCam => Ok(()),
        }
    }

    pub fn sanitized_for_export(&self) -> Self {
        let mut copy = self.clone();
        for text in copy.text_fields() {
            *text = public_text(text);
        }
        copy
    }

    fn text_fields(&mut self) -> Vec<&mut String> {
        match self {
            Self::SetProgramScene { scene } | Self::SetPreviewScene { scene } => vec![scene],
            Self::ToggleInputMute { input }
            | Self::SetInputMute { input, .. }
            | Self::SetInputVolume { input, .. }
            | Self::AdjustInputVolume { input, .. } => vec![input],
            Self::SetSceneItemVisibility { scene, source, .. } => vec![scene, source],
            Self::TriggerHotkeyByName { name } => vec![name],
            Self::TriggerHotkeyByKeys { key_id, .. } => vec![key_id],
            Self::TriggerTransition
            | Self::StartStream
            | Self::StopStream
            | Self::ToggleStream
            | Self::StartRecord
            | Self::StopRecord
            | Self::ToggleRecord
            | Self::PauseRecord
            | Self::ResumeRecord
            | Self::ToggleRecordPause
            | Self::StartReplayBuffer
            | Self::StopReplayBuffer
            | Self::ToggleReplayBuffer
            | Self::SaveReplayBuffer
            | Self::StartVirtualCam
            | Self::StopVirtualCam
            | Self::ToggleVirtualCam => vec![],
        }
    }

    /// The first request of the action.
    pub(super) fn start(self) -> (Request, Step) {
        let (name, data) = match self {
            Self::AdjustInputVolume { input, delta_db } => {
                let request = Request::new("GetInputVolume", json!({ "inputName": input }));
                return (request, Step::ReadVolume { input, delta_db });
            }
            Self::SetSceneItemVisibility {
                scene,
                source,
                visibility,
            } => {
                let data = json!({ "sceneName": scene, "sourceName": source });
                let request = Request::new("GetSceneItemId", data);
                return (request, Step::FindItem { scene, visibility });
            }
            Self::SetProgramScene { scene } => {
                ("SetCurrentProgramScene", json!({ "sceneName": scene }))
            }
            Self::SetPreviewScene { scene } => {
                ("SetCurrentPreviewScene", json!({ "sceneName": scene }))
            }
            Self::TriggerTransition => ("TriggerStudioModeTransition", Value::Null),
            Self::StartStream => ("StartStream", Value::Null),
            Self::StopStream => ("StopStream", Value::Null),
            Self::ToggleStream => ("ToggleStream", Value::Null),
            Self::StartRecord => ("StartRecord", Value::Null),
            Self::StopRecord => ("StopRecord", Value::Null),
            Self::ToggleRecord => ("ToggleRecord", Value::Null),
            Self::PauseRecord => ("PauseRecord", Value::Null),
            Self::ResumeRecord => ("ResumeRecord", Value::Null),
            Self::ToggleRecordPause => ("ToggleRecordPause", Value::Null),
            Self::StartReplayBuffer => ("StartReplayBuffer", Value::Null),
            Self::StopReplayBuffer => ("StopReplayBuffer", Value::Null),
            Self::ToggleReplayBuffer => ("ToggleReplayBuffer", Value::Null),
            Self::SaveReplayBuffer => ("SaveReplayBuffer", Value::Null),
            Self::StartVirtualCam => ("StartVirtualCam", Value::Null),
            Self::StopVirtualCam => ("StopVirtualCam", Value::Null),
            Self::ToggleVirtualCam => ("ToggleVirtualCam", Value::Null),
            Self::ToggleInputMute { input } => ("ToggleInputMute", json!({ "inputName": input })),
            Self::SetInputMute { input, muted } => (
                "SetInputMute",
                json!({ "inputName": input, "inputMuted": muted }),
            ),
            Self::SetInputVolume { input, db } => (
                "SetInputVolume",
                json!({ "inputName": input, "inputVolumeDb": db }),
            ),
            Self::TriggerHotkeyByName { name } => {
                ("TriggerHotkeyByName", json!({ "hotkeyName": name }))
            }
            Self::TriggerHotkeyByKeys { key_id, modifiers } => (
                "TriggerHotkeyByKeySequence",
                json!({ "keyId": key_id, "keyModifiers": modifiers }),
            ),
        };
        (Request::new(name, data), Step::Done)
    }
}

impl Step {
    /// Uses a successful response; returns the next request, or `None` when finished.
    pub(super) fn next(self, data: &Value) -> Result<Option<(Request, Step)>, IntegrationError> {
        const MALFORMED: IntegrationError = IntegrationError::MalformedMessage;
        match self {
            Self::Done => Ok(None),
            Self::ReadVolume { input, delta_db } => {
                let current = data["inputVolumeDb"].as_f64().ok_or(MALFORMED)?;
                let current = current.clamp(MIN_VOLUME_DB, MAX_VOLUME_DB);
                // An input that is already boosted is not pulled down to 0 dB.
                let db = (current + delta_db).clamp(MIN_VOLUME_DB, current.max(0.0));
                let set = ObsAction::SetInputVolume { input, db };
                Ok(Some(set.start()))
            }
            Self::FindItem { scene, visibility } => {
                let item_id = data["sceneItemId"].as_u64().ok_or(MALFORMED)?;
                Ok(Some(match visibility {
                    Visibility::Show => show_item(&scene, item_id, true),
                    Visibility::Hide => show_item(&scene, item_id, false),
                    Visibility::Toggle => (
                        Request::new(
                            "GetSceneItemEnabled",
                            json!({ "sceneName": scene, "sceneItemId": item_id }),
                        ),
                        Self::ReadItemVisibility { scene, item_id },
                    ),
                }))
            }
            Self::ReadItemVisibility { scene, item_id } => {
                let shown = data["sceneItemEnabled"].as_bool().ok_or(MALFORMED)?;
                Ok(Some(show_item(&scene, item_id, !shown)))
            }
        }
    }
}

fn show_item(scene: &str, item_id: u64, shown: bool) -> (Request, Step) {
    let data = json!({
        "sceneName": scene,
        "sceneItemId": item_id,
        "sceneItemEnabled": shown,
    });
    (Request::new("SetSceneItemEnabled", data), Step::Done)
}

/// Also refuses NaN.
fn in_range(name: &'static str, value: f64, min: f64, max: f64) -> Result<(), IntegrationError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(IntegrationError::OutOfRange(name))
    }
}
