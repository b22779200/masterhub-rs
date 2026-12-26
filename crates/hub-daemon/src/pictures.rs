//! What the keys with a screen show: the user's own pictures, the pictures that the page drew for
//! the actions, and simpler ones built into the program for when no page was ever opened.
//!
//! The files are kept beside the configuration, so everything is there again after a restart. A
//! thread puts them on the panel and sends only what changed.
use crate::activity::{After, First};
use crate::alerts::Alerts;
use crate::backlight::Backlight;
use crate::display::SharedDisplay;
use crate::gauges::{ground, Gauges, Pen, Reading, Scene, Word};
use crate::lights::{Lamps, LightContext};
use crate::now_playing::NowPlayingReader;
use crate::preview::{decode_base64, encode_base64};
use crate::server::ApiResult;
use crate::skins::{self, blend, Skin, Skins};
use crate::timers::{lock_timers, SharedTimers};
use crate::wall::{Film, Wall};
use hub_actions::{ActionBackend, ActionKind, AudioOp, AudioTarget, MediaCommand, PageStep};
use hub_display::{
    decode_png, render, render_icon, AnimatedIcon, AnimationFrame, ByteOrder, ColorFormat,
    DisplayTarget, FitMode, LoopMode, RenderedFrame, SourceImage,
};
use hub_flow::{
    AppConfig, Binding, BindingAction, BoardSeat, DialFace, FaceStyle, FlowDispatcher, Gesture,
    KeyFace, Light, MarqueeSpeed, NamePlace, NameSize, PictureTurn, Profile, Resting, Shown,
};
use hub_hal::{display_size, DeviceCommand, DeviceDescriptor, HidTransport, ModuleModel};
use hub_modules::ControlId;
use hub_win32::media::NowPlaying;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{fs, io};

/// The blocks of `app/model.js` in the order of the built-in pictures, with their short names.
/// `tests/console.rs` compares both lists.
pub const BLOCKS: [(&str, &str); 48] = [
    ("play", "播放"),
    ("next", "下一首"),
    ("prev", "上一首"),
    ("stop", "停止"),
    ("mute", "靜音"),
    ("mic", "麥克風"),
    ("louder", "大聲"),
    ("quieter", "小聲"),
    ("volume", "音量"),
    ("output", "換聲音"),
    ("web", "網站"),
    ("copy", "複製"),
    ("paste", "貼上"),
    ("undo", "復原"),
    ("shot", "截圖"),
    ("keyboard", "快捷鍵"),
    ("page", "換組"),
    ("sequence", "連續動作"),
    ("obs-start_stream", "開始直播"),
    ("obs-stop_stream", "停止直播"),
    ("obs-start_record", "開始錄影"),
    ("obs-stop_record", "停止錄影"),
    ("obs-save_replay_buffer", "存重播"),
    ("obs-set_program_scene", "換場景"),
    ("obs-toggle_input_mute", "來源靜音"),
    ("discord-toggle_mute", "DC 靜音"),
    ("discord-toggle_deafen", "拒聽"),
    ("discord-toggle_voice_mode", "發話模式"),
    ("streamlabs-switch_scene", "換場景"),
    ("streamlabs-toggle_stream", "直播"),
    ("streamlabs-toggle_record", "錄影"),
    ("streamlabs-toggle_source_mute", "來源靜音"),
    ("launch_app", "打開程式"),
    ("set_brightness", "螢幕亮度"),
    ("brighter", "亮一點"),
    ("dimmer", "暗一點"),
    ("type_text", "常用文字"),
    ("timer", "計時器"),
    ("stopwatch", "碼表"),
    ("page-next", "下一頁"),
    ("page-prev", "上一頁"),
    ("page-first", "第一頁"),
    ("swap-output", "喇叭耳機"),
    ("alternate", "輪流"),
    ("screens-off", "關螢幕"),
    ("dial-next", "下個畫面"),
    ("dial-prev", "上個畫面"),
    ("other", "其他動作"),
];
/// Made by `scripts/draw-default-faces.mjs`: for every block one picture without its name and one with it.
/// One sheet for each language, because the names are on it.
fn built_in() -> &'static [u8] {
    match hub_lang::current() {
        "en" => include_bytes!("../assets/default-faces.en.png"),
        "zh-Hans" => include_bytes!("../assets/default-faces.zh-Hans.png"),
        "ja" => include_bytes!("../assets/default-faces.ja.png"),
        "de" => include_bytes!("../assets/default-faces.de.png"),
        _ => include_bytes!("../assets/default-faces.png"),
    }
}
const BUILT_IN_COLUMNS: u32 = 10;

/// The modules that show pictures.
const SCREENS: [ModuleModel; 2] = [ModuleModel::M4315, ModuleModel::M131E];
/// The built-in pictures are as large as a key.
pub(crate) const KEY_SIDE: u32 = 72;
/// Of a key that does nothing.
const BLANK: [u8; 3] = [0x11, 0x10, 0x15];

const MAX_FILE: usize = 180_000;
/// The pictures of a key that moves, side by side.
const FRAMES: u32 = 12;
const MAX_STRIP: usize = 900_000;
/// Single-key animated GIFs can be larger than static PNGs while staying safely bounded.
const MAX_GIF_FILE: usize = 1_500_000;
const MAX_FILES: usize = 512;
const MAX_TOTAL: u64 = 64 * 1024 * 1024;
const MAX_PER_REQUEST: usize = 64;
/// A new picture may not be part of the saved configuration yet.
const FRESH: Duration = Duration::from_secs(600);

/// The block that an action belongs to, like `blockOf` in `app/model.js`.
pub fn block_of(action: &BindingAction) -> &'static str {
    let id = match action {
        BindingAction::Sequence(_) => "sequence",
        BindingAction::Single(action) => match action {
            ActionKind::Media { command } => match command {
                MediaCommand::PlayPause => "play",
                MediaCommand::NextTrack => "next",
                MediaCommand::PrevTrack => "prev",
                MediaCommand::Stop => "stop",
                MediaCommand::VolumeMute => "mute",
            },
            ActionKind::Audio { target, op } => match (target, op) {
                (_, AudioOp::SwitchDefaultOutput(_)) => "output",
                (_, AudioOp::SwapDefaultOutput(..)) => "swap-output",
                (AudioTarget::DefaultInput, AudioOp::ToggleMute) => "mic",
                (AudioTarget::DefaultOutput, AudioOp::StepPercent(5)) => "louder",
                (AudioTarget::DefaultOutput, AudioOp::StepPercent(-5)) => "quieter",
                _ => "volume",
            },
            ActionKind::Hotkey { keys } => {
                let keys: Vec<_> = keys.iter().map(String::as_str).collect();
                match keys[..] {
                    ["Ctrl", "C"] => "copy",
                    ["Ctrl", "V"] => "paste",
                    ["Ctrl", "Z"] => "undo",
                    ["Win", "Shift", "S"] => "shot",
                    _ => "keyboard",
                }
            }
            ActionKind::OpenUrl { .. } => "web",
            ActionKind::Alternate { .. } => "alternate",
            ActionKind::SwitchProfile { .. } => "page",
            ActionKind::KeyPage { go } => match go {
                PageStep::Next => "page-next",
                PageStep::Previous => "page-prev",
                PageStep::First => "page-first",
            },
            ActionKind::DialPage { go } => match go {
                PageStep::Next | PageStep::First => "dial-next",
                PageStep::Previous => "dial-prev",
            },
            ActionKind::LaunchApp { .. } => "launch_app",
            ActionKind::SetBrightness { .. } => "set_brightness",
            ActionKind::StepBrightness { step: 0.. } => "brighter",
            ActionKind::StepBrightness { .. } => "dimmer",
            ActionKind::TypeText { .. } => "type_text",
            ActionKind::Timer {
                mode: hub_actions::TimerMode::Stopwatch,
                ..
            } => "stopwatch",
            ActionKind::Timer { .. } => "timer",
            ActionKind::ScreensOff => "screens-off",
            ActionKind::ExternalPlugin {
                plugin_id, action, ..
            } => {
                let id = format!("{plugin_id}-{action}");
                let known = BLOCKS.iter().find(|(block, _)| *block == id);
                known.map_or("other", |(block, _)| block)
            }
        },
    };
    debug_assert!(BLOCKS.iter().any(|(block, _)| *block == id));
    id
}

/// What the program calls a key that does this, before it is translated.
pub(crate) fn usual_name(action: &BindingAction) -> &'static str {
    let id = block_of(action);
    let block = BLOCKS.iter().find(|(block, _)| *block == id);
    block.map_or("", |(_, name)| name)
}

/// The name as the key shows it, like `nameOn` in `app/model.js`.
fn name_on(binding: &Binding) -> &str {
    if binding.hide_name {
        ""
    } else {
        &binding.label
    }
}

const SQUARE: &str = "2";
const ROUND: &str = "r2";
/// The styles are drawn by `app/key-art.js`; the plain one is from before there were any.
pub(crate) const USUAL_ART: &str = "twokey";
const PLAIN_ART: &str = "plain";

/// Everything that the drawn picture of a key depends on, like `lookOf` in `app/model.js`. The
/// number changes with the way pictures are drawn, so that old ones are not used any more. The
/// user's own picture counts in place of the block if the name is written on it. `art` is the style
/// that the user has chosen for all keys.
pub fn look_of(binding: &Binding, art: &str) -> String {
    let art = if art.is_empty() { USUAL_ART } else { art };
    let art = if art == PLAIN_ART {
        String::new()
    } else {
        format!("-{art}")
    };
    let label: String = name_on(binding).chars().take(16).collect();
    let own = binding.picture.as_deref().filter(|_| !label.is_empty());
    let subject = own.unwrap_or_else(|| block_of(&binding.action));
    // The screen of the dial is round and larger, so it has pictures of its own.
    let kind = if binding.model == ModuleModel::M131E {
        ROUND
    } else {
        SQUARE
    };
    let style = binding
        .style
        .as_ref()
        .filter(|s| **s != FaceStyle::default());
    let style = style.map_or_else(String::new, |style| {
        let text = |own: &Option<String>| own.clone().unwrap_or_default();
        let size = style.size.map_or("", |size| match size {
            NameSize::Small => "small",
            NameSize::Large => "large",
        });
        let place = style.place.map_or("", |place| match place {
            NamePlace::Top => "top",
            NamePlace::Only => "only",
        });
        let (icon, back) = (text(&style.icon), text(&style.back));
        format!("~{icon}~{back}~{size}~{place}")
    });
    format!("{kind}{art}{style}|{subject}|{label}")
}

const GESTURES: [Gesture; 5] = [
    Gesture::Increase,
    Gesture::Decrease,
    Gesture::Press,
    Gesture::HoldIncrease,
    Gesture::HoldDecrease,
];

/// The page once for every use that the dial has.
fn uses(page: &Profile) -> impl Iterator<Item = std::borrow::Cow<'_, Profile>> {
    let count = page.modes(&ModuleModel::M131E, 0);
    (0..count).map(|mode| page.in_modes(|_, _| mode))
}

/// What the dial shows for a moment after this movement, as if it were a control of its own; `None`
/// if there is nothing to tell. The same as `movedFace` in `app/model.js`.
pub fn moved_face(page: &Profile, gesture: Gesture) -> Option<Binding> {
    let own = |gesture| {
        let mut bindings = page.bindings.iter();
        bindings.find(|b| b.model == ModuleModel::M131E && b.gesture == gesture)
    };
    let face = page.face(&ModuleModel::M131E, 0)?;
    let turned = own(Some(gesture)).or_else(|| own(None))?;
    // What it brings is already the answer.
    if matches!(
        turned.action,
        BindingAction::Single(ActionKind::DialPage { .. })
    ) {
        return None;
    }
    let (mut shown, named) = match own(Some(gesture)) {
        Some(binding) => (binding.clone(), !std::ptr::eq(binding, face)),
        None if gesture.is_held() => return None,
        None => {
            let mut all = own(None)?.clone();
            if let BindingAction::Single(action) = all.action.clone() {
                all.action = gesture.turned(action).into();
            }
            // Every movement does the same, which the usual picture already says.
            if block_of(&all.action) == block_of(&own(None)?.action) {
                return None;
            }
            (all, false)
        }
    };
    // The name of the whole dial says nothing about one movement.
    if !named {
        let id = block_of(&shown.action);
        let name = BLOCKS.iter().find(|(block, _)| *block == id)?.1;
        shown.label = hub_lang::key(name).into();
    }
    shown.picture = shown.moved_picture.take();
    shown.hide_name = face.hide_name;
    shown.style = None;
    Some(shown)
}

/// What the dial shows as a number while this movement changes it. A picture that the user chose for
/// the movement comes first.
fn level_of(page: &Profile, gesture: Gesture) -> Option<Word> {
    let dial = ControlId {
        device_id: String::new(),
        model: ModuleModel::M131E,
        index: 0,
    };
    let binding = page.binding_for(&dial, Some(gesture))?;
    let own = binding.gesture.is_some() && binding.moved_picture.is_some();
    match &binding.action {
        _ if own => None,
        BindingAction::Single(ActionKind::Audio {
            op: AudioOp::SetPercent(_) | AudioOp::StepPercent(_),
            ..
        }) => Some(Word::Volume),
        BindingAction::Single(
            ActionKind::SetBrightness { .. } | ActionKind::StepBrightness { .. },
        ) => Some(Word::Brightness),
        _ => None,
    }
}

fn is_look(text: &str) -> bool {
    let mut parts = text.splitn(3, '|');
    let plain = |b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'~');
    let kind = parts
        .next()
        .filter(|kind| kind.len() <= 64 && kind.bytes().all(plain));
    matches!(
        kind.and_then(|kind| kind.split(['~', '-']).next()),
        Some(SQUARE | ROUND)
    ) && parts
        .next()
        .is_some_and(|b| is_name(b) || BLOCKS.iter().any(|(id, _)| *id == b))
        && parts
            .next()
            .is_some_and(|label| label.chars().count() <= 16)
}

