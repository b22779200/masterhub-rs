//! Lightweight flow dispatcher, atomic dual-backup profile store, and anti-stuck-key guard.
//!
//! Strictly decoupled from USB HID details: routes semantic `ControlEvent`s to `ActionKind`s.

use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome, AudioOp};
use hub_macros::{ActionSequence, CancelToken, RunStatus, SequenceRunner, SequenceStep, Snippet};
mod gestures;
mod playback;
pub use gestures::{DetectedPress, GestureDetector, DOUBLE_PRESS_WINDOW, LONG_PRESS_DURATION};
use hub_hal::ModuleModel;
use hub_modules::{ControlEvent, ControlId};
pub use playback::{BindingAction, PlaybackControl, StepReport};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FlowError {
    #[error("profile store io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("profile json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("action error: {0}")]
    Action(#[from] ActionError),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub model: ModuleModel,
    pub control_index: u8,
    pub label: String,
    pub action: BindingAction,
    /// True only for imported untrusted community actions that need one-time user consent.
    #[serde(default)]
    pub awaiting_import_consent: bool,
    /// The user's own picture for a key with a screen: the name of a file that the engine keeps.
    /// Without one the screen shows the usual picture of the action. Never shared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// Whether the picture on the key, usual or own, leaves out the name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_name: bool,
    /// How the user wants the picture on the key to look, where it is not the usual way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<FaceStyle>,
    /// Which movement of a knob, dial or roller this is for. Without it, for every movement that has
    /// no binding of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gesture: Option<Gesture>,
    /// The user's own picture that a screen dial shows for a moment after this movement. Without one
    /// it shows the usual picture of the action. Kept like `picture`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_picture: Option<String>,
    /// Optional alternate picture shown when this key's live state is active (for example, muted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_picture: Option<String>,
    /// For turning a knob that has several uses, pressing it brings the next one: which use this is
    /// for, counted from 0.
    #[serde(default, skip_serializing_if = "is_first")]
    pub mode: u8,
}

/// Everything that is left out stays as usual.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceStyle {
    /// The name of an icon of the console.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The colour behind it: six hexadecimal digits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<NameSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<NamePlace>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameSize {
    Small,
    Large,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamePlace {
    Top,
    /// In the middle, without an icon.
    Only,
}
impl FaceStyle {
    pub fn is_possible(&self) -> bool {
        let icon = |name: &String| {
            let plain = |b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-');
            (1..=32).contains(&name.len()) && name.bytes().all(plain)
        };
        let back = |color: &String| {
            let digit = |b| matches!(b, b'0'..=b'9' | b'a'..=b'f');
            color.len() == 6 && color.bytes().all(digit)
        };
        self.icon.as_ref().is_none_or(icon) && self.back.as_ref().is_none_or(back)
    }
}

fn is_first(mode: &u8) -> bool {
    *mode == 0
}
impl Binding {
    /// Whether it belongs to one use of a knob only.
    pub fn turns(&self) -> bool {
        matches!(self.gesture, Some(Gesture::Increase | Gesture::Decrease))
    }
}

/// The movements that can do different things on one control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// A knob to the right, a roller up.
    Increase,
    /// A knob to the left, a roller down.
    Decrease,
    Press,
    /// Holding a key or knob press down past the long-press threshold.
    LongPress,
    /// Two quick presses within the double-press window.
    DoublePress,
    /// Turning a knob while it is held down.
    HoldIncrease,
    HoldDecrease,
}
impl Gesture {
    pub fn exists_on(self, model: &ModuleModel) -> bool {
        match model {
            ModuleModel::M4315 => matches!(self, Self::LongPress | Self::DoublePress),
            ModuleModel::M003K | ModuleModel::M131E => true,
            ModuleModel::M032LE => matches!(self, Self::Increase | Self::Decrease),
            _ => false,
        }
    }

    /// Only does what it is set to, never what the whole knob does.
    pub fn is_held(self) -> bool {
        matches!(self, Self::HoldIncrease | Self::HoldDecrease)
    }

    pub fn of(event: &ControlEvent) -> Option<Self> {
        match event {
            ControlEvent::EncoderPress(_) => Some(Self::Press),
            ControlEvent::EncoderRotate { delta, .. } | ControlEvent::RollerMove { delta, .. } => {
                Some(if *delta < 0 {
                    Self::Decrease
                } else {
                    Self::Increase
                })
            }
            _ => None,
        }
    }

    /// What an action for every movement does on this one: a volume step follows the direction.
    /// The same as `turnedAction` in `app/model.js`.
    pub fn turned(self, action: ActionKind) -> ActionKind {
        match (self, action) {
            (
                Self::Increase | Self::Decrease,
                ActionKind::Audio {
                    target,
                    op: AudioOp::StepPercent(step),
                },
            ) => {
                let up = step.saturating_abs();
                let step = if self == Self::Increase { up } else { -up };
                ActionKind::Audio {
                    target,
                    op: AudioOp::StepPercent(step),
                }
            }
            (Self::Increase | Self::Decrease, ActionKind::StepBrightness { step }) => {
                let up = step.saturating_abs();
                let step = if self == Self::Increase { up } else { -up };
                ActionKind::StepBrightness { step }
            }
            (Self::Increase, ActionKind::DialPage { .. }) => ActionKind::DialPage {
                go: hub_actions::PageStep::Next,
            },
            (Self::Decrease, ActionKind::DialPage { .. }) => ActionKind::DialPage {
                go: hub_actions::PageStep::Previous,
            },
            (_, action) => action,
        }
    }
}

/// What an action does on a fader that stands at `percent`: a volume or brightness goes where the
/// fader is. `None` for an action that has nothing to do with the place.
pub fn slid(action: &ActionKind, percent: u8) -> Option<ActionKind> {
    match action {
        ActionKind::Audio {
            target,
            op: AudioOp::SetPercent(_),
        } => Some(ActionKind::Audio {
            target: target.clone(),
            op: AudioOp::SetPercent(percent),
        }),
        ActionKind::SetBrightness { .. } => Some(ActionKind::SetBrightness { level: percent }),
        _ => None,
    }
}
fn changes_page(action: &ActionKind) -> bool {
    matches!(
        action,
        ActionKind::SwitchProfile { .. } | ActionKind::KeyPage { .. }
    )
}
/// Any other action happens once for a movement of a fader, not for every percent of it.
const SAME_SLIDE: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub match_process: Option<String>,
    pub bindings: Vec<Binding>,
    /// The lights that have a colour of the user's. The others are left alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<Light>,
    /// What the screen dial shows while nobody turns it. Without it, its picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dial: Option<DialFace>,
    /// Whose limits that shows, by the number of the account. Without it, those of the account
    /// that is chosen for all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dial_account: Option<u32>,
    /// What it shows after that, one after the other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dial_more: Vec<Shown>,
    /// After how many seconds the next one comes by itself. Without it, only by [`ActionKind::DialPage`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dial_seconds: Option<u16>,
    /// Scroll speed for long titles on the Now Playing dial face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marquee_speed: Option<MarqueeSpeed>,
    /// Keys that always show a value instead of the picture of their action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_faces: Vec<KeyFace>,
    /// What the keys show while nobody uses them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting: Option<Resting>,
    /// The set of keys that this is a further page of. Everything but the keys with a screen is the
    /// same on all pages of a set; whoever edits one of them keeps it so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_of: Option<String>,
    /// Whether the first page comes back after a key of another one did something.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back_to_first: bool,
}

