//! What the keys with a screen show: the user's own pictures, the pictures that the page drew for
//! the actions, and simpler ones built into the program for when no page was ever opened.
//!
//! The files are kept beside the configuration, so everything is there again after a restart. A
//! thread puts them on the panel and sends only what changed.
use crate::display::SharedDisplay;
use crate::preview::{decode_base64, encode_base64};
use crate::server::ApiResult;
use hub_actions::{ActionBackend, ActionKind, AudioOp, AudioTarget, MediaCommand};
use hub_display::{
    decode_png, render, AnimatedIcon, AnimationFrame, ByteOrder, ColorFormat, DisplayTarget,
    FitMode, LoopMode, RenderedFrame, SourceImage,
};
use hub_flow::{AppConfig, Binding, BindingAction, FlowDispatcher};
use hub_hal::{display_size, HidTransport, ModuleModel};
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
pub const BLOCKS: [(&str, &str); 35] = [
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
    ("set_brightness", "調整亮度"),
    ("other", "其他動作"),
];
/// Made by `scripts/draw-default-faces.mjs`: for every block one picture without its name and one with it.
static BUILT_IN: &[u8] = include_bytes!("../assets/default-faces.png");
const BUILT_IN_COLUMNS: u32 = 10;

const KEYS: usize = 15;
const KEY_SIDE: u32 = 72;
/// Of a key that does nothing.
const BLANK: [u8; 3] = [0x11, 0x10, 0x15];

const MAX_FILE: usize = 180_000;
const MAX_FILES: usize = 512;
const MAX_TOTAL: u64 = 16 * 1024 * 1024;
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
            ActionKind::SwitchProfile { .. } => "page",
            ActionKind::LaunchApp { .. } => "launch_app",
            ActionKind::SetBrightness { .. } => "set_brightness",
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

/// Everything that the usual picture of a key depends on, like `lookOf` in `app/model.js`. The
/// number changes with the way pictures are drawn, so that old ones are not used any more.
pub fn look_of(binding: &Binding) -> String {
    let label: String = binding.label.chars().take(16).collect();
    format!("1|{}|{label}", block_of(&binding.action))
}

fn is_look(text: &str) -> bool {
    let mut parts = text.splitn(3, '|');
    parts.next() == Some("1")
        && parts
            .next()
            .is_some_and(|b| BLOCKS.iter().any(|(id, _)| *id == b))
        && parts
            .next()
            .is_some_and(|label| label.chars().count() <= 16)
}

/// Whether this can be the name of a kept picture.
pub(crate) fn is_name(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn fit(image: &SourceImage, side: u32) -> Option<RenderedFrame> {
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
        let used: std::collections::HashSet<_> = bindings().map(look_of).collect();
        self.fresh.retain(|_, since| since.elapsed() < FRESH);
        let fresh = &self.fresh;
        self.looks
            .retain(|look, name| used.contains(look) || fresh.contains_key(name));
        let mut written = serde_json::to_string(config).unwrap_or_default();
        for path in [self.config.clone(), self.config.with_extension("prev.json")] {
            written += &fs::read_to_string(path).unwrap_or_default();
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

    fn source(&self, wanted: &Wanted) -> Source {
        let Wanted::Key {
            look,
            block,
            named,
            own,
        } = wanted
        else {
            return Source::Blank;
        };
        let own = own.as_ref().filter(|name| self.path(name).is_file());
        match own.or_else(|| self.looks.get(look)) {
            Some(name) => Source::File {
                name: name.clone(),
                block: *block,
                named: *named,
            },
            None => Source::BuiltIn {
                block: *block,
                named: *named,
            },
        }
    }
}

/// The engine does not trust what the page made of a picture. Returns the name for it.
fn check(png: &[u8]) -> Result<String, (u16, &'static str)> {
    const WRONG: (u16, &str) = (400, "圖片要先在網頁裁好，才能存起來");
    if png.len() > MAX_FILE {
        return Err((413, "圖片太大"));
    }
    // The size is in the header, so nothing big is decoded.
    let side = png
        .get(..24)
        .filter(|head| head.starts_with(b"\x89PNG\r\n\x1a\n"))
        .map(|head| {
            let number = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().unwrap());
            (number(16), number(20))
        });
    let sides = [ModuleModel::M4315, ModuleModel::M131E].map(|m| display_size(&m).unwrap().1);
    let side = match side {
        Some((w, h)) if w == h && sides.contains(&w) => w,
        _ => return Err(WRONG),
    };
    let image = decode_png(png).map_err(|_| WRONG)?;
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
    },
}