/// Whether this can be the name of a kept picture.
pub(crate) fn is_name(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn fit(image: &SourceImage, side: u32) -> Option<RenderedFrame> {
    let target =
        DisplayTarget::new(side, side, ColorFormat::Rgba8, ByteOrder::LittleEndian).ok()?;
    Some(render(image, &target, FitMode::CenterCrop, [0; 3]))
}

/// The files, and which of them belongs to which look.
pub(crate) struct PictureStore {
    config: PathBuf,
    folder: PathBuf,
    looks: HashMap<String, String>,
    fresh: HashMap<String, Instant>,
}

impl PictureStore {
    /// Nothing is created before there is a picture to keep.
    pub fn open(config_path: &Path, config: &AppConfig) -> Self {
        let folder = config_path.with_file_name("pictures");
        let looks = fs::read(folder.join("looks.json"))
            .ok()
            .and_then(|raw| serde_json::from_slice::<HashMap<String, String>>(&raw).ok())
            .unwrap_or_default();
        let mut store = Self {
            config: config_path.into(),
            folder,
            looks,
            fresh: HashMap::new(),
        };
        store
            .looks
            .retain(|look, name| is_look(look) && is_name(name));
        store.sweep(config);
        store
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.png"))
    }

    fn files(&self) -> Vec<(String, u64)> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let name = name.strip_suffix(".png").filter(|name| is_name(name))?;
                Some((name.to_owned(), entry.metadata().ok()?.len()))
            })
            .collect()
    }

    /// Removes the pictures that no key uses. A name that is still in one of the configuration
    /// files counts as used, also when that file could not be read as a configuration.
    fn sweep(&mut self, config: &AppConfig) {
        let files = self.files();
        if files.is_empty() {
            self.looks.clear();
            return;
        }
        let bindings = || config.profiles.iter().flat_map(|p| &p.bindings);
        let moved = (config.profiles.iter()).flat_map(uses).flat_map(|page| {
            let faces = GESTURES.map(|gesture| moved_face(&page, gesture));
            faces.into_iter().flatten()
        });
        let mut used: std::collections::HashSet<_> = bindings()
            .map(|binding| look_of(binding, &config.key_art))
            .collect();
        used.extend(moved.map(|face| look_of(&face, &config.key_art)));
        self.fresh.retain(|_, since| since.elapsed() < FRESH);
        let fresh = &self.fresh;
        self.looks
            .retain(|look, name| used.contains(look) || fresh.contains_key(name));
        let mut written = serde_json::to_string(config).unwrap_or_default();
        for path in [self.config.clone(), self.config.with_extension("prev.json")] {
            written += &fs::read_to_string(path).unwrap_or_default();
        }
        let earlier = fs::read_dir(crate::history::folder(&self.config));
        for file in earlier.into_iter().flatten().flatten() {
            written += &fs::read_to_string(file.path()).unwrap_or_default();
        }
        for (name, _) in files {
            let kept = fresh.contains_key(&name)
                || self.looks.values().any(|n| *n == name)
                || written.contains(&name);
            if !kept {
                let _ = fs::remove_file(self.path(&name));
            }
        }
        // Whatever is left has a file.
        let there: Vec<_> = self.files().into_iter().map(|(name, _)| name).collect();
        self.looks.retain(|_, name| there.contains(name));
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        is_name(name).then(|| fs::read(self.path(name)).ok())?
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, path)
    }

    fn add(&mut self, png: &[u8], config: &AppConfig) -> Result<String, (u16, &'static str)> {
        let name = check(png)?;
        if !self.path(&name).is_file() {
            let full = |store: &Self| {
                let files = store.files();
                let bytes: u64 = files.iter().map(|(_, size)| size).sum();
                files.len() >= MAX_FILES || bytes + png.len() as u64 > MAX_TOTAL
            };
            if full(self) {
                self.sweep(config);
                if full(self) {
                    return Err((
                        507,
                        "圖片已經放滿了。請先把幾顆按鍵換回預設圖示，再試一次。",
                    ));
                }
            }
            self.write(&self.path(&name), png)
                .map_err(|_| (500, "圖片沒有存成功，請確認磁碟還有空間"))?;
        }
        self.fresh.insert(name.clone(), Instant::now());
        Ok(name)
    }

    pub fn list(&self) -> Value {
        json!({"looks": self.looks.keys().collect::<Vec<_>>()})
    }

    /// `{"faces":[{"look":…,"png":…}],"images":[…]}`, the pictures as Base64.
    pub fn put(&mut self, raw: &[u8], config: &AppConfig) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "圖片資料格式不對"))?;
        let list = |name: &str| body[name].as_array().cloned().unwrap_or_default();
        let (faces, images) = (list("faces"), list("images"));
        if faces.is_empty() && images.is_empty() || faces.len() + images.len() > MAX_PER_REQUEST {
            return Err((400, "一次請送 1 到 64 張圖片"));
        }
        let png = |value: &Value| {
            let text = value.as_str().ok_or((400, "圖片資料格式不對"))?;
            decode_base64(text).ok_or((400, "圖片資料格式不對"))
        };
        let mut names = Vec::new();
        for image in &images {
            names.push(self.add(&png(image)?, config)?);
        }
        for face in &faces {
            let look = face["look"].as_str().filter(|look| is_look(look));
            let look = look.ok_or((400, "圖片資料格式不對"))?.to_owned();
            let name = self.add(&png(&face["png"])?, config)?;
            self.looks.insert(look, name);
        }
        if !faces.is_empty() {
            let index = serde_json::to_vec(&self.looks).map_err(|_| (500, "圖片沒有存成功"))?;
            self.write(&self.folder.join("looks.json"), &index)
                .map_err(|_| (500, "圖片沒有存成功，請確認磁碟還有空間"))?;
        }
        Ok(json!({"images": names, "looks": self.looks.len()}))
    }

    pub fn get(&self, name: &str) -> ApiResult {
        let file = self.read(name).ok_or((404, "找不到這張圖片"))?;
        Ok(json!({"png": encode_base64(&file)}))
    }

    fn source(
        &self,
        wanted: &Wanted,
        system_muted: bool,
        timer_alert: impl Fn(u8) -> bool,
    ) -> Source {
        let Wanted::Key {
            look,
            block,
            named,
            own,
            active_own,
            state_kind,
        } = wanted
        else {
            return Source::Blank;
        };
        let is_active = match state_kind {
            StateKind::None => false,
            StateKind::SystemMute => system_muted,
            StateKind::Timer(slot) => timer_alert(*slot),
        };
        if is_active {
            if let Some(alt) = active_own.as_ref().filter(|name| self.path(name).is_file()) {
                return Source::File {
                    name: alt.clone(),
                    block: *block,
                    named: *named,
                    alert: false,
                };
            }
        }
        let own = own.as_ref().filter(|name| self.path(name).is_file());
        // With the name on it, once the page has drawn that. Until then the picture alone.
        let with_name = |own: &&String| look.split('|').nth(1) == Some(own.as_str());
        let drawn = || self.looks.get(look);
        let own = own.map(|own| drawn().filter(|_| with_name(&own)).unwrap_or(own));
        match own.or_else(drawn) {
            Some(name) => Source::File {
                name: name.clone(),
                block: *block,
                named: *named,
                alert: is_active,
            },
            None => Source::BuiltIn {
                block: *block,
                named: *named,
                alert: is_active,
            },
        }
    }
}

/// How many pictures a module shows, and the side of one.
fn screen(model: &ModuleModel) -> (usize, u32) {
    display_size(model).map_or((0, 0), |(slots, side)| (usize::from(slots), side))
}

/// The engine does not trust what the page made of a picture. Accepts static PNGs or animated GIFs.
fn check(bytes: &[u8]) -> Result<String, (u16, &'static str)> {
    const WRONG: (u16, &str) = (400, "圖片要先在網頁裁好，才能存起來");
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        if bytes.len() > MAX_GIF_FILE {
            return Err((413, "動圖太大，請選 1.5 MB 以內的 GIF"));
        }
        let target =
            DisplayTarget::new(KEY_SIDE, KEY_SIDE, ColorFormat::Rgba8, ByteOrder::BigEndian)
                .map_err(|_| WRONG)?;
        let anim = render_icon(bytes, &target, FitMode::CenterCrop, BLANK).map_err(|_| WRONG)?;
        let key = anim.frames().first().map(|f| f.frame.key()).ok_or(WRONG)?;
        return Ok(format!("{:032x}", key.as_u128()));
    }
    if bytes.len() > MAX_STRIP {
        return Err((413, "圖片太大"));
    }
    // The size is in the header, so nothing big is decoded.
    let side = bytes
        .get(..24)
        .filter(|head| head.starts_with(b"\x89PNG\r\n\x1a\n"))
        .map(|head| {
            let number = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().unwrap());
            (number(16), number(20))
        });
    let sides = SCREENS.map(|model| screen(&model).1);
    let side = match side {
        Some((w, KEY_SIDE)) if w == KEY_SIDE * FRAMES => {
            let image = decode_png(bytes).map_err(|_| WRONG)?;
            let strip = DisplayTarget::new(w, KEY_SIDE, ColorFormat::Rgba8, ByteOrder::BigEndian);
            let strip = strip.map_err(|_| WRONG)?;
            let key = render(&image, &strip, FitMode::CenterCrop, [0; 3]).key();
            return Ok(format!("{:032x}", key.as_u128()));
        }
        Some((w, h)) if w == h && sides.contains(&w) => w,
        _ => return Err(WRONG),
    };
    if bytes.len() > MAX_FILE {
        return Err((413, "圖片太大"));
    }
    let image = decode_png(bytes).map_err(|_| WRONG)?;
    let key = fit(&image, side).ok_or(WRONG)?.key();
    Ok(format!("{:032x}", key.as_u128()))
}

/// What a key should show, as far as the configuration says.
#[derive(Clone, PartialEq, Debug)]
enum Wanted {
    Blank,
    Key {
        look: String,
        block: usize,
        named: bool,
        own: Option<String>,
        active_own: Option<String>,
        state_kind: StateKind,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StateKind {
    None,
    SystemMute,
    Timer(u8),
}

impl Wanted {
    fn of(binding: &Binding, art: &str) -> Self {
        let id = block_of(&binding.action);
        let block = BLOCKS.iter().position(|(b, _)| *b == id);
        let block = block.unwrap_or(BLOCKS.len() - 1);
        let state_kind = match id {
            "mute" => StateKind::SystemMute,
            "timer" | "stopwatch" => StateKind::Timer(binding.control_index),
            _ => StateKind::None,
        };
        Self::Key {
            look: look_of(binding, art),
            block,
            named: name_on(binding) == hub_lang::key(BLOCKS[block].1),
            own: binding.picture.clone(),
            active_own: binding.active_picture.clone(),
            state_kind,
        }
    }
}

/// Everything that the active page of keys wants to be seen on the modules.
#[derive(Default)]
struct Wishes {
    /// The first page of the set of keys that is in use.
    page: String,
    /// The style of the icons, and whether it stands still.
    art: String,
    still: bool,
    /// Which page of it is in use, and how many there are.
    number: (u8, u8),
    dial: Option<Shown>,
    /// The others that take turns with it: they are kept fresh, so that turning shows them at once.
    dial_others: Vec<Shown>,
    marquee_speed: MarqueeSpeed,
    /// For each of [`GESTURES`], what the dial shows as a number.
    levels: [Option<Word>; 5],
    /// For each of [`SCREENS`].
    screens: Vec<Vec<Wanted>>,
    /// What the dial shows for a moment, for each of [`GESTURES`]. Known beforehand, because the
    /// dispatcher is busy with the very movement that needs it.
    moved: [Option<Wanted>; 5],
    lights: Vec<Light>,
    turns: Vec<PictureTurn>,
    /// Keys that show a value instead of their picture.
    key_faces: Vec<KeyFace>,
    resting: Option<Resting>,
}
impl Wishes {
    fn of<B: ActionBackend>(dispatcher: &FlowDispatcher<B>) -> Self {
        let page = dispatcher.active_profile();
        let page = page.as_deref();
        let art = dispatcher.key_art();
        let several = (dispatcher.knob_modes().iter()).any(|(m, ..)| *m == ModuleModel::M131E);
        let on = |model: &ModuleModel| {
            let slots = 0..screen(model).0 as u8;
            let face = |slot| page.and_then(|p| p.face(model, slot));
            slots
                .map(|slot| face(slot).map_or(Wanted::Blank, |face| Wanted::of(face, art)))
                .collect()
        };
        let moved = |gesture| match page {
            // Pressing brought another use, so that is what it shows.
            Some(page) if several && gesture == Gesture::Press => {
                page.face(&ModuleModel::M131E, 0).cloned()
            }
            page => page.and_then(|p| moved_face(p, gesture)),
        };
        let mut dial_others = page.map(Profile::dial_pages).unwrap_or_default();
        let at = dispatcher.dial_page(Instant::now());
        let dial = (at < dial_others.len()).then(|| dial_others.remove(at));
        Self {
            page: dispatcher.active_set().into(),
            art: if art.is_empty() { USUAL_ART } else { art }.into(),
            still: dispatcher.key_art_still(),
            number: dispatcher.page_number(),
            dial,
            dial_others,
            marquee_speed: page.and_then(|p| p.marquee_speed).unwrap_or_default(),
            levels: GESTURES.map(|gesture| page.and_then(|p| level_of(p, gesture))),
            screens: SCREENS.iter().map(on).collect(),
            moved: GESTURES
                .map(|gesture| moved(gesture).as_ref().map(|face| Wanted::of(face, art))),
            lights: page.map(|p| p.lights.clone()).unwrap_or_default(),
            turns: dispatcher.picture_turns().to_vec(),
            key_faces: page.map(|p| p.key_faces.clone()).unwrap_or_default(),
            resting: page.and_then(|p| p.resting.clone()),
        }
    }
}
/// How long the dial shows what a movement did.
const MOVED: Duration = Duration::from_millis(1500);

#[derive(Clone, PartialEq, Debug)]
enum Source {
    Blank,
    /// As if the screen was off.
    Dark,
    Reading(Reading),
    KeyReading(Reading),
    /// A picture of the dial at one moment, in a style that moves: which one of the background it
    /// is, and which one of what a movement brings.
    Moving {
        under: Box<Source>,
        at: u32,
        step: Option<(Gesture, u32)>,
    },
    /// Red for a moment, over what is there otherwise.
    Failed(Box<Source>),
    TimerFace {
        label: String,
        phase: &'static str,
        alerting: bool,
    },
    NowPlaying(NowPlaying, MarqueeSpeed),
    BuiltIn {
        block: usize,
        named: bool,
        alert: bool,
    },
    /// With what to show should the file turn out to be damaged.
    File {
        name: String,
        block: usize,
        named: bool,
        alert: bool,
    },
}

/// Decodes the built-in pictures at most once per round, and does not keep them.
#[derive(Default)]
struct Artist {
    built_in: Option<SourceImage>,
    pen: Option<Pen>,
    skins: Option<Arc<Skins>>,
    words: Written,
}
/// The number and words of the dial as they were drawn last, and for which version of the style.
/// They stay the same while the background moves.
type Written = Arc<Mutex<Option<(Reading, u64, Vec<u8>)>>>;

/// A movement as the sheets of a style call it.
fn sheet_of(gesture: Gesture) -> &'static str {
    match gesture {
        Gesture::Increase => "move-right",
        Gesture::Decrease => "move-left",
        Gesture::Press => "move-press",
        Gesture::LongPress => "move-long",
        Gesture::DoublePress => "move-double",
        Gesture::HoldIncrease => "move-hold_right",
        Gesture::HoldDecrease => "move-hold_left",
    }
}
fn one_picture(frame: RenderedFrame) -> Option<AnimatedIcon> {
    let delay_ms = 100;
    AnimatedIcon::new(vec![AnimationFrame { frame, delay_ms }], LoopMode::Forever).ok()
}
impl Artist {
    fn pen(&mut self) -> Option<&Pen> {
        if self.pen.is_none() {
            self.pen = Pen::new();
        }
        self.pen.as_ref()
    }
    /// A value on the dial in the style of the icons, from back to front: the background, the scene
    /// for the level, what a movement brings, and the figure with the number and the words.
    fn scenery(
        &mut self,
        reading: &Reading,
        skin: &Skin,
        at: u32,
        step: Option<(Gesture, u32)>,
    ) -> Option<Vec<u8>> {
        let skins = self.skins.clone()?;
        let mut pixels =
            [BLANK[0], BLANK[1], BLANK[2], 255].repeat((skins::SIDE * skins::SIDE) as usize);
        skins
            .sheet(ground(reading, &skin.look))?
            .over(at, &mut pixels);
        if let Some(scene) = Scene::of(reading, &skin.look) {
            let muted = if scene.muted { "-muted" } else { "" };
            let sheet = skins.sheet(&format!("level-{}{muted}", scene.kind));
            if let Some(sheet) = sheet {
                sheet.over(scene.step(), &mut pixels);
            }
        }
        if let Some((gesture, at)) = step {
            if let Some(sheet) = skins.sheet(sheet_of(gesture)) {
                sheet.over(at, &mut pixels);
            }
        }
        let written = Arc::clone(&self.words);
        let mut written = lock(&written);
        let same = |(old, version, _): &&(Reading, u64, Vec<u8>)| {
            old == reading && *version == skin.version
        };
        if written.as_ref().filter(same).is_none() {
            let words = self.pen()?.words(reading, skin, &skins)?;
            *written = Some((*reading, skin.version, words));
        }
        blend(&mut pixels, &written.as_ref()?.2);
        Some(pixels)
    }