/// A value and, where it belongs to an account, which one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub face: DialFace,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<u32>,
}

/// One key with a screen that shows a value of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyFace {
    pub slot: u8,
    pub face: DialFace,
    /// As in [`Shown`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<u32>,
}
impl KeyFace {
    /// Whether every one of them is something that a key can show, and no key is there twice.
    pub fn all_exist(faces: &[Self]) -> bool {
        let keys = hub_hal::display_size(&ModuleModel::M4315).map_or(0, |(slots, _)| slots);
        faces.iter().enumerate().all(|(at, one)| {
            one.slot < keys
                && one.face.fits_key()
                && !faces[..at].iter().any(|other| other.slot == one.slot)
        })
    }
}

/// The keys without a value are dark meanwhile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resting {
    /// How long no key was pressed before it begins.
    pub seconds: u16,
    pub faces: Vec<KeyFace>,
}
impl Resting {
    pub const SECONDS: std::ops::RangeInclusive<u16> = 5..=3600;

    pub fn is_possible(&self) -> bool {
        Self::SECONDS.contains(&self.seconds) && KeyFace::all_exist(&self.faces)
    }
}

/// Scroll speed for long song/video titles on the screen dial.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarqueeSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
    Off,
}

/// What the screen dial can show by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialFace {
    Clock,
    Volume,
    /// Processor and graphics card together.
    Temperatures,
    CpuTemperature,
    GpuTemperature,
    CpuLoad,
    GpuLoad,
    Memory,
    /// Currently playing song title and album cover from Windows media session.
    NowPlaying,
    /// What arrives from the network, and what leaves.
    Download,
    Upload,
    /// Which page of the set of keys is in use, for a key.
    PageNumber,
    /// What Claude Code or Codex is doing.
    Claude,
    Codex,
    /// What is left of both limits of an account together, and of each one.
    ClaudeUsage,
    CodexUsage,
    AntigravityUsage,
    ClaudeSession,
    ClaudeWeek,
    CodexSession,
    CodexWeek,
    AntigravitySession,
    AntigravityWeek,
    /// When both limits of an account begin again.
    ClaudeReset,
    CodexReset,
    AntigravityReset,
    /// One limit of all accounts of a service, next to each other.
    ClaudeCompareSession,
    ClaudeCompareWeek,
    CodexCompareSession,
    CodexCompareWeek,
    /// Free space on the drive that Windows is on.
    DiskFree,
    Date,
    Weather,
}
impl DialFace {
    /// Two temperatures or a song have no room on a key.
    pub fn fits_key(self) -> bool {
        !matches!(self, Self::Temperatures | Self::NowPlaying)
    }
}

/// How a light shines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Glow {
    #[default]
    Steady,
    Breathing,
    /// Slowly from colour to colour. This and the next one have colours of their own.
    Cycling,
    Rainbow,
    /// Shifts colour smoothly according to CPU/GPU temperature.
    ByTemperature,
    /// Shifts colour smoothly according to system volume and mute state.
    ByVolume,
}
impl Glow {
    fn is_steady(&self) -> bool {
        *self == Self::Steady
    }
}

/// The colour of one light of a module while a page of keys is active.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Light {
    pub model: ModuleModel,
    /// Counted like the controls of the module.
    pub zone: u8,
    /// Red, green and blue; all zero is off.
    pub color: [u8; 3],
    #[serde(default, skip_serializing_if = "Glow::is_steady")]
    pub effect: Glow,
}
impl Light {
    /// Whether every one of them is a light on a module that has lights, and none is there twice.
    pub fn all_exist(lights: &[Self]) -> bool {
        lights.iter().enumerate().all(|(at, light)| {
            matches!(
                light.model,
                ModuleModel::M0064 | ModuleModel::M003K | ModuleModel::M005S
            ) && light.zone < hub_hal::light_zones(&light.model)
                && !(lights[..at].iter()).any(|l| (&l.model, l.zone) == (&light.model, light.zone))
        })
    }
}
impl Profile {
    /// How many things the screen dial can show in turn.
    pub const DIAL_PAGES: usize = 10;
    pub const DIAL_SECONDS: std::ops::RangeInclusive<u16> = 3..=3600;

    /// What the screen dial shows by itself, in this order.
    pub fn dial_pages(&self) -> Vec<Shown> {
        let account = self.dial_account;
        let first = self.dial.map(|face| Shown { face, account });
        let more = self.dial_more.iter().copied();
        first.into_iter().chain(more).collect()
    }

    pub fn dial_is_possible(&self) -> bool {
        (self.dial.is_some() || self.dial_more.is_empty())
            && self.dial_more.len() < Self::DIAL_PAGES
            && (self.dial_seconds).is_none_or(|seconds| Self::DIAL_SECONDS.contains(&seconds))
    }

    /// How many uses a knob can have.
    pub const MODES: u8 = 4;

    /// How many uses this knob has.
    pub fn modes(&self, model: &ModuleModel, index: u8) -> u8 {
        let mine = |b: &&Binding| b.model == *model && b.control_index == index;
        let last = self.bindings.iter().filter(mine).map(|b| b.mode).max();
        last.unwrap_or(0) + 1
    }