fn wanted<B: ActionBackend>(dispatcher: &FlowDispatcher<B>) -> Vec<Wanted> {
    let mut keys = vec![Wanted::Blank; KEYS];
    let bindings = dispatcher.active_profile().map(|p| &p.bindings);
    for binding in bindings.into_iter().flatten() {
        let index = usize::from(binding.control_index);
        if binding.model != ModuleModel::M4315 || index >= KEYS {
            continue;
        }
        let id = block_of(&binding.action);
        let block = BLOCKS.iter().position(|(b, _)| *b == id);
        let block = block.unwrap_or(BLOCKS.len() - 1);
        keys[index] = Wanted::Key {
            look: look_of(binding),
            block,
            named: binding.label == BLOCKS[block].1,
            own: binding.picture.clone(),
        };
    }
    keys
}

#[derive(Clone, PartialEq, Debug)]
enum Source {
    Blank,
    BuiltIn {
        block: usize,
        named: bool,
    },
    /// With what to show should the file turn out to be damaged.
    File {
        name: String,
        block: usize,
        named: bool,
    },
}

/// Decodes the built-in pictures at most once per round, and does not keep them.
#[derive(Default)]
struct Artist(Option<SourceImage>);
impl Artist {
    fn icon(&mut self, source: &Source, store: &PictureStore) -> Option<AnimatedIcon> {
        let frame = match source {
            Source::Blank => fit(&SourceImage::from_rgb888(1, 1, &BLANK).ok()?, KEY_SIDE)?,
            Source::BuiltIn { block, named } => self.built_in(*block, *named)?,
            Source::File { name, block, named } => {
                let file = store.read(name).and_then(|file| decode_png(&file).ok());
                match file.and_then(|image| fit(&image, KEY_SIDE)) {
                    Some(frame) => frame,
                    None => self.built_in(*block, *named)?,
                }
            }
        };
        let frame = AnimationFrame {
            frame,
            delay_ms: 100,
        };
        AnimatedIcon::new(vec![frame], LoopMode::Forever).ok()
    }

    fn built_in(&mut self, block: usize, named: bool) -> Option<RenderedFrame> {
        if self.0.is_none() {
            self.0 = decode_png(BUILT_IN).ok();
        }
        let at = block as u32 * 2 + u32::from(named);
        let all = self.0.as_ref()?;
        let one = all.tile(KEY_SIDE, at % BUILT_IN_COLUMNS, at / BUILT_IN_COLUMNS)?;
        fit(&one, KEY_SIDE)
    }
}

/// How long to wait after each failed try. After the last one it needs a change, a reconnect or the
/// user to try again.
const WAITS: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
];
const SCAN: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(250);

struct Panel {
    simulated: bool,
    /// What is bound to each key, `None` before the first round.
    bound: Vec<Option<Source>>,
    sent: Vec<bool>,
    failures: usize,
    next: Instant,
    resets: u64,
    /// The official software has the panel now.
    lent: bool,
}
impl Panel {
    fn new(now: Instant, simulated: bool) -> Self {
        Self {
            simulated,
            bound: vec![None; KEYS],
            sent: vec![false; KEYS],
            failures: 0,
            next: now,
            resets: 0,
            lent: false,
        }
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
            () => "sending",
        }
    }
    fn describe(&self, id: &str) -> Value {
        json!({"logical_id": id, "model": "M4315", "simulated": self.simulated,
            "state": self.state(self.sent.iter().all(|sent| *sent)),
            "keys": self.sent.iter().map(|sent| self.state(*sent)).collect::<Vec<_>>()})
    }
}