    fn icon(&mut self, source: &Source, store: &PictureStore, side: u32) -> Option<AnimatedIcon> {
        let target =
            DisplayTarget::new(side, side, ColorFormat::Rgba8, ByteOrder::BigEndian).ok()?;
        let skin = self.skins.as_ref().and_then(|skins| skins.now());
        match source {
            Source::Moving { under, at, step } => {
                let pixels = match (&**under, &skin) {
                    (Source::Reading(reading), Some(skin)) => {
                        self.scenery(reading, skin, *at, *step)
                    }
                    (under, _) => {
                        let icon = self.icon(under, store, side)?;
                        let mut pixels = icon.frames().first()?.frame.bytes().to_vec();
                        let sheet = step
                            .and_then(|(gesture, _)| self.skins.as_ref()?.sheet(sheet_of(gesture)));
                        if let (Some(sheet), Some((_, at))) = (sheet, step) {
                            sheet.over(*at, &mut pixels);
                        }
                        Some(pixels)
                    }
                };
                let Some(pixels) = pixels else {
                    return self.icon(under, store, side);
                };
                one_picture(fit(
                    &SourceImage::from_rgba8(side, side, pixels).ok()?,
                    side,
                )?)
            }
            Source::Failed(under) => {
                let icon = self.icon(under, store, side)?;
                let frame = red(&icon.frames().first()?.frame, side)?;
                let delay_ms = 100;
                let frames = vec![AnimationFrame { frame, delay_ms }];
                AnimatedIcon::new(frames, LoopMode::Forever).ok()
            }
            Source::File {
                name,
                block,
                named,
                alert,
            } => {
                if let Some(raw) = store.read(name) {
                    if raw.starts_with(b"GIF87a") || raw.starts_with(b"GIF89a") {
                        if let Ok(anim) = render_icon(&raw, &target, FitMode::CenterCrop, BLANK) {
                            let frames: Vec<AnimationFrame> = anim
                                .frames()
                                .iter()
                                .map(|f| AnimationFrame {
                                    frame: if *alert {
                                        tint_red_border(&f.frame, side)
                                    } else {
                                        f.frame.clone()
                                    },
                                    delay_ms: f.delay_ms.max(100),
                                })
                                .collect();
                            if let Ok(out) = AnimatedIcon::new(frames, LoopMode::Forever) {
                                return Some(out);
                            }
                        }
                    } else if let Ok(image) = decode_png(&raw) {
                        if side == KEY_SIDE && image.size() == (KEY_SIDE * FRAMES, KEY_SIDE) {
                            let motion = skin.as_ref().map(|skin| (skin.still, skin.look.motion));
                            let still = motion.is_some_and(|(still, _)| still);
                            let delay = motion.and_then(|(_, motion)| motion);
                            let delay_ms = delay.map_or(220, |motion| motion.key_delay);
                            let frames = (0..if still { 1 } else { FRAMES }).map(|at| {
                                let frame = fit(&image.tile(KEY_SIDE, at, 0)?, side)?;
                                let frame = match alert {
                                    true => tint_red_border(&frame, side),
                                    false => frame,
                                };
                                Some(AnimationFrame { frame, delay_ms })
                            });
                            let frames: Option<Vec<_>> = frames.collect();
                            return AnimatedIcon::new(frames?, LoopMode::Forever).ok();
                        }
                        if let Some(frame) = fit(&image, side) {
                            let frame = if *alert {
                                tint_red_border(&frame, side)
                            } else {
                                frame
                            };
                            return AnimatedIcon::new(
                                vec![AnimationFrame {
                                    frame,
                                    delay_ms: 100,
                                }],
                                LoopMode::Forever,
                            )
                            .ok();
                        }
                    }
                }
                let frame = self.built_in(*block, *named, side)?;
                let frame = if *alert {
                    tint_red_border(&frame, side)
                } else {
                    frame
                };
                AnimatedIcon::new(
                    vec![AnimationFrame {
                        frame,
                        delay_ms: 100,
                    }],
                    LoopMode::Forever,
                )
                .ok()
            }
            Source::TimerFace {
                label,
                phase,
                alerting,
            } => {
                let frame = fit(&self.pen()?.draw_timer_tile(label, phase, *alerting)?, side)?;
                AnimatedIcon::new(
                    vec![AnimationFrame {
                        frame,
                        delay_ms: 100,
                    }],
                    LoopMode::Forever,
                )
                .ok()
            }
            Source::NowPlaying(song, speed) => song_face(song, *speed, side, self.skins.as_deref()),
            Source::Blank | Source::Dark => {
                let color = if *source == Source::Dark {
                    [0; 3]
                } else {
                    BLANK
                };
                let frame = fit(&SourceImage::from_rgb888(1, 1, &color).ok()?, side)?;
                AnimatedIcon::new(
                    vec![AnimationFrame {
                        frame,
                        delay_ms: 100,
                    }],
                    LoopMode::Forever,
                )
                .ok()
            }
            Source::Reading(reading) | Source::KeyReading(reading) => {
                let skins = self.skins.clone();
                let image = match (source, skins, skin) {
                    (Source::KeyReading(_), Some(skins), _) => {
                        self.pen()?.draw_key(reading, &skins)?
                    }
                    (_, Some(_), Some(skin)) => match self.scenery(reading, &skin, 0, None) {
                        Some(pixels) => SourceImage::from_rgba8(side, side, pixels).ok()?,
                        None => self.pen()?.draw(reading)?,
                    },
                    _ => self.pen()?.draw(reading)?,
                };
                let frame = fit(&image, side)?;
                AnimatedIcon::new(
                    vec![AnimationFrame {
                        frame,
                        delay_ms: 100,
                    }],
                    LoopMode::Forever,
                )
                .ok()
            }
            Source::BuiltIn {
                block,
                named,
                alert,
            } => {
                let frame = self.built_in(*block, *named, side)?;
                let frame = if *alert {
                    tint_red_border(&frame, side)
                } else {
                    frame
                };
                AnimatedIcon::new(
                    vec![AnimationFrame {
                        frame,
                        delay_ms: 100,
                    }],
                    LoopMode::Forever,
                )
                .ok()
            }
        }
    }

    fn built_in(&mut self, block: usize, named: bool, side: u32) -> Option<RenderedFrame> {
        if self.built_in.is_none() {
            self.built_in = decode_png(built_in()).ok();
        }
        let at = block as u32 * 2 + u32::from(named);
        let all = self.built_in.as_ref()?;
        let one = all.tile(KEY_SIDE, at % BUILT_IN_COLUMNS, at / BUILT_IN_COLUMNS)?;
        if side == KEY_SIDE {
            return fit(&one, side);
        }
        // Smaller on the dial, so that the round edge cuts nothing off. The border goes on outwards.
        let small = side * 4 / 5;
        let (inner, edge) = (fit(&one, small)?, (side - small) / 2);
        let near = |at: u32| at.saturating_sub(edge).min(small - 1);
        let mut pixels = Vec::with_capacity((side * side * 3) as usize);
        for y in 0..side {
            for x in 0..side {
                let at = ((near(y) * small + near(x)) * 4) as usize;
                pixels.extend_from_slice(&inner.bytes()[at..at + 3]);
            }
        }
        fit(&SourceImage::from_rgb888(side, side, &pixels).ok()?, side)
    }
}

/// Draws a vivid red status frame + subtle red tint over an RGBA8 frame (for muted / alerting keys).
/// The whole picture in red, with a cross that can be told without the colour.
fn red(frame: &RenderedFrame, side: u32) -> Option<RenderedFrame> {
    let mut bytes = frame.bytes().to_vec();
    let half = side as f32 / 2.0;
    for (at, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (at as u32 % side) as f32 + 0.5 - half;
        let y = (at as u32 / side) as f32 + 0.5 - half;
        let arm = (x.abs() - y.abs()).abs() < half / 7.0 && x.abs() < half / 2.2;
        *pixel = if arm {
            [255, 255, 255, 255]
        } else {
            [190 + pixel[0] / 4, pixel[1] / 5, pixel[2] / 5, 255]
        };
    }
    fit(&SourceImage::from_rgba8(side, side, bytes).ok()?, side)
}

fn tint_red_border(frame: &RenderedFrame, side: u32) -> RenderedFrame {
    let mut bytes = frame.bytes().to_vec();
    let border = (side / 16).clamp(3, 8);
    for y in 0..side {
        for x in 0..side {
            let at = ((y * side + x) * 4) as usize;
            if at + 3 >= bytes.len() {
                continue;
            }
            let on_edge = x < border || y < border || x + border >= side || y + border >= side;
            if on_edge {
                bytes[at] = 238;
                bytes[at + 1] = 44;
                bytes[at + 2] = 44;
                bytes[at + 3] = 255;
            } else {
                bytes[at] = bytes[at].saturating_add(48);
                bytes[at + 1] = (u16::from(bytes[at + 1]) * 3 / 4) as u8;
                bytes[at + 2] = (u16::from(bytes[at + 2]) * 3 / 4) as u8;
            }
        }
    }
    let src = SourceImage::from_rgba8(side, side, bytes).ok();
    src.and_then(|s| fit(&s, side))
        .unwrap_or_else(|| frame.clone())
}

/// Of a title that moves.
const MOST_FRAMES: i32 = 150;
/// Where the title is on a screen of 240 pixels: left, top, right, bottom.
pub(crate) const SONG_TITLE: [i32; 4] = [26, 152, 214, 182];

/// What the dial shows for a track. The page gets the same pictures.
pub(crate) fn song_face(
    song: &NowPlaying,
    speed: MarqueeSpeed,
    side: u32,
    skins: Option<&Skins>,
) -> Option<AnimatedIcon> {
    let skin = skins.and_then(|skins| skins.now().zip(skins.sheet("open")));
    let mut ground = [BLANK[0], BLANK[1], BLANK[2], 255].repeat((side * side) as usize);
    let mut inks = [
        [244, 241, 236],
        [180, 176, 189],
        [63, 206, 120],
        [255, 169, 46],
    ];
    if let Some((skin, open)) = skin.filter(|_| side == skins::SIDE) {
        open.over(0, &mut ground);
        let look = &skin.look;
        inks = [look.ink, look.soft, look.tones.green, look.tones.amber];
    }
    let inner_side = (side * 52 / 100).max(16);
    let inner_target = DisplayTarget::new(
        inner_side,
        inner_side,
        ColorFormat::Rgba8,
        ByteOrder::LittleEndian,
    )
    .ok()?;
    let inner = song
        .thumbnail
        .as_deref()
        .and_then(|bytes| render_icon(bytes, &inner_target, FitMode::Contain, [17, 16, 21]).ok())
        .and_then(|anim| anim.frames().first().map(|f| f.frame.clone()));
    compose_dial_cover_animation(
        inner.as_ref(),
        side,
        inner_side,
        ground,
        inks,
        (&song.title, &song.artist, song.playing),
        speed,
    )
}

/// Centers the album cover in the upper circle, stamps crisp title/artist below, and paints a status ring.
/// Automatically builds a smooth multi-frame marquee animation when the title exceeds the circular width.
fn compose_dial_cover_animation(
    cover: Option<&RenderedFrame>,
    side: u32,
    inner_side: u32,
    ground: Vec<u8>,
    inks: [[u8; 3]; 4],
    (title, artist, playing): (&str, &str, bool),
    marquee_speed: MarqueeSpeed,
) -> Option<AnimatedIcon> {
    let [ink, soft, plays, rests] = inks;
    let mut base = ground.clone();
    let offset_x = (side.saturating_sub(inner_side)) / 2;
    let offset_y = (side / 10).min(side.saturating_sub(inner_side));
    if let Some(cover) = cover {
        let src = cover.bytes();
        for y in 0..inner_side {
            for x in 0..inner_side {
                let s_at = ((y * inner_side + x) * 4) as usize;
                let d_at = (((y + offset_y) * side + (x + offset_x)) * 4) as usize;
                if s_at + 3 < src.len() && d_at + 3 < base.len() {
                    base[d_at..d_at + 4].copy_from_slice(&src[s_at..s_at + 4]);
                }
            }
        }
    }
    // Dark scrim across the lower area so song title & artist stay crisp.
    let scrim_top = (side * 58 / 100).min(side);
    for y in scrim_top..side {
        let alpha = ((y - scrim_top) as f32 / (side - scrim_top).max(1) as f32).min(1.0) * 0.85;
        let inv = 1.0 - alpha;
        for x in 0..side {
            let at = ((y * side + x) * 4) as usize;
            for at in at..at + 3 {
                base[at] = (base[at] as f32 * inv + ground[at] as f32 * alpha).round() as u8;
            }
        }
    }
    if !artist.trim().is_empty() {
        hub_win32::text::draw_text_rgba(
            &mut base,
            side,
            side,
            artist.trim(),
            (side as i32 * 16 / 240).max(10),
            false,
            soft,
            (
                (side as i32) * 34 / 240,
                (side as i32) * 182 / 240,
                (side as i32) * 206 / 240,
                (side as i32) * 206 / 240,
            ),
            true,
        );
    }
    let center = side as f32 / 2.0;
    let outer_r = center - 4.0;
    let inner_r = outer_r - (side as f32 / 28.0).max(5.0);
    let accent = if playing { plays } else { rests };
    for y in 0..side {
        for x in 0..side {
            let dx = x as f32 + 0.5 - center;
            let dy = y as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let at = ((y * side + x) * 4) as usize;
            if dist > outer_r {
                base[at..at + 4].copy_from_slice(&ground[at..at + 4]);
            } else if dist >= inner_r {
                base[at] = accent[0];
                base[at + 1] = accent[1];
                base[at + 2] = accent[2];
                base[at + 3] = 255;
            }
        }
    }

    let display_title = if title.trim().is_empty() {
        hub_lang::tr("目前沒有播歌")
    } else {
        title.trim()
    };
    let font_px = (side as i32 * 22 / 240).max(12);
    let title_rect: (i32, i32, i32, i32) = SONG_TITLE.map(|n| side as i32 * n / 240).into();
    let avail_w = title_rect.2 - title_rect.0;
    let width = |text: &str| hub_win32::text::measure_text_width(text, font_px, true);
    let title_w = width(display_title);

    if marquee_speed == MarqueeSpeed::Off || title_w <= avail_w || title_w == 0 {
        hub_win32::text::draw_text_rgba(
            &mut base,
            side,
            side,
            display_title,
            font_px,
            true,
            ink,
            title_rect,
            true,
        );
        let frame = fit(&SourceImage::from_rgba8(side, side, base).ok()?, side)?;
        return AnimatedIcon::new(
            vec![AnimationFrame {
                frame,
                delay_ms: 100,
            }],
            LoopMode::Forever,
        )
        .ok();
    }

    let (step_px, delay_ms) = match marquee_speed {
        MarqueeSpeed::Slow => (5, 420u32),
        MarqueeSpeed::Normal => (7, 320u32),
        MarqueeSpeed::Fast => (10, 200u32),
        MarqueeSpeed::Off => unreachable!(),
    };
    // Every step is as wide as any other, whatever the title. So a very long one has to end earlier,
    // or there would be too many pictures.
    let most = MOST_FRAMES * step_px - 60;
    let mut short = display_title.to_owned();
    while title_w > most && width(&short) > most && short.pop().is_some() {}
    let display_title = if short.len() < display_title.len() {
        &format!("{}…", short.trim_end())
    } else {
        display_title
    };
    let spaced = format!("{display_title}      ");
    let cycle_w =
        hub_win32::text::measure_text_width(&spaced, font_px, true).max(width(display_title) + 48);
    let doubled = format!("{spaced}{display_title}");
    let frame_count = (cycle_w / step_px).max(2) as usize;
    let mut frames = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let mut bytes = base.clone();
        let offset = (i as i32 * cycle_w) / (frame_count as i32);
        hub_win32::text::draw_text_rgba_scrolled(
            &mut bytes,
            side,
            side,
            &doubled,
            font_px,
            true,
            ink,
            title_rect,
            false,
            Some(offset),
        );
        if let Some(frame) = SourceImage::from_rgba8(side, side, bytes)
            .ok()
            .and_then(|s| fit(&s, side))
        {
            frames.push(AnimationFrame { frame, delay_ms });
        }
    }
    AnimatedIcon::new(frames, LoopMode::Forever).ok()
}