    /// The page as it works while every knob is in this use: as if it had no other one.
    pub fn in_modes(&self, mode_of: impl Fn(&ModuleModel, u8) -> u8) -> Cow<'_, Self> {
        if self.bindings.iter().all(|b| b.mode == 0) {
            return Cow::Borrowed(self);
        }
        let mut page = self.clone();
        page.bindings
            .retain(|b| !b.turns() || b.mode == mode_of(&b.model, b.control_index));
        for binding in &mut page.bindings {
            binding.mode = 0;
        }
        Cow::Owned(page)
    }

    fn first(&self, model: &ModuleModel, index: u8, order: &[Option<Gesture>]) -> Option<&Binding> {
        order.iter().find_map(|gesture| {
            (self.bindings.iter())
                .find(|b| b.model == *model && b.control_index == index && b.gesture == *gesture)
        })
    }

    /// What this movement of a control does.
    pub fn binding_for(&self, control: &ControlId, gesture: Option<Gesture>) -> Option<&Binding> {
        if gesture.is_some_and(Gesture::is_held) {
            return self.first(&control.model, control.index, &[gesture]);
        }
        self.first(&control.model, control.index, &[gesture, None])
    }

    /// The binding with the name and the picture of a control. The same as `faceOf` in `app/model.js`.
    pub fn face(&self, model: &ModuleModel, index: u8) -> Option<&Binding> {
        let order = [
            None,
            Some(Gesture::Increase),
            Some(Gesture::Decrease),
            Some(Gesture::Press),
            Some(Gesture::LongPress),
            Some(Gesture::DoublePress),
            Some(Gesture::HoldIncrease),
            Some(Gesture::HoldDecrease),
        ];
        self.first(model, index, &order)
    }

    /// Whether this control has an explicit binding for `gesture` (used to avoid press delay when
    /// long-press or double-press is not configured).
    pub fn has_explicit_gesture(&self, model: &ModuleModel, index: u8, gesture: Gesture) -> bool {
        self.bindings
            .iter()
            .any(|b| b.model == *model && b.control_index == index && b.gesture == Some(gesture))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub schema_version: u32,
    pub revision: u64,
    pub active_profile_id: String,
    pub profiles: Vec<Profile>,
    /// How the pictures of a kind of module are turned, where the user has said so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picture_turns: Vec<PictureTurn>,
    /// Parts that the sequences of the user share.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub snippets: Vec<Snippet>,
    /// Sets of keys that the user has put aside, to use them again on any page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<KeyPanel>,
    /// Arrangements of the modules on the base that the user has saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boards: Vec<Board>,
    /// How the icons on the keys are drawn: a style of the console. Empty for the usual one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key_art: String,
    /// The user does not want the style to move.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub key_art_still: bool,
    /// The figure behind the limits of an AI service, where it is not the usual one: a kept picture
    /// or `none`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ai_figures: std::collections::BTreeMap<String, String>,
    /// The USB port of the base that the cable is in, as the user has said: the base does not tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usb_port: Option<String>,
}

/// Where one module of a saved arrangement sits, in the terms of `hub_hal::ModulePlacement`: seen
/// on the base lying down, counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardSeat {
    pub model: ModuleModel,
    pub column: i8,
    pub row: i8,
    pub rotation_degrees: u16,
}

/// An arrangement of the modules, under a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub id: String,
    pub name: String,
    /// How the base stood when it was saved. Only for showing it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standing: bool,
    pub modules: Vec<BoardSeat>,
    /// The set of keys to change to when the modules are put together like this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
}
impl Board {
    /// How many somebody can have.
    pub const MOST: usize = 20;

    /// Whether it has a name and every module at most once, on the base. Whether the contacts meet
    /// is not looked at: such a board is merely never recognized.
    pub fn is_possible(&self) -> bool {
        let seat_exists = |(at, seat): (usize, &BoardSeat)| {
            !matches!(seat.model, ModuleModel::M0064 | ModuleModel::Unknown(_))
                && (1..=6).contains(&seat.column)
                && (1..=4).contains(&seat.row)
                && matches!(seat.rotation_degrees, 0 | 90 | 180 | 270)
                && self.modules[..at].iter().all(|s| s.model != seat.model)
        };
        !self.id.is_empty()
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 40
            && !self.modules.is_empty()
            && self.modules.iter().enumerate().all(seat_exists)
    }

    /// Whether exactly these modules sit exactly like this.
    fn is_built(&self, seats: &[BoardSeat]) -> bool {
        self.modules.len() == seats.len() && self.modules.iter().all(|seat| seats.contains(seat))
    }
}

/// The keys with a screen of one page, under a name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyPanel {
    pub id: String,
    pub name: String,
    pub bindings: Vec<Binding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_faces: Vec<KeyFace>,
}
impl KeyPanel {
    /// How many somebody can have.
    pub const MOST: usize = 30;

    /// Whether it has a name and only what belongs to the keys. What the keys do is not looked at.
    pub fn is_possible(&self) -> bool {
        !self.id.is_empty()
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 40
            && self.bindings.iter().all(|b| b.model == ModuleModel::M4315)
            && KeyFace::all_exist(&self.key_faces)
    }
}

/// Quarter turns clockwise before a picture is sent, instead of those that follow from how the
/// module is mounted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureTurn {
    pub model: ModuleModel,
    pub turns: u8,
}

impl AppConfig {
    /// How many pages a set of keys can have.
    pub const PAGES: usize = 10;

    fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// The first page of the set that this page belongs to.
    pub fn set_of<'a>(&'a self, id: &'a str) -> &'a str {
        let first = self.profile(id).and_then(|p| p.page_of.as_deref());
        first.unwrap_or(id)
    }

    /// All pages of the set that this page belongs to, in their order.
    pub fn pages_of(&self, id: &str) -> Vec<&str> {
        let set = self.set_of(id);
        let more = (self.profiles.iter()).filter(|p| p.page_of.as_deref() == Some(set));
        let first = self.profile(set).into_iter();
        first.chain(more).map(|p| p.id.as_str()).collect()
    }

    /// Whether every further page belongs to a first one, and no set has too many.
    pub fn pages_fit(&self) -> bool {
        self.profiles.iter().all(|p| match &p.page_of {
            None => self.pages_of(&p.id).len() <= Self::PAGES,
            Some(first) => (self.profile(first)).is_some_and(|first| first.page_of.is_none()),
        })
    }

    pub fn default_starter() -> Self {
        Self {
            schema_version: 1,
            revision: 1,
            active_profile_id: "default".to_string(),
            profiles: vec![Profile {
                id: "default".to_string(),
                name: "Default".to_string(),
                match_process: None,
                bindings: Vec::new(),
                lights: Vec::new(),
                dial: None,
                dial_account: None,
                dial_more: Vec::new(),
                dial_seconds: None,
                marquee_speed: None,
                key_faces: Vec::new(),
                resting: None,
                page_of: None,
                back_to_first: false,
            }],
            picture_turns: Vec::new(),
            snippets: Vec::new(),
            panels: Vec::new(),
            boards: Vec::new(),
            key_art: String::new(),
            key_art_still: false,
            ai_figures: Default::default(),
            usb_port: None,
        }
    }

