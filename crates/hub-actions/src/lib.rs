//! Independent official-parity action plugins & Phase 2 external plugin slot.
//!
//! Balanced security model:
//! - Everyday desktop actions (audio, media, hotkeys, profile switching, brightness,
//!   standard URLs) execute directly with zero nagging prompts.
//! - External command launches or third-party scripts carry `RequiresImportConsent`
//!   so imported community profiles ask once in plain language before running.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ActionError {
    #[error("action blocked pending import consent: {0}")]
    ConsentRequired(String),
    #[error("action execution failed: {0}")]
    ExecutionFailed(String),
    /// The same with a text that is meant for people, in their language.
    #[error("{0}")]
    Told(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionSafetyClass {
    /// Everyday local hardware control — executes immediately without confirmation.
    EverydayDirect,
    /// External executable/script — works freely when created by the user,
    /// prompts once in plain language when imported from an untrusted shared profile.
    RequiresImportConsent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaCommand {
    PlayPause,
    NextTrack,
    PrevTrack,
    Stop,
    VolumeMute,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioTarget {
    DefaultOutput,
    DefaultInput,
    ForegroundApp,
    NamedApp(String),
    NamedEndpoint(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioOp {
    SetPercent(u8),
    StepPercent(i8),
    ToggleMute,
    SwitchDefaultOutput(String),
    /// To the second of these if the first one is in use, otherwise to the first.
    SwapDefaultOutput(String, String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerMode {
    #[default]
    Countdown,
    Pomodoro,
    /// Counts up from zero and never ends by itself.
    Stopwatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// One movement of a key or of the mouse, for a sequence. `at` is a place on the screens in pixels,
/// where the main one begins at 0, 0; without it the pointer stays where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputStep {
    /// Stays down until `KeyUp`, or until the sequence ends.
    KeyDown(String),
    KeyUp(String),
    Click {
        button: MouseButton,
        count: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[i32; 2]>,
    },
    ButtonDown {
        button: MouseButton,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[i32; 2]>,
    },
    ButtonUp {
        button: MouseButton,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[i32; 2]>,
    },
    MoveTo([i32; 2]),
    /// Notches of the wheel, up is positive.
    Wheel(i32),
}
impl InputStep {
    pub fn is_possible(&self) -> bool {
        let near = |at: &[i32; 2]| at.iter().all(|n| (-100_000..=100_000).contains(n));
        match self {
            Self::KeyDown(key) | Self::KeyUp(key) => (1..=16).contains(&key.len()),
            Self::Click { count, at, .. } => {
                (1..=3).contains(count) && at.as_ref().is_none_or(near)
            }
            Self::ButtonDown { at, .. } | Self::ButtonUp { at, .. } => at.as_ref().is_none_or(near),
            Self::MoveTo(at) => near(at),
            Self::Wheel(notches) => *notches != 0 && (-100..=100).contains(notches),
        }
    }
}

/// Which page of the same set of keys comes next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageStep {
    /// After the last one comes the first one, and the other way round.
    Next,
    Previous,
    First,
}
impl PageStep {
    /// Where it leads from `at`, one of `count`.
    pub fn from(self, at: usize, count: usize) -> usize {
        match self {
            Self::Next => (at + 1) % count,
            Self::Previous => (at + count - 1) % count,
            Self::First => 0,
        }
    }
}

fn default_flash_seconds() -> u8 {
    6
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionKind {
    Hotkey {
        keys: Vec<String>,
    },
    Media {
        command: MediaCommand,
    },
    Audio {
        target: AudioTarget,
        op: AudioOp,
    },
    LaunchApp {
        program: String,
        #[serde(default)]
        args: Vec<String>,
    },
    OpenUrl {
        url: String,
    },
    SwitchProfile {
        profile_id: String,
    },
    /// To another page of the set of keys that is in use.
    KeyPage {
        go: PageStep,
    },
    /// To another of the things that the screen dial shows by itself.
    DialPage {
        go: PageStep,
    },
    /// Of the screens of the computer, in percent.
    SetBrightness {
        level: u8,
    },
    StepBrightness {
        step: i8,
    },
    /// Types frequently used text directly via Unicode keyboard input.
    TypeText {
        text: String,
    },
    /// Starts, pauses, or resets a countdown or Pomodoro timer that flashes lights when done.
    Timer {
        seconds: u32,
        #[serde(default)]
        mode: TimerMode,
        #[serde(default = "default_flash_seconds")]
        flash_seconds: u8,
    },
    /// Switches off the screens and lights of the modules, until somebody touches one.
    ScreensOff,
    /// Two actions that take turns. For a single control only, neither in a sequence nor in itself.
    Alternate {
        first: Box<ActionKind>,
        second: Box<ActionKind>,
    },
    /// Reserved Phase 2 extension point (e.g., OBS / Stream Deck compatible plugins).
    ExternalPlugin {
        plugin_id: String,
        action: String,
        #[serde(default)]
        payload: serde_json::Value,
    },
}

impl ActionKind {
    pub fn safety_class(&self) -> ActionSafetyClass {
        match self {
            Self::LaunchApp { .. } | Self::ExternalPlugin { .. } => {
                ActionSafetyClass::RequiresImportConsent
            }
            Self::Alternate { first, second } => match first.safety_class() {
                ActionSafetyClass::EverydayDirect => second.safety_class(),
                asks => asks,
            },
            Self::Hotkey { .. }
            | Self::Media { .. }
            | Self::Audio { .. }
            | Self::OpenUrl { .. }
            | Self::SwitchProfile { .. }
            | Self::KeyPage { .. }
            | Self::DialPage { .. }
            | Self::SetBrightness { .. }
            | Self::StepBrightness { .. }
            | Self::TypeText { .. }
            | Self::ScreensOff
            | Self::Timer { .. } => ActionSafetyClass::EverydayDirect,
        }
    }

    /// Returns a privacy-scrubbed copy safe for sharing/exporting to public Git or community.
    pub fn sanitized_for_export(&self) -> Self {
        match self {
            Self::LaunchApp { program, args } => Self::LaunchApp {
                program: scrub_user_path(program),
                args: args.iter().map(|a| scrub_user_path(a)).collect(),
            },
            Self::TypeText { text } => Self::TypeText {
                text: scrub_user_path(text),
            },
            Self::Alternate { first, second } => Self::Alternate {
                first: first.sanitized_for_export().into(),
                second: second.sanitized_for_export().into(),
            },
            other => other.clone(),
        }
    }
}

fn scrub_user_path(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if let Some(pos) = lower.find("\\users\\") {
        let after = &raw[pos + 7..];
        if let Some(next_sep) = after.find('\\') {
            return format!("{}\\Users\\<user>{}", &raw[..pos], &after[next_sep..]);
        }
    }
    raw.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub executed: bool,
    pub summary: String,
}

/// Pluggable OS backend trait (Windows native implementation vs in-memory test double).
pub trait ActionBackend: Send {
    fn set_active_control(&mut self, _model: &str, _control_index: u8) {}
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError>;
    fn release_held_keys(&mut self, keys: &[String]);
    /// A single movement of a key or of the mouse.
    fn input(&mut self, _step: &InputStep) -> Result<(), ActionError> {
        Err(ActionError::Told(
            hub_lang::tr("這裡不能按住按鍵或動滑鼠").into(),
        ))
    }
}

#[derive(Debug, Default)]
pub struct RecordingBackend {
    pub executed: Vec<ActionKind>,
    pub released_keys: Vec<Vec<String>>,
    pub inputs: Vec<InputStep>,
}

impl ActionBackend for RecordingBackend {
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        self.executed.push(action.clone());
        Ok(ActionOutcome {
            executed: true,
            summary: format!("recorded {:?}", action.safety_class()),
        })
    }

    fn input(&mut self, step: &InputStep) -> Result<(), ActionError> {
        self.inputs.push(step.clone());
        Ok(())
    }

    fn release_held_keys(&mut self, keys: &[String]) {
        if !keys.is_empty() {
            self.released_keys.push(keys.to_vec());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safety_classification_balances_everyday_use_and_import_consent() {
        let media = ActionKind::Media {
            command: MediaCommand::PlayPause,
        };
        assert_eq!(media.safety_class(), ActionSafetyClass::EverydayDirect);

        let launch = ActionKind::LaunchApp {
            program: "C:\\Users\\alice\\Apps\\tool.exe".to_string(),
            args: vec![],
        };
        assert_eq!(
            launch.safety_class(),
            ActionSafetyClass::RequiresImportConsent
        );

        let scrubbed = launch.sanitized_for_export();
        assert_eq!(
            scrubbed,
            ActionKind::LaunchApp {
                program: "C:\\Users\\<user>\\Apps\\tool.exe".to_string(),
                args: vec![],
            }
        );
    }
}