/// How long to wait after each failed try. After the last one it needs a change, a reconnect or the
/// user to try again.
pub(crate) const WAITS: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
];
const SCAN: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(250);

struct Panel {
    model: ModuleModel,
    simulated: bool,
    /// How its pictures are turned to be upright.
    turns: u8,
    /// The same, as it follows from how the module is mounted.
    mounted: u8,
    /// What is bound to each key, `None` before the first round.
    bound: Vec<Option<Source>>,
    sent: Vec<bool>,
    failures: usize,
    next: Instant,
    resets: u64,
    /// The official software has the panel now.
    lent: bool,
    /// The film that is on the keys instead of their pictures, and the tile on each of them.
    film: Option<(Arc<Film>, Vec<Option<usize>>)>,
    /// The brightness that was sent.
    light: Option<u8>,
    /// How bright the screen was before it was switched off, if the user has set nothing.
    before: Option<u8>,
}
impl Panel {
    fn new(now: Instant, model: ModuleModel, simulated: bool) -> Self {
        let slots = screen(&model).0;
        Self {
            model,
            simulated,
            turns: 0,
            mounted: 0,
            bound: vec![None; slots],
            sent: vec![false; slots],
            failures: 0,
            next: now,
            resets: 0,
            lent: false,
            film: None,
            light: None,
            before: None,
        }
    }
    /// The others would fail as well. Waiting for the official software to end is no failure: that
    /// can take as long as it wants.
    fn failed(&mut self, now: Instant, official: bool) {
        self.lent = official;
        if official {
            self.failures = 0;
            self.next = now + SCAN;
        } else {
            self.next = now + WAITS.get(self.failures).copied().unwrap_or_default();
            self.failures += 1;
        }
    }
    fn worked(&mut self) {
        self.failures = 0;
        self.lent = false;
    }
    fn waits(&self, now: Instant) -> bool {
        self.failures > WAITS.len() || now < self.next
    }
    fn begin_again(&mut self, now: Instant) {
        self.failures = 0;
        self.next = now;
    }
    fn state(&self, sent: bool) -> &'static str {
        match () {
            () if sent => "sent",
            () if self.lent => "official_software",
            () if self.failures > WAITS.len() => "failed",
            () if self.film.is_some() => "wall",
            () => "sending",
        }
    }
    fn describe(&self, id: &str) -> Value {
        json!({"logical_id": id, "model": self.model.as_code(), "simulated": self.simulated,
            "state": self.state(self.sent.iter().all(|sent| *sent)), "turns": self.turns,
            "keys": self.sent.iter().map(|sent| self.state(*sent)).collect::<Vec<_>>()})
    }
}

type Status = Arc<Mutex<Vec<Value>>>;

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps every connected screen showing what the configuration says, upright however the module is
/// mounted.
struct Keeper<T> {
    transport: T,
    display: SharedDisplay,
    store: Arc<Mutex<PictureStore>>,
    official: Box<dyn Fn() -> bool + Send>,
    stop: Arc<AtomicBool>,
    status: Status,
    panels: HashMap<String, Panel>,
    lamps: Lamps,
    wall: Arc<Wall>,
    gauges: Arc<Gauges>,
    backlight: Arc<Backlight>,
    alerts: Arc<Alerts>,
    timers: SharedTimers,
    now_playing: Arc<NowPlayingReader>,
    started_at: Instant,
    scan: Option<Instant>,
    /// Where the modules sat when they were last listed, and that it has been so twice and nobody
    /// was told yet.
    seats: (Vec<BoardSeat>, bool),
    /// The screens whose action did not work, and since when.
    failed: HashMap<(ModuleModel, u8), Instant>,
    /// Since when an agent waits for the user.
    called: Option<Instant>,
    /// The version of the style that is on the screens.
    version: u64,
    /// The movement of the dial that is being shown, and since when.
    step: Option<(Gesture, Instant)>,
    words: Written,
}
/// How long a screen says so, and how long it is red or not meanwhile.
const FAILED: Duration = Duration::from_millis(2000);
const BLINK: Duration = Duration::from_millis(400);
/// How long each of the two pictures is there while an agent waits for the user.
const CALL: Duration = Duration::from_millis(700);

impl<T: HidTransport> Keeper<T> {
    fn look_for_panels(&mut self, now: Instant) {
        if self.scan.is_some_and(|scan| now < scan) {
            return;
        }
        self.scan = Some(now + SCAN);
        // That the list fails does not mean that a panel is gone.
        let Ok(devices) = self.transport.discover() else {
            return;
        };
        self.lamps.look(&devices, &self.display, now);
        self.look_at_board(&devices);
        let there: Vec<_> = devices
            .iter()
            .filter(|d| SCREENS.contains(&d.model))
            .take(8)
            .collect();
        let display = &self.display;
        self.panels.retain(|id, _| {
            let keep = there.iter().any(|d| d.logical_id == *id);
            if !keep {
                lock(display).on_device_disconnected(id);
            }
            keep
        });
        for device in there {
            let id = &device.logical_id;
            let new = || Panel::new(now, device.model.clone(), device.simulated);
            let panel = self.panels.entry(id.clone()).or_insert_with(new);
            // While the place is not known, the last one counts.
            let turns = device.placement.map(|p| p.turns_to_upright());
            panel.mounted = turns.unwrap_or(panel.mounted);
        }
    }

    /// Modules come one after the other when the base is plugged in, so an arrangement counts only
    /// when it is seen a second time, and only when the place of every module is known.
    fn look_at_board(&mut self, devices: &[DeviceDescriptor]) {
        let seat = |d: &DeviceDescriptor| {
            d.placement.map(|p| BoardSeat {
                model: d.model.clone(),
                column: p.column,
                row: p.row,
                rotation_degrees: p.rotation_degrees,
            })
        };
        let modules = devices.iter().filter(|d| d.model != ModuleModel::M0064);
        let seats: Option<Vec<_>> = modules.map(seat).collect();
        let seats = seats.unwrap_or_default();
        let again = !seats.is_empty() && seats == self.seats.0;
        self.seats = (seats, again);
    }

    /// `moved`: what was just done with the dial, and the level that came of it. Returns when the
    /// next frame of a film is due.
    fn round(
        &mut self,
        now: Instant,
        wishes: &Wishes,
        moved: Option<(Gesture, Option<u8>)>,
    ) -> Option<Duration> {
        self.look_for_panels(now);
        let skins = Arc::clone(self.gauges.skins());
        skins.choose(&wishes.art, wishes.still);
        if skins.version() != self.version {
            self.version = skins.version();
            for panel in self.panels.values_mut() {
                panel.bound.fill(None);
            }
        }
        for (id, panel) in &mut self.panels {
            let own = wishes.turns.iter().find(|own| own.model == panel.model);
            let turns = own.map_or(panel.mounted, |own| own.turns);
            if turns != panel.turns {
                panel.turns = turns;
                lock(&self.display).turn_pictures(id, turns);
                panel.sent.fill(false);
                panel.begin_again(now);
            }
        }
        let (volume_percent, muted) = self.gauges.volume_state();
        let needs_temp = wishes
            .lights
            .iter()
            .any(|l| l.effect == hub_flow::Glow::ByTemperature);
        let temperature_c = if needs_temp {
            self.gauges.temperature_peak()
        } else {
            None
        };
        let alert_flash = {
            let mut timers = lock_timers(&self.timers);
            timers.tick(now);
            timers.flash_color(now).filter(|_| self.alerts.timer())
        };
        let notice = self.alerts.look(&self.gauges, now).map(|it| it.light());
        let light_ctx = LightContext {
            temperature_c,
            volume_percent,
            muted,
            alert_flash,
            notice,
            dark: self.backlight.is_dark(),
        };
        (self.lamps).round(
            &mut self.transport,
            &self.display,
            &wishes.lights,
            light_ctx,
            now,
        );
        let mut wanted = wishes.screens.clone();
        let level = moved.and_then(|(_, level)| level);
        let moved = GESTURES
            .iter()
            .position(|g| moved.is_some_and(|(m, _)| m == *g));
        let word = moved.and_then(|at| wishes.levels[at]);
        // The number comes a moment after the movement. No other picture is worth sending for that.
        let soon = word.is_some() && level.is_none() && !self.gauges.simulated();
        let moved = moved.and_then(|at| wishes.moved[at].clone());
        let show_now_playing = moved.is_none()
            && wishes
                .dial
                .is_some_and(|dial| dial.face == DialFace::NowPlaying);
        let reading = match (word, level) {
            (Some(word), Some(_)) => Some(Reading::Percent(word, level)),
            _ if moved.is_some() && !soon => None,
            _ if show_now_playing => None,
            _ => wishes.dial.map(|shown| self.gauges.read(shown)),
        };
        for shown in &wishes.dial_others {
            self.gauges.read(*shown);
        }
        if let Some(face) = moved.filter(|_| !soon) {
            for (model, keys) in SCREENS.iter().zip(&mut wanted) {
                if *model == ModuleModel::M131E {
                    keys.fill(face.clone());
                }
            }
        }
        let dark = light_ctx.dark;
        let film = (self.wall.playing(now, &wishes.page)).filter(|_| !dark);
        let any_timer_active;
        let mut sources: HashMap<ModuleModel, Vec<Source>> = {
            let store = lock(&self.store);
            let timers = lock_timers(&self.timers);
            any_timer_active = timers.has_active();
            let of = |model: &ModuleModel, keys: &Vec<Wanted>| {
                keys.iter()
                    .enumerate()
                    .map(|(slot, w)| {
                        if let Some((label, phase, alerting)) =
                            timers.active_display(model, slot as u8)
                        {
                            Source::TimerFace {
                                label,
                                phase,
                                alerting,
                            }
                        } else {
                            store.source(w, muted, |s| {
                                timers
                                    .badge_for(model, s)
                                    .is_some_and(|(_, alerting)| alerting)
                            })
                        }
                    })
                    .collect()
            };
            SCREENS
                .iter()
                .zip(wanted.iter())
                .map(|(m, keys)| (m.clone(), of(m, keys)))
                .collect()
        };
        // Not while the film is there: the keys would change behind it for nothing.
        let after = (wishes.resting.as_ref()).filter(|_| film.is_none() && !dark);
        let resting = self.wall.rest(now, after.map(|resting| resting.seconds));
        let resting = after.filter(|_| resting);
        for keys in sources.get_mut(&ModuleModel::M4315).into_iter() {
            let faces = resting.map_or(&wishes.key_faces, |resting| &resting.faces);
            for (slot, source) in keys.iter_mut().enumerate() {
                // A running timer is something that somebody waits for.
                if matches!(source, Source::TimerFace { .. }) {
                    continue;
                }
                match faces.iter().find(|one| usize::from(one.slot) == slot) {
                    Some(one) => {
                        let (number, count) = wishes.number;
                        *source = Source::KeyReading(match one.face {
                            DialFace::PageNumber => Reading::Page(number, count),
                            face => self.gauges.read(Shown {
                                face,
                                account: one.account,
                            }),
                        });
                    }
                    None if resting.is_some() => *source = Source::Blank,
                    None => (),
                }
            }
        }
        if show_now_playing {
            if let Some(track) = self.now_playing.current() {
                sources.insert(
                    ModuleModel::M131E,
                    vec![Source::NowPlaying(track, wishes.marquee_speed)],
                );
            }
        } else if let Some(reading) = reading {
            sources.insert(ModuleModel::M131E, vec![Source::Reading(reading)]);
        }
        // An agent that waits for the user calls until that is done.
        let mut calls = false;
        for source in sources.values_mut().flatten() {
            if let Source::Reading(reading) | Source::KeyReading(reading) = source {
                if let Some(calling) = reading.calling() {
                    calls = true;
                    let time = now.saturating_duration_since(*self.called.get_or_insert(now));
                    if (time.as_millis() / CALL.as_millis()).is_multiple_of(2) {
                        *reading = calling;
                    }
                }
            }
        }
        if !calls {
            self.called = None;
        }
        // In a style that moves, the dial shows one of its pictures after the other.
        let mut dial_wait: Option<u64> = None;
        if let Some(motion) = skins.now().and_then(|skin| skin.motion()) {
            let since = |from: Instant| now.saturating_duration_since(from).as_millis() as u64;
            let step = self.step.map(|(way, from)| (way, since(from)));
            let step = step.filter(|(_, ms)| *ms < skins::STEPS * skins::STEP_MS);
            for source in sources.get_mut(&ModuleModel::M131E).into_iter().flatten() {
                let value = matches!(source, Source::Reading(_));
                let picture = matches!(source, Source::File { .. } | Source::BuiltIn { .. });
                if !value && !(picture && step.is_some()) {
                    continue;
                }
                let (time, delay) = (since(self.started_at), u64::from(motion.dial_delay));
                let mut wait = delay - time % delay;
                if let Some((_, ms)) = step {
                    wait = wait.min(skins::STEP_MS - ms % skins::STEP_MS);
                }
                dial_wait = Some(wait);
                *source = Source::Moving {
                    under: source.clone().into(),
                    at: (time / delay % u64::from(motion.dial_frames)) as u32,
                    step: step.map(|(way, ms)| (way, (ms / skins::STEP_MS) as u32)),
                };
            }
        }
        (self.failed).retain(|_, since| now.saturating_duration_since(*since) < FAILED);
        for ((model, slot), since) in &self.failed {
            let time = now.saturating_duration_since(*since).as_millis();
            let red = (time / BLINK.as_millis()).is_multiple_of(2);
            let sources = sources.get_mut(model);
            let source = sources.and_then(|all| all.get_mut(usize::from(*slot)));
            if let (true, Some(source)) = (red, source) {
                *source = Source::Failed(source.clone().into());
            }
        }
        if dark {
            for source in sources.values_mut().flatten() {
                *source = Source::Dark;
            }
        }
        let mut animated_wait: Option<u64> = None;
        let mut artist = Artist {
            skins: Some(skins),
            words: Arc::clone(&self.words),
            ..Artist::default()
        };
        for (id, panel) in &mut self.panels {
            let resets = lock(&self.display).resets(id);
            if resets != panel.resets {
                panel.resets = resets;
                panel.sent.fill(false);
                panel.light = None;
                if let Some((_, tiles)) = &mut panel.film {
                    tiles.fill(None);
                }
                panel.begin_again(now);
            }
            let (model, side) = (panel.model.clone(), screen(&panel.model).1);
            let mut light = self.backlight.wanted(&model, now);
            if light.is_none() {
                if dark && panel.before.is_none() && !panel.waits(now) {
                    panel.before = self.transport.backlight(id);
                }
                light = panel.before;
            }
            if dark {
                light = light.map(|_| 1);
            }
            if let Some(percent) = light.filter(|_| light != panel.light && !panel.waits(now)) {
                let command = DeviceCommand::SetBacklight { percent };
                match self.transport.send_command(id, &command) {
                    Ok(()) => {
                        panel.light = light;
                        panel.worked();
                    }
                    Err(_) => panel.failed(now, (self.official)()),
                }
            }
            for (slot, source) in sources.get(&model).into_iter().flatten().enumerate() {
                if panel.bound[slot].as_ref() == Some(source) {
                    continue;
                }
                // The next picture of the same is no reason to try a panel again that fails.
                let goes_on = match (&panel.bound[slot], source) {
                    (Some(Source::Moving { under: old, .. }), Source::Moving { under, .. }) => {
                        old == under
                    }
                    _ => false,
                };
                if goes_on && (panel.waits(now) || panel.film.is_some()) {
                    continue;
                }
                let Some(icon) = artist.icon(source, &lock(&self.store), side) else {
                    continue;
                };
                let mut display = lock(&self.display);
                // Two different sources can be the same picture.
                if display.bound_icon(id, slot as u8) != Some(&icon)
                    && display.bind_icon(id, &model, slot as u8, icon).is_err()
                {
                    continue;
                }
                panel.bound[slot] = Some(source.clone());
                panel.sent[slot] = false;
                // A film goes on, whatever would be under it.
                if panel.film.is_none() && !goes_on {
                    panel.begin_again(now);
                }
            }
            if model == ModuleModel::M4315 {
                if let Some((film, elapsed)) = &film {
                    let same = |(old, _): &(Arc<Film>, _)| Arc::ptr_eq(old, film);
                    if !panel.film.as_ref().is_some_and(same) {
                        // The pictures are gone from the screens, so all of them are sent afterwards.
                        let mut display = lock(&self.display);
                        display.on_device_disconnected(id);
                        panel.resets = display.resets(id);
                        panel.sent.fill(false);
                        panel.film = Some((Arc::clone(film), vec![None; panel.sent.len()]));
                        panel.begin_again(now);
                    }
                    if !panel.waits(now) {
                        let frame = film.frame_at(*elapsed).0;
                        let busy = || self.wall.is_showing() && !self.stop.load(Ordering::Acquire);
                        match show_frame(&mut self.transport, id, panel, frame, busy) {
                            Ok(()) => panel.worked(),
                            Err(_) => panel.failed(now, (self.official)()),
                        }
                    }
                    continue;
                }
                if panel.film.take().is_some() {
                    panel.begin_again(now);
                }
            }
            if panel.waits(now) {
                continue;
            }
            let elapsed_ms = now.saturating_duration_since(self.started_at).as_millis() as u64;
            for slot in 0..panel.sent.len() {
                let next = (lock(&self.display).bound_icon(id, slot as u8))
                    .and_then(|icon| icon.frame_at(elapsed_ms).next_in_ms);
                let is_animated = next.is_some();
                if let Some(next) = next {
                    animated_wait = Some(animated_wait.map_or(next, |least| least.min(next)));
                }
                if (!is_animated && panel.sent[slot]) || panel.bound[slot].is_none() {
                    continue;
                }
                if self.stop.load(Ordering::Acquire) {
                    return None;
                }
                // Not locked for the whole round, others need it as well.
                let result = lock(&self.display).sync_frame(
                    &mut self.transport,
                    id,
                    &model,
                    slot as u8,
                    elapsed_ms,
                );
                if result.is_ok() {
                    panel.sent[slot] = true;
                    panel.worked();
                    continue;
                }
                panel.failed(now, (self.official)());
                break;
            }
        }
        let sent = |panel: &Panel| panel.sent.iter().all(|sent| *sent);
        self.backlight
            .settle(dark && self.panels.values().all(sent));
        let mut panels: Vec<_> = self.panels.iter().collect();
        panels.sort_by_key(|(id, _)| *id);
        *lock(&self.status) = (panels.iter())
            .map(|(id, panel)| panel.describe(id))
            .collect();
        // Counted from the start of this round, so that sending does not slow the film down.
        let film_wait = film
            .filter(|_| self.panels.values().any(|p| p.film.is_some()))
            .and_then(|(film, elapsed)| film.frame_at(elapsed).1);
        if dark {
            None
        } else if let Some(next) = [animated_wait, dial_wait].into_iter().flatten().min() {
            // As soon as the next picture is due, but never without a moment for everything else.
            let next = Duration::from_millis(next.clamp(20, 250));
            Some(film_wait.map_or(next, |d| d.min(next)))
        } else if any_timer_active || !self.failed.is_empty() {
            let anim_wait = Duration::from_millis(120);
            Some(film_wait.map_or(anim_wait, |d| d.min(anim_wait)))
        } else if calls {
            Some(film_wait.map_or(CALL / 2, |d| d.min(CALL / 2)))
        } else {
            film_wait
        }
    }