    /// Exports a privacy-scrubbed copy with personal paths stripped.
    pub fn export_sanitized(&self) -> Self {
        let mut copy = self.clone();
        copy.mark_imported();
        // Traverse the complete JSON tree, including object keys and future fields.
        let mut value = serde_json::to_value(copy).expect("config serializes");
        fn scrub(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::String(s) => *s = hub_macros::scrub_user_paths(s),
                serde_json::Value::Array(items) => items.iter_mut().for_each(scrub),
                serde_json::Value::Object(map) => {
                    for (key, mut item) in std::mem::take(map) {
                        scrub(&mut item);
                        map.insert(hub_macros::scrub_user_paths(&key), item);
                    }
                }
                _ => (),
            }
        }
        scrub(&mut value);
        serde_json::from_value(value).expect("scrubbing preserves config structure")
    }

    /// Use at a community-file boundary, never for the user's own trusted store.
    pub fn import_json(raw: &str) -> Result<Self, FlowError> {
        let mut config: Self = serde_json::from_str(raw)?;
        config.mark_imported();
        Ok(config)
    }

    /// Where this step leads from a page, as its number.
    fn page_after(&self, id: &str, go: hub_actions::PageStep) -> Option<(usize, usize, String)> {
        let pages = self.pages_of(id);
        let (at, count) = (pages.iter().position(|page| *page == id)?, pages.len());
        let next = go.from(at, count);
        Some((next + 1, count, pages[next].to_owned()))
    }

    fn has_pictures(&self) -> bool {
        let mut bindings = self.profiles.iter().flat_map(|p| &p.bindings);
        bindings.any(|b| b.picture.is_some() || b.moved_picture.is_some())
    }

    /// Every sequence with the shared parts put in, so that it can leave this computer. A part
    /// that is missing stays as it is; it does nothing.
    pub fn put_parts_in(&mut self) {
        let library = std::mem::take(&mut self.snippets);
        for binding in self.profiles.iter_mut().flat_map(|p| &mut p.bindings) {
            if let BindingAction::Sequence(sequence) = &mut binding.action {
                if let Ok(whole) = sequence.with_parts(&library) {
                    *sequence = whole;
                }
            }
        }
    }

    pub fn mark_imported(&mut self) {
        self.put_parts_in();
        // What somebody has put aside is theirs, and nothing of it is in use.
        self.panels.clear();
        self.boards.clear();
        self.usb_port = None;
        // A picture of the user's own stays where it is, and so does its name.
        self.ai_figures.retain(|_, figure| figure == "none");
        for profile in &mut self.profiles {
            // The accounts are those of another computer.
            profile.dial_account = None;
            let more = profile.dial_more.iter_mut().map(|one| &mut one.account);
            let keys = profile.key_faces.iter_mut().map(|one| &mut one.account);
            let resting = profile.resting.iter_mut().flat_map(|r| &mut r.faces);
            for account in more.chain(keys).chain(resting.map(|one| &mut one.account)) {
                *account = None;
            }
            for binding in &mut profile.bindings {
                // The file with the picture stays on the computer it belongs to.
                binding.picture = None;
                binding.moved_picture = None;
                binding.awaiting_import_consent |=
                    binding.action.requires_consent() || binding.action.awaiting_import_consent();
                if let BindingAction::Sequence(sequence) = &mut binding.action {
                    if sequence.safety_class()
                        == hub_actions::ActionSafetyClass::RequiresImportConsent
                    {
                        *sequence = hub_macros::ActionSequence::import_json(
                            &sequence.to_json().expect("sequence serializes"),
                        )
                        .expect("existing sequence is valid");
                    }
                }
            }
        }
    }
}

/// Atomic dual-backup JSON store: never overwrites a good backup with corrupted data.
pub struct AtomicProfileStore {
    primary: PathBuf,
    backup: PathBuf,
}

impl AtomicProfileStore {
    pub fn new(primary: impl Into<PathBuf>) -> Self {
        let primary = primary.into();
        let mut backup = primary.clone();
        backup.set_extension("prev.json");
        Self { primary, backup }
    }

    pub fn save(&self, config: &AppConfig) -> Result<(), FlowError> {
        if let Some(parent) = self.primary.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = serde_json::to_string_pretty(config)?;

        // Preserve existing valid primary into backup before replacing.
        if self.primary.is_file() {
            if let Ok(existing) = fs::read_to_string(&self.primary) {
                if let Ok(old) = serde_json::from_str::<AppConfig>(&existing) {
                    // Older versions read the new file too, but lose the pictures when they save.
                    // So the last file without any is kept once.
                    let kept = self.primary.with_extension("before-pictures.json");
                    if config.has_pictures() && !old.has_pictures() && !kept.exists() {
                        let tmp = self.temp_path(&kept);
                        fs::write(&tmp, &existing)?;
                        fs::rename(&tmp, &kept)?;
                    }
                    let tmp_bak = self.temp_path(&self.backup);
                    fs::write(&tmp_bak, existing)?;
                    fs::rename(&tmp_bak, &self.backup)?;
                }
            }
        }

        let tmp = self.temp_path(&self.primary);
        fs::write(&tmp, serialized)?;
        fs::rename(&tmp, &self.primary)?;
        Ok(())
    }