type Status = Arc<Mutex<Vec<Value>>>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps every connected M4315 showing what the configuration says. The M131E gets nothing by
/// itself, because the direction of its pictures is not known yet.
struct Keeper<T> {
    transport: T,
    display: SharedDisplay,
    store: Arc<Mutex<PictureStore>>,
    official: Box<dyn Fn() -> bool + Send>,
    stop: Arc<AtomicBool>,
    status: Status,
    panels: HashMap<String, Panel>,
    scan: Option<Instant>,
}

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
        let there: Vec<_> = devices
            .iter()
            .filter(|d| d.model == ModuleModel::M4315)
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
            self.panels
                .entry(device.logical_id.clone())
                .or_insert_with(|| Panel::new(now, device.simulated));
        }
    }

    fn round(&mut self, now: Instant, wanted: &[Wanted]) {
        self.look_for_panels(now);
        let sources: Vec<_> = {
            let store = lock(&self.store);
            wanted.iter().map(|w| store.source(w)).collect()
        };
        let mut artist = Artist::default();
        for (id, panel) in &mut self.panels {
            let resets = lock(&self.display).resets(id);
            if resets != panel.resets {
                panel.resets = resets;
                panel.sent.fill(false);
                panel.begin_again(now);
            }
            for (slot, source) in sources.iter().enumerate() {
                if panel.bound[slot].as_ref() == Some(source) {
                    continue;
                }
                let Some(icon) = artist.icon(source, &lock(&self.store)) else {
                    continue;
                };
                let mut display = lock(&self.display);
                // Two different sources can be the same picture.
                if display.bound_icon(id, slot as u8) != Some(&icon)
                    && display
                        .bind_icon(id, &ModuleModel::M4315, slot as u8, icon)
                        .is_err()
                {
                    continue;
                }
                panel.bound[slot] = Some(source.clone());
                panel.sent[slot] = false;
                panel.begin_again(now);
            }
            if panel.failures > WAITS.len() || now < panel.next {
                continue;
            }
            for slot in 0..KEYS {
                if panel.sent[slot] || panel.bound[slot].is_none() {
                    continue;
                }
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
                // Not locked for the whole round, others need it as well.
                let result = lock(&self.display).sync_frame(
                    &mut self.transport,
                    id,
                    &ModuleModel::M4315,
                    slot as u8,
                    0,
                );
                if result.is_ok() {
                    panel.sent[slot] = true;
                    panel.failures = 0;
                    panel.lent = false;
                    continue;
                }
                // The others would fail as well. Waiting for the official software to end is no
                // failure: that can take as long as it wants.
                panel.lent = (self.official)();
                if panel.lent {
                    panel.failures = 0;
                    panel.next = now + SCAN;
                } else {
                    let wait = WAITS.get(panel.failures).copied().unwrap_or_default();
                    panel.next = now + wait;
                    panel.failures += 1;
                }
                break;
            }
        }
        *lock(&self.status) = (self.panels.iter())
            .map(|(id, panel)| panel.describe(id))
            .collect();
    }

    /// Draws everything again, for when nobody knows what the screens show.
    fn forget(&mut self) {
        for id in self.panels.keys() {
            lock(&self.display).on_device_disconnected(id);
        }
    }
}

enum Message {
    Look,
    Again,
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
}