    /// Draws everything again, for when nobody knows what the screens show.
    fn forget(&mut self) {
        for id in self.panels.keys() {
            lock(&self.display).on_device_disconnected(id);
        }
        self.lamps.forget(Instant::now());
    }
}

/// Sends the tiles of a frame that are not on the keys yet, as long as `busy` says so.
fn show_frame<T: HidTransport>(
    transport: &mut T,
    id: &str,
    panel: &mut Panel,
    frame: usize,
    busy: impl Fn() -> bool,
) -> Result<(), hub_hal::HalError> {
    let Some((film, shown)) = &mut panel.film else {
        return Ok(());
    };
    for (slot, old) in shown.iter_mut().enumerate() {
        let tile = film.tile(frame, slot);
        if old.is_some_and(|old| film.tile(old, slot) == tile) {
            continue;
        }
        if !busy() {
            break;
        }
        let command = DeviceCommand::ShowImage {
            slot: slot as u8,
            jpeg: tile.to_vec(),
        };
        // Until it is sent completely, nobody knows what the key shows.
        *old = None;
        transport.send_command(id, &command)?;
        *old = Some(frame);
    }
    Ok(())
}

enum Message {
    Look,
    Again,
    Moved(Gesture),
    /// What the latest movement changed, in percent.
    Level(u8),
    /// The action of this control did not work.
    Failed(ModuleModel, u8),
}

/// The thread that keeps the panels up to date. Ends when it is dropped.
pub(crate) struct Pictures {
    messages: Option<mpsc::Sender<Message>>,
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    status: Status,
    /// Changes that were announced, and how many of them the shown status takes into account.
    asked: Arc<AtomicU64>,
    done: Arc<AtomicU64>,
    wall: Arc<Wall>,
    backlight: Arc<Backlight>,
}

/// What the modules show besides the pictures of the keys.
pub(crate) struct Extras {
    pub wall: Arc<Wall>,
    pub gauges: Arc<Gauges>,
    pub backlight: Arc<Backlight>,
    pub alerts: Arc<Alerts>,
    pub timers: SharedTimers,
    pub now_playing: Arc<NowPlayingReader>,
}

impl Pictures {
    pub fn start<B: ActionBackend + Send + 'static>(
        transport: Box<dyn HidTransport>,
        dispatcher: Arc<Mutex<FlowDispatcher<B>>>,
        display: SharedDisplay,
        store: Arc<Mutex<PictureStore>>,
        extras: Extras,
        official: Box<dyn Fn() -> bool + Send>,
    ) -> io::Result<Self> {
        let Extras {
            wall,
            gauges,
            backlight,
            alerts,
            timers,
            now_playing,
        } = extras;
        let stop = Arc::new(AtomicBool::new(false));
        let status = Status::default();
        let (messages, receiver) = mpsc::channel();
        let mut keeper = Keeper {
            transport,
            display,
            store,
            official,
            stop: Arc::clone(&stop),
            status: Arc::clone(&status),
            panels: HashMap::new(),
            lamps: Lamps::default(),
            wall: Arc::clone(&wall),
            gauges,
            backlight: Arc::clone(&backlight),
            alerts,
            timers,
            started_at: now_playing.started(),
            now_playing,
            scan: None,
            seats: Default::default(),
            failed: HashMap::new(),
            called: None,
            version: 0,
            step: None,
            words: Written::default(),
        };
        let ended = Arc::clone(&stop);
        let (asked, done) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let (asked_now, done_now) = (Arc::clone(&asked), Arc::clone(&done));
        let thread = std::thread::Builder::new()
            .name("panel-pictures".into())
            .spawn(move || {
                let mut last = Wishes::default();
                let mut moved: Option<(Instant, Gesture, Option<u8>)> = None;
                while !ended.load(Ordering::Acquire) {
                    let mut seen = asked_now.load(Ordering::Acquire);
                    // While a macro runs, the last known pictures stay.
                    if let Ok(dispatcher) = dispatcher.try_lock() {
                        last = Wishes::of(&dispatcher);
                    } else {
                        seen = done_now.load(Ordering::Acquire);
                    }
                    let now = Instant::now();
                    moved = moved.filter(|(at, ..)| at.elapsed() < MOVED);
                    let mut wait = TICK;
                    if !last.screens.is_empty() {
                        let next =
                            keeper.round(now, &last, moved.map(|(_, way, level)| (way, level)));
                        done_now.store(seen, Ordering::Release);
                        wait = next.map_or(TICK, |next| next.min(TICK));
                    }
                    if keeper.seats.1 {
                        if let Ok(mut dispatcher) = dispatcher.try_lock() {
                            keeper.seats.1 = false;
                            dispatcher.on_board_seen(&keeper.seats.0);
                        }
                    }
                    if let Some((at, ..)) = moved {
                        wait = wait.min(MOVED.saturating_sub(now.duration_since(at)));
                    }
                    let mut message =
                        match receiver.recv_timeout(wait.saturating_sub(now.elapsed())) {
                            Ok(message) => Some(message),
                            Err(mpsc::RecvTimeoutError::Timeout) => None,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        };
                    // A knob is turned faster than its picture is sent; only the last one counts.
                    while let Some(known) = message {
                        match known {
                            Message::Again => keeper.forget(),
                            Message::Moved(gesture) => {
                                // Turning on lets what it has begun come to its end first.
                                let whole = Duration::from_millis(skins::STEPS * skins::STEP_MS);
                                let goes_on = keeper.step.is_some_and(|(way, from)| {
                                    way == gesture && from.elapsed() < whole
                                });
                                if !goes_on {
                                    keeper.step = Some((gesture, Instant::now()));
                                }
                                let level = moved.and_then(|(.., level)| level);
                                moved = Some((Instant::now(), gesture, level));
                            }
                            Message::Level(level) => {
                                moved = moved.map(|(_, way, _)| (Instant::now(), way, Some(level)));
                            }
                            Message::Failed(model, slot) => {
                                keeper.failed.insert((model, slot), Instant::now());
                            }
                            Message::Look => (),
                        }
                        message = receiver.try_recv().ok();
                    }
                }
            })?;
        Ok(Self {
            messages: Some(messages),
            thread: Some(thread),
            stop,
            status,
            asked,
            done,
            wall,
            backlight,
        })
    }

    /// Hears of every movement before anything comes of it. A key press that takes the wall away
    /// does nothing else, because nobody could see what the key does.
    pub fn first(&self) -> First {
        let (messages, wall) = (self.messages.clone(), Arc::clone(&self.wall));
        let backlight = Arc::clone(&self.backlight);
        let tell = move |message| messages.as_ref().map(|m| m.send(message).is_ok());
        Box::new(move |control, gesture| {
            let dark = backlight.is_dark();
            if backlight.touch() {
                tell(Message::Look);
            }
            match (&control.model, gesture) {
                (ModuleModel::M4315, _) => {
                    let showing = wall.touch();
                    if showing {
                        tell(Message::Look);
                    }
                    showing || dark
                }
                (ModuleModel::M131E, Some(gesture)) => {
                    tell(Message::Moved(gesture));
                    false
                }
                _ => false,
            }
        })
    }
    /// For news about whether somebody is there. Coming back, nobody knows what the screens show:
    /// the modules can have lost their power meanwhile.
    pub fn teller(&self) -> impl Fn(bool) + Send + 'static {
        let messages = self.messages.clone();
        move |away| {
            let message = if away { Message::Look } else { Message::Again };
            if let Some(messages) = &messages {
                let _ = messages.send(message);
            }
        }
    }
    pub fn after(&self) -> After {
        let messages = self.messages.clone();
        Box::new(move |control, level, failed| {
            if let (true, true, Some(messages)) =
                (failed, SCREENS.contains(&control.model), &messages)
            {
                let _ = messages.send(Message::Failed(control.model.clone(), control.index));
            }
            if let (ModuleModel::M131E, Some(messages)) = (&control.model, &messages) {
                let _ = messages.send(level.map_or(Message::Look, Message::Level));
            }
        })
    }

    fn tell(&self, message: Message) {
        if let Some(messages) = &self.messages {
            let _ = messages.send(message);
        }
        // Afterwards, so that a round that knows of it has the message as well.
        self.asked.fetch_add(1, Ordering::AcqRel);
    }
    /// Something changed, so there is no need to wait for the next round.
    pub fn look(&self) {
        self.tell(Message::Look);
    }
    pub fn send_again(&self) {
        self.tell(Message::Again);
    }
    pub fn panels(&self) -> Value {
        let mut panels = lock(&self.status).clone();
        if self.done.load(Ordering::Acquire) != self.asked.load(Ordering::Acquire) {
            for panel in &mut panels {
                panel["state"] = json!("sending");
                for key in panel["keys"].as_array_mut().into_iter().flatten() {
                    *key = json!("sending");
                }
            }
        }
        Value::Array(panels)
    }
    /// Set it before the modules are given back: nothing is sent after that.
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stop)
    }
}
impl Drop for Pictures {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.tell(Message::Look);
        self.messages.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Virtual mode: there is always a panel, and what it gets is not kept.
pub(crate) struct Simulated;
impl HidTransport for Simulated {
    fn discover(&self) -> Result<Vec<hub_hal::DeviceDescriptor>, hub_hal::HalError> {
        hub_hal::VirtualHubTransport::full_six_module_kit().discover()
    }
    fn poll_input(&mut self, _: &str) -> Result<Option<Vec<u8>>, hub_hal::HalError> {
        Ok(None)
    }
    fn send_command(
        &mut self,
        id: &str,
        command: &hub_hal::DeviceCommand,
    ) -> Result<(), hub_hal::HalError> {
        hub_hal::VirtualHubTransport::full_six_module_kit().send_command(id, command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{Agent, Doing};
    use crate::weather::WeatherReader;
    use hub_flow::Glow;
    use hub_hal::{DeviceCommand, HalError, ModulePlacement, VirtualHubTransport};
    use std::sync::atomic::AtomicUsize;

    const PANEL: &str = "sim-m4315-0";
    const DIAL: &str = "sim-m131e-0";
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    /// A panel that can be pulled out and can refuse pictures.
    #[derive(Clone, Default)]
    struct Hub {
        sent: Arc<Mutex<Vec<(String, u8)>>>,
        lights: Arc<Mutex<Vec<(String, DeviceCommand)>>>,
        /// How the dial is mounted.
        turned: Arc<Mutex<Option<hub_hal::ModulePlacement>>>,
        tries: Arc<AtomicUsize>,
        gone: Arc<AtomicBool>,
        broken: Arc<AtomicBool>,
    }
    impl Hub {
        /// The slots of this module that got a picture since the last call.
        fn take(&self, module: &str) -> Vec<u8> {
            let mut sent = self.sent.lock().unwrap();
            assert!(sent.iter().all(|(id, _)| id == PANEL || id == DIAL));
            let slots = sent.iter().filter(|(id, _)| id == module);
            let slots = slots.map(|(_, slot)| *slot).collect();
            sent.retain(|(id, _)| id != module);
            slots
        }
    }
    impl HidTransport for Hub {
        fn backlight(&mut self, _: &str) -> Option<u8> {
            Some(77)
        }
        fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
            let all = VirtualHubTransport::full_six_module_kit().discover()?;
            let gone = self.gone.load(Ordering::SeqCst);
            Ok(all
                .into_iter()
                .filter(|d| !gone || d.logical_id != PANEL)
                .map(|mut d| {
                    if d.logical_id == DIAL {
                        d.placement = *self.turned.lock().unwrap();
                    }
                    d
                })
                .collect())
        }
        fn poll_input(&mut self, _: &str) -> Result<Option<Vec<u8>>, HalError> {
            Ok(None)
        }
        fn send_command(&mut self, id: &str, command: &DeviceCommand) -> Result<(), HalError> {
            if id == PANEL {
                self.tries.fetch_add(1, Ordering::SeqCst);
            }
            if self.broken.load(Ordering::SeqCst) {
                return Err(HalError::DeviceNotFound("broken".into()));
            }
            let DeviceCommand::ShowImage { slot, .. } = command else {
                self.lights
                    .lock()
                    .unwrap()
                    .push((id.into(), command.clone()));
                return Ok(());
            };
            let mut sent = self.sent.lock().unwrap();
            sent.push((id.into(), *slot));
            Ok(())
        }
    }

    struct Bench {
        keeper: Keeper<Hub>,
        hub: Hub,
        official: Arc<AtomicBool>,
        now: Instant,
        config: AppConfig,
        folder: PathBuf,
        /// The latest movement of the dial.
        moved: Option<Gesture>,
        level: Option<u8>,
    }
    impl Bench {
        fn new() -> Self {
            let number = NEXT.fetch_add(1, Ordering::SeqCst);
            let name = format!("masterhub-pictures-{}-{number}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let config = AppConfig::default_starter();
            let mut bench = Self::open(folder, config);
            bench.now += Duration::from_secs(1);
            bench
        }
        fn open(folder: PathBuf, config: AppConfig) -> Self {
            let (hub, official) = (Hub::default(), Arc::new(AtomicBool::new(false)));
            let running = Arc::clone(&official);
            let store = PictureStore::open(&folder.join("profiles.json"), &config);
            let keeper = Keeper {
                transport: hub.clone(),
                display: SharedDisplay::default(),
                store: Arc::new(Mutex::new(store)),
                official: Box::new(move || running.load(Ordering::SeqCst)),
                stop: Arc::default(),
                status: Status::default(),
                panels: HashMap::new(),
                lamps: Lamps::default(),
                wall: Arc::new(Wall::open(&folder.join("profiles.json"))),
                gauges: Arc::new(
                    Gauges::new(
                        false,
                        false,
                        Arc::new(Box::new(|| Some((35, false)))),
                        Arc::new(WeatherReader::open(
                            &folder.join("profiles.json"),
                            false,
                            false,
                        )),
                        Arc::new(crate::accounts::Accounts::open(
                            &folder.join("profiles.json"),
                            false,
                            false,
                        )),
                    )
                    .with_skins(Arc::new(Skins::open(&folder.join("profiles.json")))),
                ),
                backlight: Arc::new(Backlight::open(&folder.join("profiles.json"))),
                alerts: Arc::new(Alerts::open(&folder.join("profiles.json"))),
                timers: SharedTimers::default(),
                now_playing: Arc::new(NowPlayingReader::new(true)),
                started_at: Instant::now(),
                scan: None,
                seats: Default::default(),
                failed: HashMap::new(),
                called: None,
                version: 0,
                step: None,
                words: Written::default(),
            };
            Self {
                keeper,
                hub,
                official,
                now: Instant::now(),
                config,
                folder,
                moved: None,
                level: None,
            }
        }
        fn bind(&mut self, index: u8, label: &str, action: ActionKind) -> &mut Binding {
            let bindings = &mut self.config.profiles[0].bindings;
            bindings.retain(|b| b.model != ModuleModel::M4315 || b.control_index != index);
            bindings.push(Binding {
                model: ModuleModel::M4315,
                control_index: index,
                label: label.into(),
                action: action.into(),
                awaiting_import_consent: false,
                picture: None,
                hide_name: false,
                style: None,
                gesture: None,
                moved_picture: None,
                active_picture: None,
                mode: 0,
            });
            bindings.last_mut().unwrap()
        }
        /// Lets some time pass and returns which keys were drawn.
        fn after(&mut self, seconds: u64) -> Vec<u8> {
            self.now += Duration::from_secs(seconds);
            let backend = hub_actions::RecordingBackend::default();
            let dispatcher = FlowDispatcher::new(self.config.clone(), backend);
            let wishes = Wishes::of(&dispatcher);
            let moved = self.moved.map(|way| (way, self.level));
            self.keeper.round(self.now, &wishes, moved);
            self.hub.take(PANEL)
        }
        fn bind_dial(&mut self, label: &str, action: ActionKind) -> &mut Binding {
            let bindings = &mut self.config.profiles[0].bindings;
            bindings.retain(|b| b.model != ModuleModel::M131E);
            self.bind(200, label, action);
            let binding = self.config.profiles[0].bindings.last_mut().unwrap();
            (binding.model, binding.control_index) = (ModuleModel::M131E, 0);
            binding
        }
        fn put(&self, body: &Value) -> ApiResult {
            let mut store = self.keeper.store.lock().unwrap();
            store.put(body.to_string().as_bytes(), &self.config)
        }
        fn state(&self) -> Value {
            let status = self.keeper.status.lock().unwrap();
            let panel = status.iter().find(|p| p["logical_id"] == PANEL);
            panel.unwrap().clone()
        }
    }
    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn play() -> ActionKind {
        ActionKind::Media {
            command: MediaCommand::PlayPause,
        }
    }
    fn png(side: u32, rgb: [u8; 3]) -> String {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, side, side);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&rgb.repeat((side * side) as usize))
            .unwrap();
        writer.finish().unwrap();
        encode_base64(&file)
    }
    const ALL: [u8; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];