    pub fn load_or_recover(&self) -> Result<AppConfig, FlowError> {
        if self.primary.is_file() {
            if let Ok(raw) = fs::read_to_string(&self.primary) {
                if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                    return Ok(cfg);
                }
            }
        }
        if self.backup.is_file() {
            if let Ok(raw) = fs::read_to_string(&self.backup) {
                if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                    return Ok(cfg);
                }
            }
        }
        Ok(AppConfig::default_starter())
    }

    fn temp_path(&self, target: &Path) -> PathBuf {
        let mut p = target.to_path_buf();
        let fname = target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("config");
        p.set_file_name(format!(".{fname}.tmp"));
        p
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchMode {
    /// Normal everyday operation — actions run immediately out of the box.
    Active,
    /// While the user is editing a key in the UI — highlights without firing macros.
    EditingPreview,
}

/// Decoupled event-to-action dispatcher with automatic anti-stuck-key protection.
pub struct FlowDispatcher<B: ActionBackend> {
    config: AppConfig,
    control: PlaybackControl,
    fallback: String,
    automatic: bool,
    /// The saved arrangement that was last put together, and how many modules it has.
    board: Option<(String, usize)>,
    last_steps: Vec<StepReport>,
    /// The user has stopped what ran last.
    stopped: bool,
    backend: B,
    held_hotkeys: HashMap<ControlId, Vec<String>>,
    /// When a fader that does something once was last moved, and what came of it.
    slides: HashMap<ControlId, (Instant, ActionOutcome)>,
    /// The controls with two actions in turn whose second one comes next, by set of keys.
    second: HashSet<(String, ControlId, Option<Gesture>)>,
    /// The use that a knob is in now, by set of keys. Without an entry it is the first one.
    modes: HashMap<(String, ModuleModel, u8), u8>,
    dial: DialTurns,
    player: Option<Player>,
}

/// Which of its values the screen dial shows. When they take turns by themselves this follows from
/// the time, so nobody has to count.
struct DialTurns {
    begun: Instant,
    /// The one that somebody has turned to and when, by set of keys.
    chosen: HashMap<String, (usize, Instant)>,
}
impl DialTurns {
    fn new() -> Self {
        Self {
            begun: Instant::now(),
            chosen: HashMap::new(),
        }
    }
    fn at(&self, set: &str, page: &Profile, now: Instant) -> usize {
        let count = page.dial_pages().len().max(1);
        let chosen = self.chosen.get(set).copied();
        let (from, since) = chosen.unwrap_or((0, self.begun));
        let passed = now.saturating_duration_since(since).as_secs();
        let turns = (page.dial_seconds).map_or(0, |every| passed / u64::from(every.max(1)));
        (from % count + (turns % count as u64) as usize) % count
    }
    /// The number of the one that comes, and how many there are. `None` when there is only one.
    fn turn(
        &mut self,
        set: &str,
        page: &Profile,
        go: hub_actions::PageStep,
        now: Instant,
    ) -> Option<(usize, usize)> {
        let (at, count) = (self.at(set, page, now), page.dial_pages().len());
        if count < 2 {
            return None;
        }
        let next = go.from(at, count);
        self.chosen.insert(set.to_owned(), (next, now));
        Some((next + 1, count))
    }
}

/// Runs a sequence that takes longer on a thread of its own, until it ends or the token says so.
pub type Player = Arc<dyn Fn(ActionSequence, CancelToken) + Send + Sync>;

impl<B: ActionBackend> FlowDispatcher<B> {
    pub fn new(config: AppConfig, backend: B) -> Self {
        let fallback = config.active_profile_id.clone();
        Self {
            config,
            control: PlaybackControl::default(),
            fallback,
            automatic: false,
            board: None,
            last_steps: Vec::new(),
            stopped: false,
            backend,
            held_hotkeys: HashMap::new(),
            slides: HashMap::new(),
            second: HashSet::new(),
            modes: HashMap::new(),
            dial: DialTurns::new(),
            player: None,
        }
    }

    pub fn set_mode(&mut self, mode: DispatchMode) {
        if mode != DispatchMode::Active {
            self.release_all_held();
        }
        self.control.set_mode(mode);
    }

    pub fn set_player(&mut self, player: Player) {
        self.player = Some(player);
    }

    /// For a sequence that runs elsewhere: what only the dispatcher can do.
    pub fn change_page(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        self.release_all_held();
        let mut backend = playback::ProfileBackend {
            backend: &mut self.backend,
            config: &mut self.config,
            fallback: &mut self.fallback,
            automatic: &mut self.automatic,
            dial: &mut self.dial,
            reports: &mut Vec::new(),
            steps: &[],
            cursor: 0,
        };
        backend.execute(action)
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn active_profile_id(&self) -> &str {
        &self.config.active_profile_id
    }

    /// The page of keys that is in use now, with every knob in the use that it has now.
    pub fn active_profile(&self) -> Option<Cow<'_, Profile>> {
        let page = self.page()?;
        Some(page.in_modes(|model, index| self.mode_of(page, model, index)))
    }

    fn page(&self) -> Option<&Profile> {
        self.config.profile(&self.config.active_profile_id)
    }

    fn mode_of(&self, page: &Profile, model: &ModuleModel, index: u8) -> u8 {
        let set = self.active_set().to_owned();
        let mode = self.modes.get(&(set, model.clone(), index)).copied();
        mode.filter(|mode| *mode < page.modes(model, index))
            .unwrap_or(0)
    }

    /// The knobs that have several uses, and the one that each is in.
    pub fn knob_modes(&self) -> Vec<(ModuleModel, u8, u8)> {
        let Some(page) = self.page() else {
            return Vec::new();
        };
        let mut knobs: Vec<(ModuleModel, u8, u8)> = Vec::new();
        for binding in page.bindings.iter().filter(|b| b.mode > 0) {
            let (model, index) = (&binding.model, binding.control_index);
            if !knobs.iter().any(|(m, i, _)| (m, *i) == (model, index)) {
                let mode = self.mode_of(page, model, index);
                knobs.push((model.clone(), index, mode));
            }
        }
        knobs
    }

    /// Whether there is such a use.
    pub fn set_mode_of(&mut self, model: &ModuleModel, index: u8, mode: u8) -> bool {
        let fits = |page: &Profile| mode < page.modes(model, index);
        if !self.page().is_some_and(fits) {
            return false;
        }
        let set = self.active_set().to_owned();
        self.modes.insert((set, model.clone(), index), mode);
        true
    }

    /// Pressing a knob with several uses brings the next one. `None` for any other control.
    fn next_mode(&mut self, control: &ControlId) -> Option<ActionOutcome> {
        let (model, index) = (&control.model, control.index);
        let page = self.page()?;
        let count = page.modes(model, index);
        if count < 2 {
            return None;
        }
        let next = (self.mode_of(page, model, index) + 1) % count;
        self.set_mode_of(model, index, next);
        let page = self.active_profile()?;
        let name = page.face(model, index).map(|b| b.label.clone());
        Some(ActionOutcome {
            executed: true,
            summary: hub_lang::fill("旋鈕現在是「{0}」", &[&name.unwrap_or_default()]),
        })
    }

    /// The first page of the set of keys that is in use.
    pub fn key_art(&self) -> &str {
        &self.config.key_art
    }
    pub fn key_art_still(&self) -> bool {
        self.config.key_art_still
    }
    pub fn picture_turns(&self) -> &[PictureTurn] {
        &self.config.picture_turns
    }

    pub fn active_set(&self) -> &str {
        self.config.set_of(&self.config.active_profile_id)
    }

    /// What the screen dial shows by itself now, as the number in [`Profile::dial_pages`].
    pub fn dial_page(&self, now: Instant) -> usize {
        let page = self.page();
        page.map_or(0, |page| self.dial.at(self.active_set(), page, now))
    }

    /// Whether there is such a one. It stays as long as one that somebody has turned to.
    pub fn show_dial_page(&mut self, at: usize) -> bool {
        let count = self.page().map_or(0, |page| page.dial_pages().len());
        let set = self.active_set().to_owned();
        if at < count {
            self.dial.chosen.insert(set, (at, Instant::now()));
        }
        at < count
    }

    /// Which page of its set is in use, and how many it has.
    pub fn page_number(&self) -> (u8, u8) {
        let id = &self.config.active_profile_id;
        let pages = self.config.pages_of(id);
        let at = pages.iter().position(|page| page == id).unwrap_or(0);
        (at as u8 + 1, pages.len().max(1) as u8)
    }

    /// Apply edits without turning an automatically selected page into the manual fallback.
    /// A UI can explicitly mark a manual selection, even when it selects the same page.
    pub fn replace_config(&mut self, config: AppConfig, manual_selection: bool) {
        self.release_all_held();
        if manual_selection
            || config.active_profile_id != self.config.active_profile_id
            || !config.profiles.iter().any(|p| p.id == self.fallback)
        {
            self.fallback.clone_from(&config.active_profile_id);
            self.automatic = false;
        }
        self.config = config;
        self.slides.clear();
        self.second.clear();
    }

    /// A handle for input/UI watchers; usable while a sequence blocks this thread.
    pub fn playback_control(&self) -> PlaybackControl {
        self.control.clone()
    }

    /// Whether the user has stopped what ran last, which is no failure.
    pub fn was_stopped(&self) -> bool {
        self.stopped
    }

    pub fn last_steps(&self) -> &[StepReport] {
        &self.last_steps
    }

    pub fn switch_profile(&mut self, id: &str) -> bool {
        if !self.config.profiles.iter().any(|p| p.id == id) {
            return false;
        }
        self.release_all_held();
        self.config.active_profile_id = id.into();
        self.fallback = id.into();
        self.automatic = false;
        true
    }

    /// Told again and again where the modules sit. Changes to the set of keys of a saved arrangement
    /// once it has been put together. What the user chooses afterwards stays, also when a module only
    /// loses contact for a moment.
    pub fn on_board_seen(&mut self, seats: &[BoardSeat]) -> Option<String> {
        let built = self.config.boards.iter().find(|b| b.is_built(seats));
        let Some(board) = built else {
            // As many modules in another way: the arrangement was given up and not just interrupted.
            if (self.board.as_ref()).is_some_and(|(_, modules)| seats.len() >= *modules) {
                self.board = None;
            }
            return None;
        };
        if self.board.as_ref().is_some_and(|(id, _)| *id == board.id) {
            return None;
        }
        let target = board.profile_id.clone();
        self.board = Some((board.id.clone(), board.modules.len()));
        // The page may have been deleted since.
        let target =
            target.filter(|id| *id != self.config.set_of(&self.config.active_profile_id))?;
        self.switch_profile(&target).then_some(target)
    }

    pub fn on_foreground_process_changed(&mut self, process_name: Option<&str>) -> Option<String> {
        let filename = |name: &str| {
            name.rsplit(['/', '\\'])
                .next()
                .unwrap_or(name)
                .to_ascii_lowercase()
        };
        let matched = process_name
            .filter(|s| !s.trim().is_empty())
            .and_then(|name| {
                self.config
                    .profiles
                    .iter()
                    .find(|p| {
                        p.match_process.as_deref().is_some_and(|rule| {
                            !rule.trim().is_empty() && filename(rule) == filename(name)
                        })
                    })
                    .map(|p| p.id.clone())
            });
        let target = if let Some(id) = matched {
            // A match to the current manual page must not change its ownership. Its further pages
            // belong to the same program.
            if id == self.config.set_of(&self.config.active_profile_id) {
                return None;
            }
            self.automatic = true;
            id
        } else if self.automatic {
            self.automatic = false;
            self.fallback.clone()
        } else {
            return None;
        };
        if target == self.config.active_profile_id {
            return None;
        }
        self.release_all_held();
        self.config.active_profile_id.clone_from(&target);
        Some(target)
    }

    /// Dispatches an explicit gesture (such as `LongPress` or `DoublePress`) on a control.
    pub fn handle_gesture(
        &mut self,
        control: &ControlId,
        gesture: Gesture,
    ) -> Result<Option<ActionOutcome>, FlowError> {
        self.last_steps.clear();
        self.stopped = false;
        let Some(cancel) = self.control.begin(&control.device_id) else {
            return Ok(None);
        };
        let result = self.execute_binding(control, Some(gesture), None, false, &cancel);
        self.control.finish();
        result
    }

    pub fn handle_event(
        &mut self,
        event: &ControlEvent,
    ) -> Result<Option<ActionOutcome>, FlowError> {
        self.last_steps.clear();
        self.stopped = false;
        let mut slide = None;
        let (control, hold) = match event {
            ControlEvent::DeviceDisconnected { device_id } => {
                self.control.on_device_disconnected(device_id);
                self.release_held_for_device(device_id);
                return Ok(None);
            }
            ControlEvent::KeyRelease(cid) | ControlEvent::EncoderRelease(cid) => {
                if let Some(keys) = self.held_hotkeys.remove(cid) {
                    self.backend.release_held_keys(&keys);
                }
                return Ok(None);
            }
            ControlEvent::KeyPress(cid) | ControlEvent::EncoderPress(cid) => {
                if let Some(name) = self.control.stop_playing_of(cid) {
                    return Ok(Some(ActionOutcome {
                        executed: true,
                        summary: hub_lang::fill("「{0}」停下來了", &[&name]),
                    }));
                }
                (cid, true)
            }
            ControlEvent::EncoderRotate { control, .. }
            | ControlEvent::RollerMove { control, .. } => (control, false),
            ControlEvent::FaderMove { control, percent } => {
                slide = Some(*percent);
                (control, false)
            }
        };
        let Some(cancel) = self.control.begin(&control.device_id) else {
            return Ok(None);
        };
        let result = self.execute_binding(control, Gesture::of(event), slide, hold, &cancel);
        self.control.finish();
        result
    }

    fn execute_binding(
        &mut self,
        control: &ControlId,
        gesture: Option<Gesture>,
        slide: Option<u8>,
        hold: bool,
        cancel: &hub_macros::CancelToken,
    ) -> Result<Option<ActionOutcome>, FlowError> {
        self.backend
            .set_active_control(control.model.as_code(), control.index);
        if gesture == Some(Gesture::Press) {
            if let Some(outcome) = self.next_mode(control) {
                return Ok(Some(outcome));
            }
        }
        let page = self.active_profile();
        let binding = page.and_then(|p| p.binding_for(control, gesture).cloned());
        let Some(mut binding) = binding else {
            return Ok(None);
        };
        if let (None, Some(gesture), BindingAction::Single(action)) =
            (binding.gesture, gesture, &binding.action)
        {
            binding.action = gesture.turned(action.clone()).into();
        }
        if binding.awaiting_import_consent || binding.action.awaiting_import_consent() {
            return Err(ActionError::ConsentRequired(binding.label).into());
        }
        let mut once = false;
        if let Some(percent) = slide {
            let goes = match &binding.action {
                BindingAction::Single(action) => slid(action, percent),
                BindingAction::Sequence(_) => None,
            };
            if let Some(action) = goes {
                binding.action = action.into();
            } else {
                once = true;
                if let Some((last, outcome)) = self.slides.get_mut(control) {
                    if last.elapsed() < SAME_SLIDE {
                        *last = Instant::now();
                        return Ok(Some(outcome.clone()));
                    }
                }
            }
        }
        let mut turn = None;
        if let BindingAction::Single(ActionKind::Alternate { first, second }) = binding.action {
            let id = self.config.active_profile_id.clone();
            let place = (id, control.clone(), binding.gesture);
            let one = if self.second.contains(&place) {
                second
            } else {
                first
            };
            binding.action = (*one).into();
            turn = Some(place);
        }
        let moves = match &binding.action {
            BindingAction::Single(action) => changes_page(action),
            BindingAction::Sequence(sequence) => sequence
                .steps()
                .iter()
                .any(|step| matches!(step, SequenceStep::Action(action) if changes_page(action))),
        };
        let outcome =
            self.execute_action(control, (&binding.label, binding.action), hold, cancel)?;
        // One that did not work is tried again.
        if let Some(place) = turn {
            if !self.second.remove(&place) {
                self.second.insert(place);
            }
        }
        if control.model == ModuleModel::M4315 && !moves {
            self.back_to_first();
        }
        if let (true, Some(outcome)) = (once, &outcome) {
            let done = (Instant::now(), outcome.clone());
            self.slides.insert(control.clone(), done);
        }
        Ok(outcome)
    }

    /// After a key of another page did what it is for.
    fn back_to_first(&mut self) {
        let page = self.page();
        let first = page.filter(|p| p.back_to_first);
        if let Some(first) = first.and_then(|p| p.page_of.clone()) {
            if self.config.profile(&first).is_some() {
                self.config.active_profile_id.clone_from(&first);
                if !self.automatic {
                    self.fallback = first;
                }
            }
        }
    }

    fn execute_action(
        &mut self,
        control: &ControlId,
        (label, action): (&str, BindingAction),
        hold: bool,
        cancel: &hub_macros::CancelToken,
    ) -> Result<Option<ActionOutcome>, FlowError> {
        match action {
            BindingAction::Single(action) => {
                if changes_page(&action) {
                    self.release_all_held();
                }
                let mut backend = playback::ProfileBackend {
                    backend: &mut self.backend,
                    config: &mut self.config,
                    fallback: &mut self.fallback,
                    automatic: &mut self.automatic,
                    dial: &mut self.dial,
                    reports: &mut self.last_steps,
                    steps: &[],
                    cursor: 0,
                };
                let outcome = backend.execute(&action);
                if let ActionKind::Hotkey { keys } = action {
                    if hold && outcome.is_ok() {
                        self.held_hotkeys.insert(control.clone(), keys);
                    } else {
                        self.backend.release_held_keys(&keys);
                    }
                }
                Ok(Some(outcome?))
            }
            BindingAction::Sequence(sequence) => {
                self.release_all_held();
                let sequence = (sequence.with_parts(&self.config.snippets)).map_err(|_| {
                    ActionError::Told(hub_lang::tr("這個組合用到的片段不見了").into())
                })?;
                if let (Some(player), false) = (&self.player, sequence.is_short()) {
                    let name = if label.is_empty() {
                        sequence.name()
                    } else {
                        label
                    };
                    let summary = match self.control.start_playing(control, name) {
                        Some(token) => {
                            player(sequence.clone(), token);
                            hub_lang::fill("「{0}」開始了，再按一次就停", &[&name])
                        }
                        None => hub_lang::fill("「{0}」還在執行", &[&name]),
                    };
                    return Ok(Some(ActionOutcome {
                        executed: true,
                        summary,
                    }));
                }
                let mut backend = playback::ProfileBackend {
                    backend: &mut self.backend,
                    config: &mut self.config,
                    fallback: &mut self.fallback,
                    automatic: &mut self.automatic,
                    dial: &mut self.dial,
                    reports: &mut self.last_steps,
                    steps: sequence.steps(),
                    cursor: 0,
                };
                let summary = SequenceRunner::new()
                    .run(&sequence, &mut backend, cancel)
                    .map_err(|e| ActionError::ExecutionFailed(e.to_string()))?;
                for (index, step) in sequence
                    .steps()
                    .iter()
                    .enumerate()
                    .take(summary.completed_steps)
                {
                    if let SequenceStep::DelayMs(ms) = step {
                        self.last_steps.push(StepReport {
                            index,
                            executed: true,
                            summary: hub_lang::fill("已等待 {0} 毫秒", &[&ms]),
                        });
                    }
                }
                for index in 0..summary.total_steps {
                    if !self.last_steps.iter().any(|step| step.index == index) {
                        self.last_steps.push(StepReport {
                            index,
                            executed: false,
                            summary: hub_lang::tr("未執行（已中止）").into(),
                        });
                    }
                }
                self.last_steps.sort_by_key(|s| s.index);
                let status = match summary.status {
                    RunStatus::Completed => hub_lang::tr("全部完成"),
                    RunStatus::Cancelled(_) => hub_lang::tr("已停止"),
                    RunStatus::Failed { .. } => hub_lang::tr("動作未完成，已停止"),
                };
                self.stopped = matches!(summary.status, RunStatus::Cancelled(_));
                Ok(Some(ActionOutcome {
                    executed: summary.status == RunStatus::Completed,
                    summary: hub_lang::fill(
                        "已完成 {0} / {1} 個步驟（{2}）",
                        &[&summary.completed_steps, &summary.total_steps, &status],
                    ),
                }))
            }
        }
    }

    pub fn release_all_held(&mut self) {
        for (_, keys) in self.held_hotkeys.drain() {
            self.backend.release_held_keys(&keys);
        }
    }

    fn release_held_for_device(&mut self, device_id: &str) {
        let to_release: Vec<ControlId> = self
            .held_hotkeys
            .keys()
            .filter(|cid| cid.device_id == device_id)
            .cloned()
            .collect();
        for cid in to_release {
            if let Some(keys) = self.held_hotkeys.remove(&cid) {
                self.backend.release_held_keys(&keys);
            }
        }
    }
}

#[cfg(test)]
mod flow_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use hub_actions::RecordingBackend;

    #[test]
    fn every_movement_of_a_knob_can_do_something_else() {
        let step = |n| ActionKind::Audio {
            target: hub_actions::AudioTarget::DefaultOutput,
            op: AudioOp::StepPercent(n),
        };
        let binding = |gesture, action: ActionKind| Binding {
            model: ModuleModel::M003K,
            control_index: 1,
            label: String::new(),
            action: action.into(),
            awaiting_import_consent: false,
            picture: None,
            hide_name: false,
            style: None,
            gesture,
            moved_picture: None,
            active_picture: None,
            mode: 0,
        };
        let play = ActionKind::Media {
            command: hub_actions::MediaCommand::PlayPause,
        };
        let id = || ControlId {
            device_id: "sim-m003k-0".into(),
            model: ModuleModel::M003K,
            index: 1,
        };
        let turn = |delta| ControlEvent::EncoderRotate {
            control: id(),
            delta,
        };
        let run = |bindings: Vec<Binding>| {
            let mut config = AppConfig::default_starter();
            config.profiles[0].bindings = bindings;
            // It survives being saved.
            let text = serde_json::to_string(&config).unwrap();
            assert_eq!(serde_json::from_str::<AppConfig>(&text).unwrap(), config);
            let mut dispatcher = FlowDispatcher::new(config, RecordingBackend::default());
            for event in [turn(1), turn(-1), ControlEvent::EncoderPress(id())] {
                dispatcher.handle_event(&event).unwrap();
            }
            dispatcher.backend().executed.clone()
        };
        // Older files: a volume step follows the direction, whichever way it was set.
        assert_eq!(
            run(vec![binding(None, step(5))]),
            [step(5), step(-5), step(5)]
        );
        assert_eq!(
            run(vec![binding(None, step(-5))]),
            [step(5), step(-5), step(-5)]
        );
        // One for each. What is set for one direction is done as it is set.
        assert_eq!(
            run(vec![
                binding(Some(Gesture::Press), play.clone()),
                binding(Some(Gesture::Increase), step(-2)),
                binding(Some(Gesture::Decrease), step(3)),
            ]),
            [step(-2), step(3), play.clone()]
        );
        // The rest goes to the one for everything, or nothing happens.
        let press = binding(Some(Gesture::Press), play.clone());
        let alone = run(vec![press.clone()]);
        assert!(alone == vec![play.clone()], "{alone:?}");
        assert_eq!(
            run(vec![binding(None, step(5)), press]),
            [step(5), step(-5), play]
        );
    }

    #[test]
    fn disconnect_releases_held_hotkeys_automatically() {
        let mut cfg = AppConfig::default_starter();
        cfg.profiles[0].bindings.push(Binding {
            model: ModuleModel::M4315,
            control_index: 0,
            label: "Mute Mic".to_string(),
            action: ActionKind::Hotkey {
                keys: vec!["Ctrl".to_string(), "Shift".to_string(), "M".to_string()],
            }
            .into(),
            awaiting_import_consent: false,
            picture: None,
            hide_name: false,
            style: None,
            gesture: None,
            moved_picture: None,
            active_picture: None,
            mode: 0,
        });

        let mut dispatcher = FlowDispatcher::new(cfg, RecordingBackend::default());
        let cid = ControlId {
            device_id: "sim-m4315-0".to_string(),
            model: ModuleModel::M4315,
            index: 0,
        };
        dispatcher
            .handle_event(&ControlEvent::KeyPress(cid))
            .unwrap();
        assert_eq!(dispatcher.backend().executed.len(), 1);

        dispatcher
            .handle_event(&ControlEvent::DeviceDisconnected {
                device_id: "sim-m4315-0".to_string(),
            })
            .unwrap();
        assert_eq!(
            dispatcher.backend().released_keys,
            vec![vec![
                "Ctrl".to_string(),
                "Shift".to_string(),
                "M".to_string()
            ]]
        );
    }

    #[test]
    fn atomic_store_recovers_from_corrupt_primary_using_backup() {
        let dir = std::env::temp_dir().join(format!("masterhub-rs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = AtomicProfileStore::new(dir.join("profiles.json"));

        let mut v1 = AppConfig::default_starter();
        v1.revision = 1;
        store.save(&v1).unwrap();

        let mut v2 = v1.clone();
        v2.revision = 2;
        store.save(&v2).unwrap();

        // Corrupt primary file; backup must recover v1 cleanly.
        fs::write(dir.join("profiles.json"), "{corrupt json").unwrap();
        let recovered = store.load_or_recover().unwrap();
        assert_eq!(recovered.revision, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn older_files_work_as_they_are_and_are_kept_before_the_first_picture() {
        let dir = std::env::temp_dir().join(format!("masterhub-upgrade-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // As version 0.1.0 wrote it.
        let old = r#"{"schema_version":1,"revision":7,"active_profile_id":"default","profiles":[{"id":"default","name":"Default","match_process":null,"bindings":[{"model":"M4315","control_index":0,"label":"Play","action":{"type":"media","command":"PlayPause"},"awaiting_import_consent":false}]}]}"#;
        fs::write(dir.join("profiles.json"), old).unwrap();
        let store = AtomicProfileStore::new(dir.join("profiles.json"));
        let kept = dir.join("profiles.before-pictures.json");
        let mut config = store.load_or_recover().unwrap();
        assert_eq!((config.revision, config.profiles[0].bindings.len()), (7, 1));

        store.save(&config).unwrap();
        let same = fs::read_to_string(dir.join("profiles.json")).unwrap();
        assert!(!same.contains("picture") && !kept.exists());

        let name = "ab".repeat(16);
        config.profiles[0].bindings[0].picture = Some(name.clone());
        store.save(&config).unwrap();
        assert_eq!(store.load_or_recover().unwrap(), config);
        assert_eq!(fs::read_to_string(&kept).unwrap(), same);
        config.profiles[0].bindings[0].picture = None;
        store.save(&config).unwrap();
        config.revision = 9;
        config.profiles[0].bindings[0].picture = Some(name.clone());
        store.save(&config).unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), same, "kept only once");

        // Pictures are not part of a file for others, and one from others cannot name any.
        let shared = serde_json::to_string(&config.export_sanitized()).unwrap();
        assert!(!shared.contains(&name) && !shared.contains("picture"));
        let raw = serde_json::to_string(&config).unwrap();
        assert!(!AppConfig::import_json(&raw).unwrap().has_pictures());
        let _ = fs::remove_dir_all(&dir);
    }
}