impl Pictures {
    pub fn start<B: ActionBackend + Send + 'static>(
        transport: Box<dyn HidTransport>,
        dispatcher: Arc<Mutex<FlowDispatcher<B>>>,
        display: SharedDisplay,
        store: Arc<Mutex<PictureStore>>,
        official: Box<dyn Fn() -> bool + Send>,
    ) -> io::Result<Self> {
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
            scan: None,
        };
        let ended = Arc::clone(&stop);
        let (asked, done) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let (asked_now, done_now) = (Arc::clone(&asked), Arc::clone(&done));
        let thread = std::thread::Builder::new()
            .name("panel-pictures".into())
            .spawn(move || {
                let mut last = Vec::new();
                while !ended.load(Ordering::Acquire) {
                    let mut seen = asked_now.load(Ordering::Acquire);
                    // While a macro runs, the last known pictures stay.
                    if let Ok(dispatcher) = dispatcher.try_lock() {
                        last = wanted(&dispatcher);
                    } else {
                        seen = done_now.load(Ordering::Acquire);
                    }
                    if !last.is_empty() {
                        keeper.round(Instant::now(), &last);
                        done_now.store(seen, Ordering::Release);
                    }
                    match receiver.recv_timeout(TICK) {
                        Ok(Message::Again) => keeper.forget(),
                        Ok(Message::Look) | Err(mpsc::RecvTimeoutError::Timeout) => (),
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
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
                panel["keys"] = json!(vec!["sending"; KEYS]);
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
    use hub_hal::{DeviceCommand, DeviceDescriptor, HalError, VirtualHubTransport};
    use std::sync::atomic::AtomicUsize;

    const PANEL: &str = "sim-m4315-0";
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    /// A panel that can be pulled out and can refuse pictures.
    #[derive(Clone, Default)]
    struct Hub {
        sent: Arc<Mutex<Vec<(String, u8)>>>,
        tries: Arc<AtomicUsize>,
        gone: Arc<AtomicBool>,
        broken: Arc<AtomicBool>,
    }
    impl Hub {
        /// The keys that got a picture since the last call.
        fn take(&self) -> Vec<u8> {
            let sent = std::mem::take(&mut *self.sent.lock().unwrap());
            assert!(sent.iter().all(|(id, _)| id == PANEL), "only the M4315");
            sent.into_iter().map(|(_, slot)| slot).collect()
        }
    }
    impl HidTransport for Hub {
        fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
            let all = VirtualHubTransport::full_six_module_kit().discover()?;
            let gone = self.gone.load(Ordering::SeqCst);
            Ok(all
                .into_iter()
                .filter(|d| !gone || d.logical_id != PANEL)
                .collect())
        }
        fn poll_input(&mut self, _: &str) -> Result<Option<Vec<u8>>, HalError> {
            Ok(None)
        }
        fn send_command(&mut self, id: &str, command: &DeviceCommand) -> Result<(), HalError> {
            self.tries.fetch_add(1, Ordering::SeqCst);
            if self.broken.load(Ordering::SeqCst) {
                return Err(HalError::DeviceNotFound("broken".into()));
            }
            let DeviceCommand::ShowImage { slot, .. } = command else {
                panic!("only pictures")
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
                scan: None,
            };
            Self {
                keeper,
                hub,
                official,
                now: Instant::now(),
                config,
                folder,
            }
        }
        fn bind(&mut self, index: u8, label: &str, action: ActionKind) -> &mut Binding {
            let bindings = &mut self.config.profiles[0].bindings;
            bindings.retain(|b| b.control_index != index);
            bindings.push(Binding {
                model: ModuleModel::M4315,
                control_index: index,
                label: label.into(),
                action: action.into(),
                awaiting_import_consent: false,
                picture: None,
            });
            bindings.last_mut().unwrap()
        }
        /// Lets some time pass and returns which keys were drawn.
        fn after(&mut self, seconds: u64) -> Vec<u8> {
            self.now += Duration::from_secs(seconds);
            let backend = hub_actions::RecordingBackend::default();
            let dispatcher = FlowDispatcher::new(self.config.clone(), backend);
            self.keeper.round(self.now, &wanted(&dispatcher));
            self.hub.take()
        }
        fn put(&self, body: &Value) -> ApiResult {
            let mut store = self.keeper.store.lock().unwrap();
            store.put(body.to_string().as_bytes(), &self.config)
        }
        fn state(&self) -> Value {
            self.keeper.status.lock().unwrap()[0].clone()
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
    const ALL: [u8; KEYS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];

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
        });
        assert_eq!(bench.after(0), [9]);
    }

    #[test]
    fn everything_is_drawn_again_after_a_reconnect_a_reset_and_a_restart() {
        let mut bench = Bench::new();
        let look = look_of(bench.bind(0, "播放", play()));
        let own = bench.put(&json!({"images": [png(72, [200, 0, 0])], "faces": [{"look": look, "png": png(72, [0, 200, 0])}]}));
        let own = own.unwrap()["images"][0].as_str().unwrap().to_owned();
        bench.bind(1, "歌", play()).picture = Some(own.clone());
        assert_eq!(bench.after(0), ALL);

        bench.hub.gone.store(true, Ordering::SeqCst);
        assert!(bench.after(3).is_empty());
        assert!(bench.keeper.status.lock().unwrap().is_empty());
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
            json!({"faces": [{"look": "1|nope|x", "png": png(72, [1; 3])}]}),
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
                let frame = artist.built_in(block, named).unwrap();
                assert_eq!(frame.target().width(), KEY_SIDE);
                keys.insert((frame.key(), named));
            }
        }
        // A few actions share icon and colour, and three of those the name as well.
        assert!(keys.len() > 55, "{}", keys.len());
    }
}