    #[test]
    fn usual_pictures_appear_without_a_page_and_only_changes_are_sent() {
        let mut bench = Bench::new();
        bench.bind(3, "播放", play());
        assert_eq!(bench.after(0), ALL);
        assert_eq!(bench.state()["state"], "sent");
        assert!(bench.after(5).is_empty());

        // Another name, another action, a key that is cleared, and an identical picture elsewhere.
        bench.bind(3, "我的歌", play());
        assert_eq!(bench.after(0), [3]);
        bench.bind(4, "播放", play());
        bench.bind(3, "播放", play());
        assert_eq!(bench.after(0), [3, 4]);
        bench.config.profiles[0].bindings.clear();
        assert_eq!(bench.after(0), [3, 4]);
        assert!(bench.after(0).is_empty());
        assert!(!bench.folder.exists(), "nothing is written without need");

        // Changing to another page of keys draws only what differs.
        let mut other = bench.config.profiles[0].clone();
        other.id = "other".into();
        bench.config.profiles.push(other);
        bench.config.active_profile_id = "other".into();
        assert!(bench.after(0).is_empty());
        bench.config.profiles[1].bindings.push(Binding {
            model: ModuleModel::M4315,
            control_index: 9,
            label: String::new(),
            action: play().into(),
            awaiting_import_consent: false,
            picture: None,
            active_picture: None,
            mode: 0,
            hide_name: false,
            style: None,
            gesture: None,
            moved_picture: None,
        });
        assert_eq!(bench.after(0), [9]);
    }

    #[test]
    fn everything_is_drawn_again_after_a_reconnect_a_reset_and_a_restart() {
        let mut bench = Bench::new();
        let look = look_of(bench.bind(0, "播放", play()), "");
        let own = bench.put(&json!({"images": [png(72, [200, 0, 0])], "faces": [{"look": look, "png": png(72, [0, 200, 0])}]}));
        let own = own.unwrap()["images"][0].as_str().unwrap().to_owned();
        bench.bind(1, "歌", play()).picture = Some(own.clone());
        assert_eq!(bench.after(0), ALL);

        bench.hub.gone.store(true, Ordering::SeqCst);
        assert!(bench.after(3).is_empty());
        assert_eq!(bench.keeper.status.lock().unwrap().len(), 1);
        bench.hub.gone.store(false, Ordering::SeqCst);
        assert_eq!(bench.after(3), ALL);

        // Out and in again between two looks: only the polling thread noticed.
        lock(&bench.keeper.display).on_device_disconnected(PANEL);
        assert_eq!(bench.after(0), ALL);
        bench.keeper.forget();
        assert_eq!(bench.after(0), ALL);
        lock(&bench.keeper.display).on_device_disconnected(PANEL);
        bench.now += Duration::from_secs(1);
        bench.after(0);

        let before = lock(&bench.keeper.display).bound_icon(PANEL, 1).cloned();
        let mut again = Bench::open(bench.folder.clone(), bench.config.clone());
        assert_eq!(again.after(0), ALL);
        let display = again.keeper.display.lock().unwrap();
        assert_eq!(display.bound_icon(PANEL, 1).cloned(), before);
        let pixel = |slot| {
            let icon = display.bound_icon(PANEL, slot).unwrap();
            icon.frames()[0].frame.bytes()[..3].to_vec()
        };
        assert_eq!(pixel(0), [0, 200, 0]);
        assert_eq!(pixel(1), [200, 0, 0]);
        assert_eq!(pixel(2), BLANK);
    }

    #[test]
    fn the_name_on_a_picture_can_be_left_out() {
        let mut bench = Bench::new();
        let answer = bench.put(&json!({"images": [png(72, [200, 0, 0])]}));
        let own = answer.unwrap()["images"][0].as_str().unwrap().to_owned();
        bench.bind(1, "歌", play()).picture = Some(own.clone());
        let pixel = |bench: &Bench, slot| {
            let display = bench.keeper.display.lock().unwrap();
            let icon = display.bound_icon(PANEL, slot).unwrap();
            icon.frames()[0].frame.bytes()[..3].to_vec()
        };
        // Until the page has written the name on it, the picture alone.
        assert_eq!(bench.after(0), ALL);
        assert_eq!(pixel(&bench, 1), [200, 0, 0]);
        let look = format!("2-twokey|{own}|歌");
        let named = json!({"faces": [{"look": look, "png": png(72, [0, 200, 0])}]});
        bench.put(&named).unwrap();
        assert_eq!(bench.after(0), [1]);
        assert_eq!(pixel(&bench, 1), [0, 200, 0]);
        // Another name does not show the old one.
        bench.bind(1, "曲", play()).picture = Some(own.clone());
        assert_eq!(bench.after(0), [1]);
        assert_eq!(pixel(&bench, 1), [200, 0, 0]);

        let key = bench.bind(1, "歌", play());
        key.picture = Some(own.clone());
        assert_eq!(bench.after(0), [1]);
        bench.config.profiles[0].bindings[0].hide_name = true;
        assert_eq!(bench.after(0), [1]);
        assert_eq!(pixel(&bench, 1), [200, 0, 0]);

        // The usual picture has a version without the name too.
        bench.bind(2, "播放", play());
        assert_eq!(bench.after(0), [2]);
        bench.bind(2, "播放", play()).hide_name = true;
        assert_eq!(bench.after(0), [2]);
        bench.bind(2, "", play());
        assert!(bench.after(0).is_empty());
    }

    #[test]
    fn the_dial_shows_its_own_picture_and_it_is_upright_however_it_is_mounted() {
        let mut bench = Bench::new();
        let dial = |bench: &mut Bench, seconds| {
            bench.after(seconds);
            bench.hub.take(DIAL)
        };
        bench.bind_dial("播放", play());
        assert_eq!(dial(&mut bench, 0), [0]);
        assert!(dial(&mut bench, 5).is_empty());
        let shown = |bench: &Bench| {
            let display = bench.keeper.display.lock().unwrap();
            let frame = &display.bound_icon(DIAL, 0).unwrap().frames()[0].frame;
            assert_eq!(
                (frame.target().width(), frame.target().height()),
                (240, 240)
            );
            frame.bytes()[..3].to_vec()
        };
        assert_ne!(shown(&bench), BLANK);

        // A face of a key is not used on the dial, and the other way round.
        let square = json!({"faces": [{"look": "2-twokey|play|播放", "png": png(72, [9, 9, 9])}]});
        bench.put(&square).unwrap();
        assert!(dial(&mut bench, 0).is_empty());
        let look = look_of(bench.bind_dial("播放", play()), "");
        assert_eq!(look, "r2-twokey|play|播放");
        bench
            .put(&json!({"faces": [{"look": look, "png": png(240, [0, 200, 0])}]}))
            .unwrap();
        assert_eq!(dial(&mut bench, 0), [0]);
        assert_eq!(shown(&bench), [0, 200, 0]);

        // Mounted a quarter turn clockwise, it needs another picture once, and no key does.
        bench.bind_dial("歌", play());
        assert_eq!(dial(&mut bench, 0), [0]);
        let mut place = hub_hal::ModulePlacement {
            column: 5,
            row: 1,
            columns: 2,
            rows: 2,
            rotation_degrees: 90,
            standing: None,
        };
        *bench.hub.turned.lock().unwrap() = Some(place);
        assert!(bench.after(3).is_empty());
        assert_eq!(bench.hub.take(DIAL), [0]);
        assert_eq!(bench.keeper.panels[DIAL].turns, 3);
        // Not knowing it for a moment changes nothing. Standing the base up does.
        *bench.hub.turned.lock().unwrap() = None;
        assert!(dial(&mut bench, 3).is_empty());
        place.standing = Some(true);
        *bench.hub.turned.lock().unwrap() = Some(place);
        assert_eq!(dial(&mut bench, 3), [0]);
        assert_eq!(bench.keeper.panels[DIAL].turns, 0);
        bench.config.profiles[0].bindings.clear();
        assert_eq!(dial(&mut bench, 0), [0]);
        assert_eq!(shown(&bench), BLANK);
    }

    #[test]
    fn the_dial_shows_for_a_moment_what_a_movement_did() {
        let step = |step| ActionKind::Audio {
            target: AudioTarget::DefaultOutput,
            op: AudioOp::StepPercent(step),
        };
        let mut bench = Bench::new();
        bench.bind_dial("音量", step(5));
        let face = |bench: &Bench, gesture| {
            moved_face(&bench.config.profiles[0], gesture).map(|face| look_of(&face, "plain"))
        };
        // One action for every movement: only the direction can say something new.
        assert_eq!(face(&bench, Gesture::Increase), None);
        let quieter = Some("r2|quieter|小聲".to_owned());
        assert_eq!(face(&bench, Gesture::Decrease), quieter);

        let all = bench.config.profiles[0].bindings[0].clone();
        let mut left = Binding {
            gesture: Some(Gesture::Decrease),
            label: "小聲點".into(),
            ..all.clone()
        };
        left.action = step(-5).into();
        let bindings = &mut bench.config.profiles[0].bindings;
        bindings[0].gesture = Some(Gesture::Increase);
        bindings.push(left);
        let of = |gesture| face(&bench, gesture);
        assert_eq!(of(Gesture::Increase), Some("r2|louder|大聲".into()));
        assert_eq!(of(Gesture::Decrease), Some("r2|quieter|小聲點".into()));
        assert_eq!(of(Gesture::Press), None);

        let dial = |bench: &mut Bench, moved: Option<Gesture>| {
            (bench.moved, bench.level) = (moved, moved.map(|_| 40));
            bench.after(0);
            bench.hub.take(DIAL)
        };
        assert_eq!(dial(&mut bench, None), [0]);
        assert_eq!(dial(&mut bench, Some(Gesture::Decrease)), [0]);
        assert!(dial(&mut bench, Some(Gesture::Decrease)).is_empty());
        assert_eq!(dial(&mut bench, None), [0]);
        assert!(dial(&mut bench, Some(Gesture::Press)).is_empty());

        // A picture of the user's for this movement, which is kept as long as it is used.
        let answer = bench.put(&json!({"images": [png(240, [200, 0, 0])]}));
        let own = answer.unwrap()["images"][0].as_str().unwrap().to_owned();
        bench.config.profiles[0].bindings[1].moved_picture = Some(own.clone());
        assert_eq!(dial(&mut bench, None), [] as [u8; 0]);
        assert_eq!(dial(&mut bench, Some(Gesture::Decrease)), [0]);
        let pixel = {
            let display = bench.keeper.display.lock().unwrap();
            let icon = display.bound_icon(DIAL, 0).unwrap();
            icon.frames()[0].frame.bytes()[..3].to_vec()
        };
        assert_eq!(pixel, [200, 0, 0]);
        let look = format!("r2|{own}|小聲點");
        assert_eq!(face(&bench, Gesture::Decrease), Some(look));
        let store = PictureStore::open(&bench.folder.join("profiles.json"), &bench.config);
        assert!(store.read(&own).is_some());
    }

    #[test]
    fn the_dial_shows_a_reading_and_the_level_while_it_changes() {
        let mut bench = Bench::new();
        let step = |step| ActionKind::Audio {
            target: AudioTarget::DefaultOutput,
            op: AudioOp::StepPercent(step),
        };
        let shown = |bench: &mut Bench, moved, level| {
            (bench.moved, bench.level) = (moved, level);
            bench.after(0);
            let sent = bench.hub.take(DIAL).len();
            (bench.keeper.panels[DIAL].bound[0].clone().unwrap(), sent)
        };
        let percent = |level| Source::Reading(Reading::Percent(Word::Volume, Some(level)));
        // Without any binding too.
        bench.config.profiles[0].dial = Some(DialFace::Volume);
        assert_eq!(shown(&mut bench, None, None), (percent(35), 1));
        assert_eq!(shown(&mut bench, None, None).1, 0);

        bench.bind_dial("音量", step(5));
        bench.config.profiles[0].dial = None;
        let (icon, _) = shown(&mut bench, None, None);
        assert!(matches!(icon, Source::BuiltIn { .. }));
        let left = Some(Gesture::Decrease);
        // Until the level is known, nothing is sent.
        assert_eq!(shown(&mut bench, left, None), (icon.clone(), 0));
        assert_eq!(shown(&mut bench, left, Some(45)), (percent(45), 1));
        assert_eq!(shown(&mut bench, left, Some(40)), (percent(40), 1));
        assert_eq!(shown(&mut bench, None, None), (icon, 1));

        // The user's own picture for this movement is shown instead of the number.
        let own = Some("0".repeat(32));
        let bindings = &mut bench.config.profiles[0].bindings;
        bindings[0].gesture = left;
        bindings[0].moved_picture = own;
        let (picture, _) = shown(&mut bench, left, Some(40));
        assert!(!matches!(picture, Source::Reading(_)));
        // Something else than a level keeps its icon.
        bench.config.profiles[0].dial = Some(DialFace::CpuLoad);
        bench.bind_dial("播放", play()).gesture = Some(Gesture::Press);
        bench.config.profiles[0].bindings[0].label = "按".into();
        let unknown = Source::Reading(Reading::Percent(Word::CpuLoad, None));
        assert_eq!(shown(&mut bench, None, None).0, unknown);
        let (icon, _) = shown(&mut bench, Some(Gesture::Press), None);
        assert!(matches!(icon, Source::BuiltIn { .. }));
    }

    /// Hands over a style that moves, as the page does.
    fn dress(bench: &Bench, art: &str) {
        use crate::skins::tests::{look, sheet};
        let skins = bench.keeper.gauges.skins();
        let put = |name: &str, body: Vec<u8>| skins.put(&format!("{art}/{name}"), &body).unwrap();
        put("back-volume", sheet(24, |at| [at as u8 * 8, 0, 0, 255]));
        put("level-volume", sheet(21, |at| [0, at as u8 * 9, 0, 90]));
        put("move-right", sheet(8, |at| [0, 0, at as u8 * 30, 60]));
        put("look", look(true));
    }

    #[test]
    fn the_dial_moves_in_a_style_that_moves_until_the_user_stops_it() {
        let mut bench = Bench::new();
        bench.config.profiles[0].dial = Some(DialFace::Volume);
        bench.config.key_art = "tide".into();
        let pass = |bench: &mut Bench, ms| {
            bench.now += Duration::from_millis(ms);
            bench.after(0);
            bench.hub.take(DIAL).len()
        };
        // Before the page has drawn the style there is a picture as well.
        assert_eq!(pass(&mut bench, 0), 1);
        assert_eq!(pass(&mut bench, 100), 0);
        dress(&bench, "tide");
        assert_eq!(pass(&mut bench, 100), 1);
        let picture = |bench: &Bench| {
            let display = lock(&bench.keeper.display);
            let icon = display.bound_icon(DIAL, 0).unwrap();
            icon.frames()[0].frame.bytes()[..3].to_vec()
        };
        let first = picture(&bench);
        for _ in 0..5 {
            assert_eq!(pass(&mut bench, 100), 1, "the next one of the background");
        }
        assert!(picture(&bench)[0] > first[0], "the background goes on");
        assert_eq!(picture(&bench)[1], first[1], "the level stays");

        // A movement lies over it for half a second.
        bench.keeper.step = Some((Gesture::Increase, bench.now));
        pass(&mut bench, 200);
        assert!(picture(&bench)[2] > first[2]);
        let step = |bench: &Bench| match &bench.keeper.panels[DIAL].bound[0] {
            Some(Source::Moving { step, .. }) => *step,
            other => panic!("{other:?}"),
        };
        assert_eq!(step(&bench), Some((Gesture::Increase, 3)));
        pass(&mut bench, 400);
        assert_eq!(step(&bench), None);

        bench.config.key_art_still = true;
        assert_eq!(pass(&mut bench, 100), 1);
        for _ in 0..5 {
            assert_eq!(pass(&mut bench, 100), 0);
        }
        assert_eq!(picture(&bench)[0], 0, "the first one of the background");
    }

    #[test]
    fn a_dial_that_moves_does_not_try_a_broken_screen_again_and_again() {
        let mut bench = Bench::new();
        bench.config.profiles[0].dial = Some(DialFace::Volume);
        bench.config.key_art = "tide".into();
        dress(&bench, "tide");
        bench.after(0);
        assert_eq!(bench.hub.take(DIAL).len(), 1);
        bench.hub.broken.store(true, Ordering::SeqCst);
        for _ in 0..600 {
            bench.now += Duration::from_millis(100);
            bench.after(0);
        }
        assert_eq!(bench.keeper.panels[DIAL].failures, 1 + WAITS.len());
    }

    #[test]
    fn a_key_moves_and_stands_still_when_the_user_wants_it() {
        let mut bench = Bench::new();
        bench.config.key_art = "tide".into();
        bench.bind(3, "播放", play());
        dress(&bench, "tide");
        let look = look_of(bench.config.profiles[0].bindings.last().unwrap(), "tide");
        let wide = KEY_SIDE * FRAMES;
        let pixels: Vec<u8> = (0..wide * KEY_SIDE)
            .flat_map(|i| [(i % wide / KEY_SIDE * 20) as u8, 0, 0, 255])
            .collect();
        let strip = crate::now_playing::png(wide, KEY_SIDE, &pixels).unwrap();
        bench
            .put(&json!({"faces": [{"look": look, "png": encode_base64(&strip)}]}))
            .unwrap();
        assert_eq!(bench.after(0), ALL);
        for _ in 0..4 {
            bench.now += Duration::from_millis(200);
            assert_eq!(bench.after(0), [3], "only the one that moves");
        }
        bench.config.key_art_still = true;
        bench.after(0);
        bench.now += Duration::from_millis(200);
        assert_eq!(bench.after(0), [] as [u8; 0]);
    }

    #[test]
    fn a_key_whose_action_failed_is_red_for_two_seconds() {
        let mut bench = Bench::new();
        bench.bind(3, "播放", play());
        assert_eq!(bench.after(0), ALL);
        let key = (ModuleModel::M4315, 3);
        bench.keeper.failed.insert(key, bench.now);
        let is_red = |bench: &Bench| {
            let bound = bench.keeper.panels[PANEL].bound[3].clone();
            matches!(bound, Some(Source::Failed(_)))
        };
        assert_eq!(bench.after(0), [3]);
        assert!(is_red(&bench));
        bench.now += BLINK;
        assert_eq!(bench.after(0), [3]);
        assert!(!is_red(&bench));
        bench.now += BLINK;
        bench.after(0);
        assert!(is_red(&bench));
        assert_eq!(bench.after(2), [3]);
        assert!(!is_red(&bench) && bench.keeper.failed.is_empty());
    }

    #[test]
    fn a_key_calls_while_an_agent_waits_for_the_user() {
        let mut bench = Bench::new();
        let slot = |slot| KeyFace {
            slot,
            face: DialFace::Claude,
            account: None,
        };
        bench.config.profiles[0].key_faces = vec![slot(3)];
        let agent = |doing| Agent { doing, count: 1 };
        bench.keeper.gauges.pretend(agent(Doing::Busy));
        assert_eq!(bench.after(0), ALL);
        assert!(bench.after(1).is_empty());
        let calls = |bench: &Bench| {
            let source = bench.keeper.panels[PANEL].bound[3].clone();
            matches!(source, Some(Source::KeyReading(Reading::Calling(..))))
        };
        bench.keeper.gauges.pretend(agent(Doing::Waiting));
        assert_eq!(bench.after(0), [3]);
        assert!(calls(&bench));
        for lit in [false, true, false] {
            bench.now += CALL;
            assert_eq!(bench.after(0), [3]);
            assert_eq!(calls(&bench), lit);
        }
        // Answered: it is quiet at once.
        bench.keeper.gauges.pretend(agent(Doing::Busy));
        assert_eq!(bench.after(0), [3]);
        assert!(!calls(&bench) && bench.keeper.called.is_none());
        assert!(bench.after(1).is_empty());
    }

    #[test]
    fn keys_show_values_always_or_while_nobody_uses_them() {
        let mut bench = Bench::new();
        let face = |slot, face| KeyFace {
            slot,
            face,
            account: None,
        };
        bench.bind(3, "播放", play());
        bench.config.profiles[0].key_faces = vec![face(3, DialFace::Volume)];
        assert_eq!(bench.after(0), ALL);
        let source = |bench: &Bench, slot: usize| bench.keeper.panels[PANEL].bound[slot].clone();
        let volume = Source::KeyReading(Reading::Percent(Word::Volume, Some(35)));
        assert_eq!(source(&bench, 3), Some(volume.clone()));
        assert!(
            bench.after(1).is_empty(),
            "the same number is not sent again"
        );

        // The usual picture is back as soon as the key shows no value.
        bench.config.profiles[0].key_faces.clear();
        assert_eq!(bench.after(0), [3]);

        bench.config.profiles[0].resting = Some(Resting {
            seconds: 30,
            faces: vec![face(0, DialFace::Volume)],
        });
        bench.keeper.wall.touch();
        bench.now = Instant::now();
        assert!(bench.after(10).is_empty());
        assert_eq!(bench.after(25), [0, 3]);
        assert_eq!(source(&bench, 0), Some(volume));
        assert_eq!(source(&bench, 3), Some(Source::Blank));
        // The first press only brings the pictures back, the next one is for the key.
        assert!(bench.keeper.wall.touch() && !bench.keeper.wall.touch());
        bench.now = Instant::now();
        assert_eq!(bench.after(0), [0, 3]);
        // Without it, a press is never kept from the key.
        bench.config.profiles[0].resting = None;
        bench.after(100);
        assert!(!bench.keeper.wall.touch());
    }

    #[test]
    fn the_brightness_is_sent_once_and_again_after_a_reconnect() {
        let mut bench = Bench::new();
        bench.now = Instant::now();
        let sent = |bench: &mut Bench, seconds| {
            bench.after(seconds);
            let sent = std::mem::take(&mut *bench.hub.lights.lock().unwrap());
            let mut sent: Vec<_> = (sent.into_iter())
                .map(|(id, command)| match command {
                    DeviceCommand::SetBacklight { percent } => (id == DIAL, percent),
                    other => panic!("{other:?}"),
                })
                .collect();
            sent.sort_unstable();
            sent
        };
        assert_eq!(sent(&mut bench, 0), []);
        let body = json!({"keys": 80, "dial": 60, "dim_after_seconds": 100, "dim_to": 10});
        let light = Arc::clone(&bench.keeper.backlight);
        light.put(body.to_string().as_bytes()).unwrap();
        assert_eq!(sent(&mut bench, 0), [(false, 80), (true, 60)]);
        assert_eq!(sent(&mut bench, 5), []);
        assert_eq!(sent(&mut bench, 100), [(false, 10), (true, 10)]);
        bench.now = Instant::now();
        light.touch();
        assert_eq!(sent(&mut bench, 0), [(false, 80), (true, 60)]);
        lock(&bench.keeper.display).on_device_disconnected(PANEL);
        assert_eq!(sent(&mut bench, 0), [(false, 80)]);
    }

    #[test]
    fn the_user_can_turn_the_pictures_of_a_module() {
        let mut bench = Bench::new();
        bench.bind_dial("播放", play());
        assert_eq!(bench.after(0).len(), 15);
        assert_eq!(bench.hub.take(DIAL).len(), 1);
        let turn = |turns| PictureTurn {
            model: ModuleModel::M131E,
            turns,
        };
        bench.config.picture_turns = vec![turn(1)];
        assert_eq!(bench.after(0).len(), 0, "only the dial");
        assert_eq!(bench.hub.take(DIAL).len(), 1);
        assert_eq!(bench.keeper.panels[DIAL].turns, 1);
        assert_eq!(bench.after(0).len() + bench.hub.take(DIAL).len(), 0);
        bench.config.picture_turns.clear();
        bench.after(0);
        assert_eq!(bench.hub.take(DIAL).len(), 1);
        assert_eq!(bench.keeper.panels[DIAL].turns, 0, "as it is mounted");
    }

    /// Only Windows draws text.
    #[cfg(windows)]
    #[test]
    fn a_title_moves_as_fast_whatever_its_length() {
        let song = |title: String| NowPlaying {
            title,
            artist: String::new(),
            playing: true,
            thumbnail: None,
        };
        let step = |letters: usize| {
            let title = "字".repeat(letters);
            let icon = song_face(&song(title.clone()), MarqueeSpeed::Normal, 240, None).unwrap();
            let frames = icon.frames().len() as i32;
            assert!(frames <= MOST_FRAMES + 2, "{frames}");
            let width = hub_win32::text::measure_text_width(&title, 22, true) + 48;
            (frames, f64::from(width) / f64::from(frames))
        };
        let (few, short) = step(10);
        let (more, long) = step(30);
        assert!(few < more && (short - long).abs() < 0.8, "{short} {long}");
        assert!(step(400).0 > 100);
    }

    #[test]
    fn everything_goes_off_and_comes_back() {
        let mut bench = Bench::new();
        let light = Arc::clone(&bench.keeper.backlight);
        let color = Light {
            model: ModuleModel::M003K,
            zone: 0,
            color: [255, 0, 0],
            effect: Glow::Steady,
        };
        bench.config.profiles[0].lights = vec![color];
        let screens = |bench: &mut Bench| (bench.after(0).len(), bench.hub.take(DIAL).len());
        assert_eq!(screens(&mut bench), (15, 1));
        bench.hub.lights.lock().unwrap().clear();
        light.set_away(true);
        assert_eq!(screens(&mut bench), (15, 1));
        assert!(light.has_settled());
        assert!(bench.keeper.panels[PANEL]
            .bound
            .iter()
            .all(|source| *source == Some(Source::Dark)));
        let off = DeviceCommand::SetLightEffect {
            zone: 0,
            effect: hub_hal::LightEffect::Off,
        };
        let sent = std::mem::take(&mut *bench.hub.lights.lock().unwrap());
        assert!(sent.iter().any(|(_, command)| *command == off));
        let dim =
            |(_, c): &&(String, DeviceCommand)| *c == DeviceCommand::SetBacklight { percent: 1 };
        assert_eq!(sent.iter().filter(dim).count(), 2);
        assert_eq!(screens(&mut bench), (0, 0), "nothing more to do");
        light.set_away(false);
        assert_eq!(screens(&mut bench), (15, 1));
        let sent = std::mem::take(&mut *bench.hub.lights.lock().unwrap());
        let back =
            |(_, c): &&(String, DeviceCommand)| *c == DeviceCommand::SetBacklight { percent: 77 };
        assert_eq!(sent.iter().filter(back).count(), 2, "as bright as before");
        assert!(!light.has_settled());
    }

    #[test]
    fn a_light_gets_its_colour_once_and_again_after_a_reconnect() {
        const KNOBS: &str = "sim-m003k-0";
        let mut bench = Bench::new();
        let lights = |bench: &mut Bench, seconds| {
            bench.after(seconds);
            let sent: Vec<_> = std::mem::take(&mut *bench.hub.lights.lock().unwrap());
            assert!(sent.iter().all(|(id, _)| id == KNOBS));
            let sent = sent.into_iter().map(|(_, command)| command);
            sent.collect::<Vec<DeviceCommand>>()
        };
        let none: Vec<DeviceCommand> = Vec::new();
        assert_eq!(lights(&mut bench, 0), none, "nobody asked for a colour");
        let light = |zone, color| Light {
            model: ModuleModel::M003K,
            zone,
            color,
            effect: Glow::Steady,
        };
        let effect = |zone, effect| DeviceCommand::SetLightEffect { zone, effect };
        let red = DeviceCommand::SetLightColor {
            zone: 1,
            r: 255,
            g: 0,
            b: 0,
        };
        let wanted = [red, effect(1, hub_hal::LightEffect::Static)];
        bench.config.profiles[0].lights = vec![light(1, [255, 0, 0])];
        assert_eq!(lights(&mut bench, 0), wanted);
        assert_eq!(lights(&mut bench, 5), none);
        lock(&bench.keeper.display).on_device_disconnected(KNOBS);
        assert_eq!(lights(&mut bench, 0), wanted);
        bench.keeper.forget();
        bench.now = Instant::now() + Duration::from_secs(20);
        assert_eq!(lights(&mut bench, 0), wanted);

        // Off, and back to what the module does by itself.
        bench.config.profiles[0].lights = vec![light(1, [0; 3])];
        assert_eq!(
            lights(&mut bench, 0),
            [effect(1, hub_hal::LightEffect::Off)]
        );
        bench.config.profiles[0].lights.clear();
        let usual = [effect(1, hub_hal::LightEffect::Rainbow)];
        assert_eq!(lights(&mut bench, 0), usual);

        // Its own colours, or one that comes and goes.
        let kinds = [
            (Glow::Rainbow, hub_hal::LightEffect::Rainbow),
            (Glow::Cycling, hub_hal::LightEffect::Cycling),
        ];
        for (glow, wanted) in kinds {
            bench.config.profiles[0].lights = vec![Light {
                effect: glow,
                ..light(1, [255, 255, 255])
            }];
            assert_eq!(lights(&mut bench, 0), [effect(1, wanted)]);
        }
        bench.config.profiles[0].lights = vec![Light {
            effect: Glow::Breathing,
            ..light(1, [255, 0, 0])
        }];
        let sent = lights(&mut bench, 0);
        assert_eq!(sent[0], wanted[0]);
        assert_eq!(sent[1], effect(1, hub_hal::LightEffect::Breathing));

        bench.hub.broken.store(true, Ordering::SeqCst);
        bench.config.profiles[0].lights = vec![light(1, [255, 0, 0])];
        assert_eq!(lights(&mut bench, 0), none);
        bench.hub.broken.store(false, Ordering::SeqCst);
        assert_eq!(lights(&mut bench, 0), none, "waits before it tries again");
        assert_eq!(lights(&mut bench, 2), wanted);
    }

    #[test]
    fn a_film_covers_the_keys_until_one_is_pressed() {
        let mut bench = Bench::new();
        bench.now = Instant::now();
        bench.bind(3, "播放", play());
        assert_eq!(bench.after(0), ALL);
        let wall = Arc::clone(&bench.keeper.wall);
        crate::wall::tests::put(&wall, &[1, 2, 2]);
        let start = Instant::now();
        let at = |bench: &mut Bench, ms| {
            bench.now = start + Duration::from_millis(ms);
            bench.after(0)
        };
        assert_eq!(at(&mut bench, 10), ALL);
        assert_eq!(bench.state()["state"], "wall");
        assert!(at(&mut bench, 50).is_empty());
        assert_eq!(at(&mut bench, 150), ALL);
        assert!(
            at(&mut bench, 250).is_empty(),
            "the same tiles are not sent"
        );
        assert_eq!(at(&mut bench, 310), ALL);

        // What changes under it is seen afterwards, and the dial goes on by itself.
        bench.hub.take(DIAL);
        bench.bind_dial("播放", play());
        assert!(at(&mut bench, 320).is_empty());
        assert_eq!(bench.hub.take(DIAL), [0]);
        lock(&bench.keeper.display).on_device_disconnected(PANEL);
        assert_eq!(at(&mut bench, 330), ALL);

        assert!(wall.touch());
        assert_eq!(at(&mut bench, 340), ALL);
        assert_eq!(bench.state()["state"], "sent");
        assert!(at(&mut bench, 400).is_empty());
        assert!(!wall.touch());
    }

    #[test]
    fn a_failing_panel_is_tried_a_limited_number_of_times() {
        let mut bench = Bench::new();
        bench.hub.broken.store(true, Ordering::SeqCst);
        bench.after(0);
        assert_eq!(bench.state()["state"], "sending");
        for _ in 0..200 {
            bench.after(1);
        }
        // Once and one more time after each wait, always a single key.
        assert_eq!(bench.hub.tries.load(Ordering::SeqCst), 1 + WAITS.len());
        assert_eq!(bench.state()["state"], "failed");
        assert_eq!(bench.state()["keys"][0], "failed");

        // A change starts again, and what worked is not called failed.
        bench.hub.broken.store(false, Ordering::SeqCst);
        bench.bind(2, "播放", play());
        assert_eq!(bench.after(0), ALL);
        bench.hub.broken.store(true, Ordering::SeqCst);
        bench.bind(2, "停", play());
        for _ in 0..100 {
            bench.after(1);
        }
        let state = bench.state();
        assert_eq!(
            (&state["keys"][1], &state["keys"][2]),
            (&json!("sent"), &json!("failed"))
        );
        bench.hub.broken.store(false, Ordering::SeqCst);
        bench.keeper.forget();
        assert_eq!(bench.after(0), ALL);
    }

    #[test]
    fn the_official_software_is_waited_for_as_long_as_it_takes() {
        let mut bench = Bench::new();
        bench.hub.broken.store(true, Ordering::SeqCst);
        bench.official.store(true, Ordering::SeqCst);
        for _ in 0..300 {
            bench.after(1);
        }
        assert_eq!(bench.state()["state"], "official_software");
        bench.official.store(false, Ordering::SeqCst);
        bench.after(3);
        bench.hub.broken.store(false, Ordering::SeqCst);
        assert_eq!(bench.after(3), ALL);
        assert_eq!(bench.state()["state"], "sent");
    }

    #[test]
    fn only_finished_pictures_are_kept_and_unused_ones_go() {
        let mut bench = Bench::new();
        let image = |text: String| bench.put(&json!({"images": [text]}));
        for bad in [
            png(71, [1; 3]),
            png(256, [1; 3]),
            encode_base64(b"GIF89a not a picture at all"),
            "../x".into(),
        ] {
            assert_eq!(image(bad).unwrap_err().0, 400);
        }
        let mut cut = decode_base64(&png(72, [1; 3])).unwrap();
        cut.truncate(60);
        assert_eq!(image(encode_base64(&cut)).unwrap_err().0, 400);
        cut.resize(MAX_FILE + 1, 0);
        assert_eq!(image(encode_base64(&cut)).unwrap_err().0, 413);
        for bad in [
            json!({}),
            json!({"faces": [{"look": "2|nope|x", "png": png(72, [1; 3])}]}),
            json!({"images": vec!["AAAA"; 65]}),
        ] {
            assert_eq!(bench.put(&bad).unwrap_err().0, 400);
        }
        assert!(!bench.folder.exists());

        let name = |answer: ApiResult| answer.unwrap()["images"][0].as_str().unwrap().to_owned();
        let kept = name(image(png(240, [1, 2, 3])));
        let unused = name(image(png(72, [3, 2, 1])));
        assert_eq!(name(image(png(72, [3, 2, 1]))), unused);
        assert!(bench.keeper.store.lock().unwrap().get(&kept).is_ok());
        for bad in ["../../profiles", "", &kept[1..]] {
            assert!(bench.keeper.store.lock().unwrap().get(bad).is_err());
        }
        let strange = bench.folder.join("pictures").join("mine.png");
        fs::write(&strange, b"not ours").unwrap();
        let earlier = crate::history::folder(&bench.folder.join("profiles.json"));
        fs::create_dir_all(&earlier).unwrap();
        fs::write(earlier.join("1.json"), &unused).unwrap();
        bench.keeper.store.lock().unwrap().sweep(&bench.config);
        assert!(bench.keeper.store.lock().unwrap().read(&unused).is_some());
        fs::remove_dir_all(&earlier).unwrap();
        bench.bind(0, "x", play()).picture = Some(kept.clone());
        let mut store = PictureStore::open(&bench.folder.join("profiles.json"), &bench.config);
        assert!(store.read(&kept).is_some() && store.read(&unused).is_none());
        assert!(strange.exists());

        // Full: what no key uses makes room, what was just added does not.
        for n in 0..MAX_FILES {
            let path = store.path(&format!("{n:032x}"));
            fs::write(path, b"old").unwrap();
        }
        let file = decode_base64(&png(72, [9; 3])).unwrap();
        store.add(&file, &bench.config).unwrap();
        assert_eq!(store.files().len(), 2);
        for n in 0..MAX_FILES {
            let name = format!("{n:032x}");
            fs::write(store.path(&name), b"new").unwrap();
            store.fresh.insert(name, Instant::now());
        }
        let file = decode_base64(&png(72, [8; 3])).unwrap();
        assert_eq!(store.add(&file, &bench.config).unwrap_err().0, 507);
    }

    #[test]
    fn a_damaged_or_missing_picture_falls_back_to_the_usual_one() {
        let mut bench = Bench::new();
        bench.bind(0, "播放", play());
        bench.after(0);
        let usual = lock(&bench.keeper.display).bound_icon(PANEL, 0).cloned();
        bench.bind(0, "播放", play()).picture = Some("0".repeat(32));
        assert!(bench.after(0).is_empty());
        let folder = bench.folder.join("pictures");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(format!("{}.png", "0".repeat(32))), b"damaged").unwrap();
        bench.after(0);
        let now = lock(&bench.keeper.display).bound_icon(PANEL, 0).cloned();
        assert_eq!(now, usual);
    }

    #[test]
    fn every_block_has_its_own_built_in_picture() {
        let mut artist = Artist::default();
        let mut keys = std::collections::HashSet::new();
        for block in 0..BLOCKS.len() {
            for named in [false, true] {
                let frame = artist.built_in(block, named, KEY_SIDE).unwrap();
                assert_eq!(frame.target().width(), KEY_SIDE);
                keys.insert((frame.key(), named));
            }
        }
        // A few actions share icon and colour, and three of those the name as well.
        assert!(keys.len() > 55, "{}", keys.len());
    }

    #[test]
    fn an_arrangement_counts_when_it_is_seen_twice_and_every_place_is_known() {
        let mut bench = Bench::new();
        let all = VirtualHubTransport::full_six_module_kit()
            .discover()
            .unwrap();
        let place = |column| ModulePlacement {
            column,
            row: 1,
            columns: 2,
            rows: 2,
            rotation_degrees: 0,
            standing: None,
        };
        let mut two: Vec<_> = all
            .into_iter()
            .filter(|d| {
                matches!(
                    d.model,
                    ModuleModel::M0064 | ModuleModel::M131E | ModuleModel::M003K
                )
            })
            .collect();
        for (at, device) in two.iter_mut().enumerate() {
            device.placement = Some(place(at as i8 + 1));
        }
        bench.keeper.look_at_board(&two);
        assert!(!bench.keeper.seats.1);
        bench.keeper.look_at_board(&two);
        assert!(bench.keeper.seats.1 && bench.keeper.seats.0.len() == 2);
        let last = two.iter_mut().find(|d| d.model == ModuleModel::M131E);
        last.unwrap().placement = None;
        for _ in 0..2 {
            bench.keeper.look_at_board(&two);
            assert!(!bench.keeper.seats.1);
        }
    }
}
