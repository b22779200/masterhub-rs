//! What the screen dial can show by itself: the time, a volume, temperatures and load.
//!
//! The engine draws it, because no page has to be open. Digits and words come from one picture that
//! `scripts/draw-default-faces.mjs` makes.
use crate::accounts::{Accounts, Limit, Reset, Service, Usage, Whose};
use crate::agents::{About, Agent, Agents, Doing};
use crate::audio_devices::VolumeReader;
use crate::now_playing::png;
use crate::pictures::{fit, KEY_SIDE};
use crate::preview::encode_base64;
use crate::server::ApiResult;
use crate::skins::{Anchor, Look, Ring, Skin, Skins, Spot};
use crate::weather::{Report, Sky, Weather, WeatherReader};
use hub_display::{
    decode_png, render, ByteOrder, ColorFormat, DisplayTarget, FitMode, RenderedFrame, SourceImage,
};
use hub_flow::{DialFace, Shown};
use hub_win32::sensors::{self, Clock, Disk, Readings, Sensors};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often the computer is asked, and how long after the last question.
const PACE: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Word {
    Volume,
    Muted,
    CpuTemperature,
    GpuTemperature,
    CpuLoad,
    GpuLoad,
    Memory,
    Brightness,
    Cpu,
    Gpu,
    Sunday,
    DownloadKilo = 17,
    DownloadMega,
    UploadKilo,
    UploadMega,
    Antigravity,
    Resets,
    PageNumber,
    Claude,
    Codex,
    Busy,
    Waiting,
    Done,
    Idle,
    Closed,
    SessionLeft,
    WeekLeft,
    Session,
    Week,
    Sessions,
    Clear,
    Clouds,
    Overcast,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Thunder,
    Weather,
    NoPlace,
    DiskFree,
    Left,
    /// Behind the time that is left until then.
    ToReset,
}
fn sky(sky: Sky) -> (Word, [u8; 3]) {
    match sky {
        Sky::Clear => (Word::Clear, AMBER),
        Sky::Clouds => (Word::Clouds, SOFT),
        Sky::Overcast => (Word::Overcast, SOFT),
        Sky::Fog => (Word::Fog, SOFT),
        Sky::Drizzle => (Word::Drizzle, CYAN),
        Sky::Rain => (Word::Rain, CYAN),
        Sky::Snow => (Word::Snow, INK),
        Sky::Thunder => (Word::Thunder, RED),
    }
}

/// One picture of the dial, before it is drawn. Equal ones look the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reading {
    Clock(Clock),
    Percent(Word, Option<u8>),
    Degrees(Word, Option<u8>),
    Temperatures(Option<u8>, Option<u8>),
    /// `true` for what is sent.
    Traffic(bool, Option<Speed>),
    /// Number and count.
    Page(u8, u8),
    /// The name of the program, and what it does if that is known.
    Agent(Word, Option<Agent>),
    /// The same while the agent waits for the user, every other moment.
    Calling(Word, u8),
    /// Both limits of an account.
    Usage(Word, Option<Whose>, Option<Usage>),
    /// How long it is until they begin again.
    Resets(Word, Option<Whose>, Option<Usage>),
    /// One of them, `true` for the one of a week.
    Limit(Word, Option<Whose>, bool, Option<Limit>),
    /// The same of several accounts, one under the other.
    Compare(Word, bool, [Option<(Whose, Option<Limit>)>; 3]),
    Disk(Option<Disk>),
    Date(Clock),
    Weather(Report),
}
fn doing(agent: Option<Agent>) -> (Word, [u8; 3]) {
    match agent.map_or(Doing::Closed, |agent| agent.doing) {
        Doing::Waiting => (Word::Waiting, AMBER),
        Doing::Busy => (Word::Busy, CYAN),
        Doing::Done => (Word::Done, GREEN),
        Doing::Idle => (Word::Idle, SOFT),
        Doing::Closed => (Word::Closed, SOFT),
    }
}
/// How many of them there are, when that says anything.
fn several(agent: Option<Agent>) -> Option<u8> {
    let known = agent.filter(|a| a.count > 1 && a.doing > Doing::Idle);
    known.map(|agent| agent.count)
}
impl Reading {
    /// What it changes to and back while somebody has to answer.
    pub fn calling(self) -> Option<Self> {
        match self {
            Self::Agent(name, Some(agent)) if agent.doing == Doing::Waiting => {
                Some(Self::Calling(name, agent.count))
            }
            _ => None,
        }
    }
}
/// The colours of the number and of the bar for what is left, in percent.
fn left(percent: Option<u8>) -> ([u8; 3], [u8; 3]) {
    match percent {
        Some(..=10) => (RED, RED),
        Some(..=30) => (INK, AMBER),
        _ => (INK, CYAN),
    }
}
#[derive(Clone, Copy)]
enum Part {
    Both,
    Session,
    Week,
    Resets,
    /// Of all accounts, `true` for the one of a week.
    Compare(bool),
}
/// The account of a face that shows one, and what of it.
fn account(face: DialFace) -> Option<(Word, Part)> {
    Some(match face {
        DialFace::ClaudeUsage => (Word::Claude, Part::Both),
        DialFace::ClaudeSession => (Word::Claude, Part::Session),
        DialFace::ClaudeWeek => (Word::Claude, Part::Week),
        DialFace::ClaudeReset => (Word::Claude, Part::Resets),
        DialFace::CodexUsage => (Word::Codex, Part::Both),
        DialFace::CodexSession => (Word::Codex, Part::Session),
        DialFace::CodexWeek => (Word::Codex, Part::Week),
        DialFace::CodexReset => (Word::Codex, Part::Resets),
        DialFace::AntigravityUsage => (Word::Antigravity, Part::Both),
        DialFace::AntigravitySession => (Word::Antigravity, Part::Session),
        DialFace::AntigravityWeek => (Word::Antigravity, Part::Week),
        DialFace::AntigravityReset => (Word::Antigravity, Part::Resets),
        DialFace::ClaudeCompareSession => (Word::Claude, Part::Compare(false)),
        DialFace::ClaudeCompareWeek => (Word::Claude, Part::Compare(true)),
        DialFace::CodexCompareSession => (Word::Codex, Part::Compare(false)),
        DialFace::CodexCompareWeek => (Word::Codex, Part::Compare(true)),
        _ => return None,
    })
}
fn service_of(account: Word) -> Service {
    match account {
        Word::Claude => Service::Claude,
        Word::Codex => Service::Codex,
        _ => Service::Antigravity,
    }
}

/// As it is written, so that a change nobody can read is none: thousands of bytes a second, or
/// tenths of a million.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Speed {
    Kilo(u16),
    MegaTenths(u32),
}
impl Speed {
    fn of(bytes: u32) -> Self {
        if bytes < 999_500 {
            return Self::Kilo(((bytes + 500) / 1000) as u16);
        }
        let tenths = (bytes + 50_000) / 100_000;
        Self::MegaTenths(if tenths < 1000 {
            tenths
        } else {
            (tenths + 5) / 10 * 10
        })
    }
    fn text(self) -> String {
        match self {
            Self::Kilo(n) => n.to_string(),
            Self::MegaTenths(n) if n < 1000 => format!("{}.{}", n / 10, n % 10),
            Self::MegaTenths(n) => (n / 10).to_string(),
        }
    }
}
fn traffic_word(up: bool, speed: Option<Speed>) -> Word {
    match (up, speed) {
        (false, Some(Speed::MegaTenths(_))) => Word::DownloadMega,
        (false, _) => Word::DownloadKilo,
        (true, Some(Speed::MegaTenths(_))) => Word::UploadMega,
        (true, _) => Word::UploadKilo,
    }
}

#[derive(Default)]
struct Shared {
    asked: Option<Instant>,
    /// When the graphics card was asked for.
    graphics: Option<Instant>,
    latest: Option<Readings>,
}

/// Asks this computer only while the dial shows something of it, on a thread of its own: a sleeping
/// graphics card can take its time.
pub(crate) struct Gauges {
    shared: Arc<Mutex<Shared>>,
    volume: Arc<VolumeReader>,
    agents: Agents,
    weather: Arc<WeatherReader>,
    accounts: Arc<Accounts>,
    skins: Arc<Skins>,
    simulated: bool,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}
impl Gauges {
    /// `simulated`: invented values for virtual mode. `sensors`: whether this computer may be asked.
    pub fn new(
        simulated: bool,
        sensors: bool,
        volume: Arc<VolumeReader>,
        weather: Arc<WeatherReader>,
        accounts: Arc<Accounts>,
    ) -> Self {
        let mut gauges = Self {
            shared: Arc::default(),
            volume,
            agents: Agents::new(simulated, sensors, &accounts),
            accounts,
            skins: Arc::new(Skins::open(std::path::Path::new(""))),
            weather,
            simulated,
            stop: None,
            thread: None,
        };
        if !simulated && sensors {
            let (stop, stopped) = mpsc::channel();
            let shared = Arc::clone(&gauges.shared);
            let name = std::thread::Builder::new().name("sensors".into());
            gauges.thread = name.spawn(move || watch(&shared, &stopped)).ok();
            gauges.stop = Some(stop);
        }
        gauges
    }

    /// With the styles that are kept beside the configuration.
    pub fn with_skins(mut self, skins: Arc<Skins>) -> Self {
        self.skins = skins;
        self
    }
    pub fn skins(&self) -> &Arc<Skins> {
        &self.skins
    }

    /// What Claude Code does from now on, for tests.
    #[cfg(test)]
    pub fn pretend(&self, claude: Agent) {
        self.agents.pretend(claude);
    }

    /// What Claude Code and Codex do. Asking keeps them being watched.
    pub fn doing(&self) -> [Option<Doing>; 2] {
        let claude = self.agents.latest(About::Claude).claude;
        let codex = self.agents.latest(About::Codex).codex;
        [claude, codex].map(|agent| agent.map(|agent| agent.doing))
    }

    /// What is left of each limit, in percent: whose it is, and whether it is the one of a week.
    pub fn limits(&self) -> Vec<((Service, u8, bool), u8)> {
        let mut all = Vec::new();
        for service in Service::ALL {
            for (whose, usage) in self.accounts.compare(service).into_iter().flatten() {
                let usage = usage.map(|usage| [(false, usage.session), (true, usage.week)]);
                for (weekly, limit) in usage.into_iter().flatten() {
                    all.extend(limit.map(|limit| ((service, whose.at, weekly), limit.left)));
                }
            }
        }
        all
    }

    pub fn simulated(&self) -> bool {
        self.simulated
    }

    pub fn volume_state(&self) -> (Option<u8>, bool) {
        let now = if self.simulated {
            Some((50, false))
        } else {
            (self.volume)()
        };
        match now {
            Some((level, muted)) => (Some(level), muted),
            None => (None, false),
        }
    }

    pub fn temperature_peak(&self) -> Option<u8> {
        let now = self.latest(DialFace::Temperatures);
        match (now.cpu_temperature, now.gpu_temperature) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        }
    }

    pub fn volume(&self) -> Reading {
        let now = if self.simulated {
            Some((50, false))
        } else {
            (self.volume)()
        };
        match now {
            Some((_, true)) => Reading::Percent(Word::Muted, now.map(|(level, _)| level)),
            _ => Reading::Percent(Word::Volume, now.map(|(level, _)| level)),
        }
    }

    pub fn read(&self, shown: Shown) -> Reading {
        let face = shown.face;
        if let Some((name, part)) = account(face) {
            let of = |weekly, usage: Option<Usage>| match weekly {
                true => usage.and_then(|usage| usage.week),
                false => usage.and_then(|usage| usage.session),
            };
            if let Part::Compare(weekly) = part {
                let all = self.accounts.compare(service_of(name));
                let all = all.map(|one| one.map(|(whose, usage)| (whose, of(weekly, usage))));
                return Reading::Compare(name, weekly, all);
            }
            let (whose, usage) = self.accounts.latest(service_of(name), shown.account);
            return match part {
                Part::Resets => Reading::Resets(name, whose, usage),
                Part::Session => Reading::Limit(name, whose, false, of(false, usage)),
                Part::Week => Reading::Limit(name, whose, true, of(true, usage)),
                Part::Both | Part::Compare(_) => Reading::Usage(name, whose, usage),
            };
        }
        let now = match face {
            DialFace::Clock => return Reading::Clock(sensors::clock()),
            DialFace::Volume => return self.volume(),
            DialFace::Weather => return Reading::Weather(self.weather.latest()),
            DialFace::Date => return Reading::Date(sensors::clock()),
            DialFace::Claude => {
                return Reading::Agent(Word::Claude, self.agents.latest(About::Claude).claude)
            }
            DialFace::Codex => {
                return Reading::Agent(Word::Codex, self.agents.latest(About::Codex).codex)
            }
            _ => self.latest(face),
        };
        match face {
            DialFace::Temperatures => {
                Reading::Temperatures(now.cpu_temperature, now.gpu_temperature)
            }
            DialFace::CpuTemperature => Reading::Degrees(Word::CpuTemperature, now.cpu_temperature),
            DialFace::GpuTemperature => Reading::Degrees(Word::GpuTemperature, now.gpu_temperature),
            DialFace::CpuLoad => Reading::Percent(Word::CpuLoad, now.cpu_load),
            DialFace::GpuLoad => Reading::Percent(Word::GpuLoad, now.gpu_load),
            DialFace::Download => Reading::Traffic(false, now.download.map(Speed::of)),
            DialFace::Upload => Reading::Traffic(true, now.upload.map(Speed::of)),
            DialFace::DiskFree => Reading::Disk(now.disk),
            // The caller knows the page.
            DialFace::PageNumber => Reading::Page(1, 1),
            _ => Reading::Percent(Word::Memory, now.memory),
        }
    }

    fn latest(&self, face: DialFace) -> Readings {
        if self.simulated {
            return Readings {
                cpu_temperature: Some(62),
                gpu_temperature: Some(54),
                cpu_load: Some(18),
                gpu_load: Some(7),
                memory: Some(43),
                download: Some(12_300_000),
                upload: Some(850_000),
                disk: Some(Disk {
                    free_gb: 412,
                    free_percent: 44,
                }),
            };
        }
        let mut shared = lock(&self.shared);
        shared.asked = Some(Instant::now());
        let graphics = [
            DialFace::Temperatures,
            DialFace::GpuTemperature,
            DialFace::GpuLoad,
        ];
        if graphics.contains(&face) {
            shared.graphics = shared.asked;
        }
        shared.latest.unwrap_or_default()
    }

    fn read_account(&self, shown: Shown) -> Option<Reading> {
        account(shown.face).map(|_| self.read(shown))
    }

    /// For the page, which shows the same: `null` for what is not known.
    pub fn describe(&self, shown: Option<Shown>) -> Value {
        let Some(shown) = shown else {
            return Value::Null;
        };
        let face = shown.face;
        let agent = match face {
            DialFace::Claude => (self.agents.latest(About::Claude).claude).map(Agent::json),
            DialFace::Codex => (self.agents.latest(About::Codex).codex).map(Agent::json),
            _ => None,
        };
        let (mut whose, mut usage, mut compare) = (None, None, None);
        match self.read_account(shown) {
            Some(Reading::Compare(_, _, all)) => {
                let of = |(whose, limit): (Whose, Option<Limit>)| json!({"name": whose.name.text(), "at": whose.at, "left": limit.map(|limit| limit.left)});
                compare = Some(all.into_iter().flatten().map(of).collect::<Vec<_>>());
            }
            Some(_) => {
                let service = account(face).map(|(name, _)| service_of(name));
                let known = service.map(|service| self.accounts.latest(service, shown.account));
                (whose, usage) = known.unwrap_or_default();
            }
            None => (),
        }
        let whose = whose.map(|whose| json!({"name": whose.name.text(), "at": whose.at}));
        let usage = usage.map(Usage::json);
        let weather = (face == DialFace::Weather).then(|| match self.weather.latest() {
            Report::Known(weather) => weather.json(),
            Report::NoPlace => json!("no_place"),
            Report::Unknown => Value::Null,
        });
        let now = self.latest(face);
        json!({"weather": weather, "agent": agent, "usage": usage, "account": whose, "compare": compare, "cpu_temperature": now.cpu_temperature, "gpu_temperature": now.gpu_temperature,
            "cpu_load": now.cpu_load, "gpu_load": now.gpu_load, "memory": now.memory,
            "download": now.download, "upload": now.upload,
            "disk": now.disk.map(|disk| json!({"free_gb": disk.free_gb, "free_percent": disk.free_percent}))})
    }

    /// The very pictures that the keys get for these values, which have commas between them. The
    /// one that a key changes to and back has `!` after its name.
    pub fn key_faces(&self, names: &str) -> ApiResult {
        const WRONG: (u16, &str) = (400, "沒有這種數值");
        let failed = (500, "畫面畫不出來");
        let mut faces = serde_json::Map::new();
        let pen = Pen::new().ok_or(failed)?;
        for name in names.split(',').take(15) {
            // "page_number:2:3" is the second page of three.
            let mut parts = name.split(':');
            let (kind, number, count) = (parts.next(), parts.next(), parts.next());
            let small = |text: Option<&str>| text.and_then(|n| n.parse::<u8>().ok());
            if let (Some("page_number"), Some(number), Some(count)) =
                (kind, small(number), small(count))
            {
                let page = Reading::Page(number.min(10), count.min(10));
                faces.insert(name.into(), json!(self.key_png(&pen, &page).ok_or(failed)?));
                continue;
            }
            // "codex_usage:2" is the one of the second account.
            let (face, account) = match (kind, number, count) {
                (Some(kind), Some(id), None) => (kind, Some(id.parse().map_err(|_| WRONG)?)),
                _ => (name, None),
            };
            let face: DialFace = serde_json::from_value(json!(face)).map_err(|_| WRONG)?;
            if !face.fits_key() {
                return Err(WRONG);
            }
            let reading = self.read(Shown { face, account });
            let picture = self.key_png(&pen, &reading).ok_or(failed)?;
            faces.insert(name.into(), json!(picture));
            if let Some(calling) = reading.calling() {
                let picture = self.key_png(&pen, &calling).ok_or(failed)?;
                faces.insert(format!("{name}!"), json!(picture));
            }
        }
        Ok(Value::Object(faces))
    }
    /// What the dial shows for a value, for the page to put over the background of the style: the
    /// number and words as the engine writes them, and which background and scene belong to them.
    /// `volume=45`, `muted=45` and `brightness=45` are levels that are not read from the computer;
    /// `!` at the end is the other picture of an agent that calls.
    pub fn dial_words(&self, name: &str) -> ApiResult {
        const WRONG: (u16, &str) = (400, "沒有這種數值");
        let level = name.split_once('=').map(|(kind, level)| {
            let word = match kind {
                "volume" => Word::Volume,
                "muted" => Word::Muted,
                "brightness" => Word::Brightness,
                _ => return Err(WRONG),
            };
            let level = level.parse::<u8>().ok().filter(|level| *level <= 100);
            Ok(Reading::Percent(word, Some(level.ok_or(WRONG)?)))
        });
        let calls = name.ends_with('!');
        let reading = match level {
            Some(level) => level?,
            None => {
                let mut parts = name.trim_end_matches('!').splitn(2, ':');
                let face: DialFace =
                    serde_json::from_value(json!(parts.next())).map_err(|_| WRONG)?;
                let account = parts.next().map(|id| id.parse().map_err(|_| WRONG));
                let account = account.transpose()?;
                self.read(Shown { face, account })
            }
        };
        let reading = reading.calling().filter(|_| calls).unwrap_or(reading);
        let Some(skin) = self.skins.now() else {
            return Ok(Value::Null);
        };
        let failed = (500, "畫面畫不出來");
        let pen = Pen::new().ok_or(failed)?;
        let words = pen.words(&reading, &skin, &self.skins).ok_or(failed)?;
        let png = png(SIDE, SIDE, &words).ok_or(failed)?;
        let scene = Scene::of(&reading, &skin.look);
        Ok(
            json!({"png": encode_base64(&png), "ground": ground(&reading, &skin.look),
            "scene": scene.map(|scene| json!({"kind": scene.kind, "level": scene.level, "muted": scene.muted}))}),
        )
    }
    fn key_png(&self, pen: &Pen, reading: &Reading) -> Option<String> {
        let frame = fit(&pen.draw_key(reading, &self.skins)?, KEY_SIDE)?;
        Some(encode_base64(&png(KEY_SIDE, KEY_SIDE, frame.bytes())?))
    }
}
impl Drop for Gauges {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn watch(shared: &Mutex<Shared>, stopped: &mpsc::Receiver<()>) {
    let mut sensors: Option<Sensors> = None;
    let mut wait = Duration::ZERO;
    while stopped.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
        wait = Duration::from_millis(250);
        let recent = |at: Option<Instant>| at.is_some_and(|at| at.elapsed() < PATIENCE);
        let (asked, graphics) = {
            let shared = lock(shared);
            (recent(shared.asked), recent(shared.graphics))
        };
        if !asked {
            if sensors.take().is_some() {
                lock(shared).latest = None;
            }
            continue;
        }
        // The load needs two looks, so the first answer comes a moment later.
        if let Some(open) = &mut sensors {
            let now = open.read(graphics);
            lock(shared).latest = Some(now);
            wait = PACE;
        } else {
            sensors = Some(Sensors::open());
        }
    }
}

/* ---------- drawing ---------- */

const SIDE: u32 = 240;
/// White on black: digits of two sizes, and below them the words, four in a row.
/// One sheet for each language.
fn glyphs(language: &str) -> &'static [u8] {
    match language {
        "en" => include_bytes!("../assets/dial-glyphs.en.png"),
        "zh-Hans" => include_bytes!("../assets/dial-glyphs.zh-Hans.png"),
        "ja" => include_bytes!("../assets/dial-glyphs.ja.png"),
        "de" => include_bytes!("../assets/dial-glyphs.de.png"),
        _ => include_bytes!("../assets/dial-glyphs.png"),
    }
}
const SHEET: (u32, u32) = (960, 604);
const LARGE: (u32, u32) = (60, 96);
const SMALL: (u32, u32) = (26, 40);
const WORD: (u32, u32) = (210, 36);
/// The last three are there only small.
const SIGNS: [char; 19] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ':', '%', '°', '/', '.', '-', 'D', 'H', 'M',
];
/// One for each account of a service, in this order. The same as `HUES` in `app/model.js`.
const HUES: [[u8; 3]; 6] = [
    [0xff, 0x9f, 0x43],
    [0x4a, 0xa8, 0xff],
    [0xff, 0x6f, 0xb5],
    [0xa9, 0x8b, 0xff],
    [0x3f, 0xce, 0x78],
    [0xe8, 0xd4, 0x4d],
];
fn hue(whose: Whose) -> [u8; 3] {
    HUES[usize::from(whose.at) % HUES.len()]
}

const PAPER: [u8; 3] = [0x11, 0x10, 0x15];
const RAIL: [u8; 3] = [0x33, 0x31, 0x3c];
const INK: [u8; 3] = [0xf4, 0xf1, 0xec];
const SOFT: [u8; 3] = [0xb4, 0xb0, 0xbd];
const CYAN: [u8; 3] = [0x2f, 0xc4, 0xd6];
const GREEN: [u8; 3] = [0x3f, 0xce, 0x78];
const AMBER: [u8; 3] = [0xff, 0xa9, 0x2e];
const RED: [u8; 3] = [0xff, 0x5d, 0x55];

pub(crate) struct Pen {
    sheet: RenderedFrame,
}
struct Sketch<'a> {
    sheet: &'a [u8],
    pixels: Vec<u8>,
    /// The style that is drawn in; without one it is the look from before there were any.
    look: Option<&'a Look>,
    /// Draws around what follows instead: everything in this colour, moved by so much.
    edge: Option<([u8; 3], i32, i32)>,
}
/// A picture of the style that goes with a value and its level.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Scene {
    pub kind: &'static str,
    pub level: u8,
    pub muted: bool,
}
impl Scene {
    pub fn of(reading: &Reading, look: &Look) -> Option<Self> {
        let (kind, level) = match *reading {
            Reading::Percent(Word::Volume | Word::Muted, level) => ("volume", level),
            Reading::Percent(Word::Brightness, level) => ("brightness", level),
            Reading::Percent(_, level) => ("usage", level),
            Reading::Degrees(_, degrees) => ("temperature", degrees),
            Reading::Limit(.., limit) => ("quota", limit.map(|limit| limit.left)),
            Reading::Disk(disk) => ("quota", disk.map(|disk| disk.free_percent)),
            Reading::Resets(.., usage) => {
                let of = |limit: Option<Limit>| limit.and_then(|limit| limit.resets);
                let left =
                    |reset: Reset, whole: u32| (reset.0.saturating_mul(100) / whole).min(100) as u8;
                let session = usage.and_then(|usage| of(usage.session));
                let week = usage.and_then(|usage| of(usage.week));
                let session = session.map(|reset| left(reset, 5 * 60));
                (
                    "reset",
                    session.or(week.map(|reset| left(reset, 7 * 24 * 60))),
                )
            }
            _ => return None,
        };
        look.words.contains_key(kind).then(|| Self {
            kind,
            level: level.unwrap_or(0).min(100),
            muted: matches!(reading, Reading::Percent(Word::Muted, _)),
        })
    }
    /// The number of its picture on the sheets, which have one for every five percent.
    pub fn step(self) -> u32 {
        (u32::from(self.level) + 2) / 5
    }
}
/// The sheet that is behind a reading on the dial.
pub(crate) fn ground(reading: &Reading, look: &Look) -> &'static str {
    match (Scene::of(reading, look).map(|scene| scene.kind), reading) {
        (Some("volume"), _) => "back-volume",
        (Some("brightness"), _) => "back-brightness",
        (Some("temperature"), _) => "back-temperature",
        (Some("usage"), _) => "back-usage",
        (Some("quota"), _) => "back-quota",
        (Some(_), _) => "back-reset",
        (None, reading) => match reading {
            Reading::Percent(..)
            | Reading::Degrees(..)
            | Reading::Traffic(..)
            | Reading::Agent(..)
            | Reading::Limit(..)
            | Reading::Disk(_) => "gauge",
            _ => "open",
        },
    }
}
/// The figure behind the values of an account.
fn figure(reading: &Reading) -> Option<&'static str> {
    let (Reading::Agent(name, _)
    | Reading::Usage(name, ..)
    | Reading::Resets(name, ..)
    | Reading::Limit(name, ..)
    | Reading::Compare(name, ..)) = reading
    else {
        return None;
    };
    Some(match service_of(*name) {
        Service::Claude => "claude",
        Service::Codex => "codex",
        Service::Antigravity => "antigravity",
    })
}
/// A part of the sheet: left, top, width, height.
type Cut = (u32, u32, u32, u32);

impl Pen {
    pub fn new() -> Option<Self> {
        Self::speaking(hub_lang::current())
    }
    fn speaking(language: &str) -> Option<Self> {
        let (w, h) = SHEET;
        let target = DisplayTarget::new(w, h, ColorFormat::Rgba8, ByteOrder::LittleEndian).ok()?;
        let sheet = decode_png(glyphs(language)).ok()?;
        let sheet = render(&sheet, &target, FitMode::CenterCrop, [0; 3]);
        Some(Self { sheet })
    }

    pub fn draw(&self, reading: &Reading) -> Option<SourceImage> {
        let paper = PAPER.repeat((SIDE * SIDE) as usize);
        let pixels = self.write(reading, None, paper);
        SourceImage::from_rgb888(SIDE, SIDE, &pixels).ok()
    }

    /// Only the figure, the number and the words, with four bytes for each pixel: the background of
    /// the style shows through and can move behind them.
    pub fn words(&self, reading: &Reading, skin: &Skin, skins: &Skins) -> Option<Vec<u8>> {
        let figure = figure(reading).and_then(|name| skins.sheet(&format!("mark-{name}")));
        let on = |paper: u8| {
            let mut whole = [paper, paper, paper, 255].repeat((SIDE * SIDE) as usize);
            if let Some(figure) = &figure {
                figure.over(0, &mut whole);
            }
            let ground = whole.as_chunks::<4>().0.iter();
            let ground = ground.flat_map(|p| [p[0], p[1], p[2]]).collect();
            self.write(reading, Some(&skin.look), ground)
        };
        // What is the same on black and on white hides everything behind it.
        let (black, white) = (on(0), on(255));
        let both = black
            .as_chunks::<3>()
            .0
            .iter()
            .zip(white.as_chunks::<3>().0);
        let pixel = |(black, white): (&[u8; 3], &[u8; 3])| {
            let through = (0..3).map(|i| white[i].saturating_sub(black[i])).max();
            let alpha = 255 - through.unwrap_or(0);
            let full = |n: u8| (u32::from(n) * 255 / u32::from(alpha).max(1)).min(255) as u8;
            [full(black[0]), full(black[1]), full(black[2]), alpha]
        };
        Some(both.flat_map(pixel).collect())
    }

    /// Everything that the dial shows of a reading, over what is there.
    fn write(&self, reading: &Reading, look: Option<&Look>, pixels: Vec<u8>) -> Vec<u8> {
        let mut sketch = Sketch {
            sheet: self.sheet.bytes(),
            pixels,
            look,
            edge: None,
        };
        if let Some(words) = look.and_then(|look| {
            let scene = Scene::of(reading, look)?;
            // Without a sound everything is where it is at the very bottom.
            let step = if scene.muted { 0 } else { scene.step() };
            let mut words = *look.words.get(scene.kind)?.get(step as usize)?;
            if scene.kind != "volume" && words.label.x > 150.0 {
                // Beside the number there is no room for more than two letters.
                (words.number.x, words.number.y) = (120.0, 176.0);
                words.label = Spot {
                    x: 120.0,
                    y: 198.0,
                    most: 120.0,
                    size: 17.0,
                    ..words.label
                };
            }
            Some(words)
        }) {
            sketch.scene(reading, words.number, words.label);
            return sketch.pixels;
        }
        match *reading {
            Reading::Clock(now) => {
                let day = Word::Sunday as u32 + u32::from(now.weekday % 7);
                sketch.word(day, 42, SOFT);
                let time = format!("{:02}:{:02}", now.hour, now.minute);
                sketch.text(&time, LARGE, 120, 72, INK);
                let date = format!("{}/{}", now.month, now.day);
                sketch.text(&date, SMALL, 120, 166, SOFT);
            }
            Reading::Percent(word, level) => {
                let color = if word == Word::Muted { RED } else { CYAN };
                sketch.gauge(word, level, "%", color);
            }
            Reading::Degrees(word, degrees) => sketch.gauge(word, degrees, "°", heat(degrees)),
            Reading::Traffic(up, speed) => {
                sketch.ring(0, CYAN);
                let text = speed.map_or("--".into(), Speed::text);
                sketch.text(&text, LARGE, 120, 66, if up { AMBER } else { CYAN });
                sketch.word(traffic_word(up, speed) as u32, 164, SOFT);
            }
            Reading::Agent(name, agent) => {
                let (word, color) = doing(agent);
                sketch.ring(100, color);
                sketch.wide_word(word as u32, 168, 88, color);
                sketch.word(name as u32, 172, SOFT);
                if let Some(count) = several(agent) {
                    sketch.counted(count, 44, SOFT);
                }
            }
            Reading::Weather(Report::Known(weather)) => {
                let (word, color) = sky(weather.sky);
                sketch.wide_word(word as u32, 120, 26, color);
                sketch.text(&format!("{}°", weather.now), LARGE, 126, 74, INK);
                sketch.text(&range(weather), SMALL, 120, 172, SOFT);
            }
            Reading::Weather(report) => {
                let word = match report {
                    Report::NoPlace => Word::NoPlace,
                    _ => Word::Weather,
                };
                sketch.text("--", LARGE, 120, 66, INK);
                sketch.word(word as u32, 164, SOFT);
            }
            Reading::Calling(name, count) => {
                sketch.disc(AMBER);
                sketch.wide_word(Word::Waiting as u32, 168, 88, PAPER);
                sketch.word(name as u32, 172, PAPER);
                if count > 1 {
                    sketch.counted(count, 44, PAPER);
                }
            }
            Reading::Limit(name, whose, weekly, limit) => {
                let percent = limit.map(|limit| limit.left);
                let (ink, color) = left(percent);
                sketch.ring(percent.unwrap_or(0), color);
                sketch.owner(name, whose, 34);
                let text = percent.map_or("--".into(), |n| format!("{n}%"));
                sketch.text(&text, LARGE, 120, 60, ink);
                sketch.word(left_word(weekly) as u32, 146, INK);
                sketch.resets(limit.and_then(|limit| limit.resets), 186);
            }
            Reading::Resets(name, whose, usage) => {
                sketch.owner(name, whose, 28);
                for ((word, limit, _), y) in both(usage).into_iter().zip([70, 122]) {
                    sketch.at_left(word as u32, 26, y + 9, SOFT);
                    let from = 26 + sketch.word_cut(word as u32).2 + 8;
                    sketch.between(&reset_text(limit), 1.25, (from, 214), y, INK);
                }
                sketch.word(Word::Resets as u32, 178, SOFT);
            }
            Reading::Compare(name, weekly, all) => {
                sketch.word(name as u32, 18, SOFT);
                let count = all.iter().flatten().count();
                let (step, by) = if count > 2 { (42, 1.0) } else { (60, 1.25) };
                if count == 0 {
                    sketch.text("--", LARGE, 120, 66, INK);
                }
                for (at, (whose, limit)) in all.into_iter().flatten().enumerate() {
                    let y = 54 + at as u32 * step;
                    let percent = limit.map(|limit| limit.left);
                    let (ink, color) = left(percent);
                    sketch.label(whose.name.text(), 27, (26, 0.0), y + 6, 104, hue(whose));
                    let text = percent.map_or("--".into(), |n| format!("{n}%"));
                    sketch.sized(&text, by, (214, 1.0), y + 3, ink);
                    if count < 3 {
                        sketch.bar_at((26, 188), (y + 53, 8), percent.unwrap_or(0), color);
                    }
                }
                sketch.word(left_word(weekly) as u32, 184, SOFT);
            }
            Reading::Usage(name, whose, usage) => {
                sketch.owner(name, whose, 18);
                for (word, limit, y) in both(usage) {
                    let percent = limit.map(|limit| limit.left);
                    let (ink, color) = left(percent);
                    sketch.at_left(word as u32, 26, y + 12, SOFT);
                    let text = percent.map_or("--".into(), |n| format!("{n}%"));
                    sketch.sized(&text, 1.25, (214, 1.0), y + 3, ink);
                    sketch.bar_at((26, 188), (y + 53, 8), percent.unwrap_or(0), color);
                }
                let session = usage.and_then(|usage| usage.session);
                sketch.resets(session.and_then(|limit| limit.resets), 178);
            }
            Reading::Disk(disk) => {
                let (ink, color) = left(disk.map(|disk| disk.free_percent));
                sketch.ring(disk.map_or(0, |disk| disk.free_percent), color);
                let text = disk.map_or("--".into(), |disk| disk.free_gb.to_string());
                sketch.text(&text, LARGE, 120, 66, ink);
                sketch.word(Word::DiskFree as u32, 164, SOFT);
            }
            Reading::Date(now) => {
                let day = Word::Sunday as u32 + u32::from(now.weekday % 7);
                let date = format!("{}/{}", now.month, now.day);
                sketch.text(&date, LARGE, 120, 58, INK);
                sketch.word(day, 160, SOFT);
            }
            Reading::Page(number, count) => {
                sketch.text(&format!("{number}/{count}"), LARGE, 120, 66, INK);
                sketch.word(Word::PageNumber as u32, 164, SOFT);
            }
            Reading::Temperatures(cpu, gpu) => {
                for (word, degrees, top) in [(Word::Cpu, cpu, 24), (Word::Gpu, gpu, 122)] {
                    let text = degrees.map_or("--".into(), |n| format!("{n}°"));
                    sketch.at_left(word as u32, 34, top + 30, SOFT);
                    // Three large digits would run over the round edge.
                    let (size, top) = match degrees {
                        Some(100..) => (SMALL, top + 28),
                        _ => (LARGE, top),
                    };
                    sketch.text(&text, size, 156, top, heat(degrees));
                }
            }
        }
        sketch.pixels
    }

    /// The same for a key, which is square and much smaller: larger words, and a bar for the ring.
    pub fn draw_key(&self, reading: &Reading, skins: &Skins) -> Option<SourceImage> {
        let skin = skins.now();
        let mut ground = [PAPER[0], PAPER[1], PAPER[2], 255].repeat((SIDE * SIDE) as usize);
        let figure = figure(reading).map(|name| format!("key-{name}"));
        for name in (skin.iter()).flat_map(|_| [Some("key".to_owned()), figure.clone()]) {
            if let Some(sheet) = name.and_then(|name| skins.sheet(&name)) {
                sheet.over(0, &mut ground);
            }
        }
        let ground = ground.as_chunks::<4>().0.iter();
        let mut sketch = Sketch {
            sheet: self.sheet.bytes(),
            pixels: ground.flat_map(|p| [p[0], p[1], p[2]]).collect(),
            look: skin.as_ref().map(|skin| &*skin.look),
            edge: None,
        };
        let mut value = |word: Word, text: String, level: Option<u8>, ink, color| {
            sketch.large_word(word as u32, 14, SOFT);
            sketch.text(&text, LARGE, 120, 82, ink);
            if let Some(level) = level {
                sketch.bar(level, color);
            }
        };
        let known = |n: Option<u8>, unit| n.map_or("--".into(), |n| format!("{n}{unit}"));
        match *reading {
            Reading::Clock(now) => {
                let time = format!("{:02}:{:02}", now.hour, now.minute);
                let day = Word::Sunday as u32 + u32::from(now.weekday % 7);
                sketch.large_word(day, 14, SOFT);
                sketch.text(&time, LARGE, 120, 74, INK);
                let date = format!("{}/{}", now.month, now.day);
                sketch.large_text(&date, 176, SOFT);
            }
            Reading::Percent(word, level) => {
                let color = if word == Word::Muted { RED } else { CYAN };
                value(
                    word,
                    known(level, "%"),
                    Some(level.unwrap_or(0)),
                    INK,
                    color,
                );
            }
            Reading::Degrees(word, degrees) => {
                let color = heat(degrees);
                value(
                    word,
                    known(degrees, "°"),
                    Some(degrees.unwrap_or(0)),
                    INK,
                    color,
                );
            }
            Reading::Traffic(up, speed) => {
                let text = speed.map_or("--".into(), Speed::text);
                let color = if up { AMBER } else { CYAN };
                value(traffic_word(up, speed), text, None, color, color);
            }
            Reading::Agent(name, agent) => {
                let (word, color) = doing(agent);
                sketch.large_word(name as u32, 14, SOFT);
                sketch.wide_word(word as u32, 204, 92, color);
                match several(agent) {
                    Some(count) => sketch.counted(count, 178, SOFT),
                    None => sketch.bar(100, color),
                }
            }
            Reading::Weather(Report::Known(weather)) => {
                let (word, color) = sky(weather.sky);
                sketch.large_word(word as u32, 14, color);
                sketch.text(&format!("{}°", weather.now), LARGE, 126, 74, INK);
                sketch.large_text(&range(weather), 176, SOFT);
            }
            Reading::Weather(report) => {
                let word = match report {
                    Report::NoPlace => Word::NoPlace,
                    _ => Word::Weather,
                };
                value(word, "--".into(), None, INK, INK);
            }
            Reading::Calling(name, count) => {
                let amber = sketch.tone(AMBER);
                sketch.pixels = amber.repeat((SIDE * SIDE) as usize);
                sketch.large_word(name as u32, 14, PAPER);
                sketch.wide_word(Word::Waiting as u32, 204, 92, PAPER);
                if count > 1 {
                    sketch.counted(count, 178, PAPER);
                }
            }
            Reading::Limit(name, whose, weekly, limit) => {
                let percent = limit.map(|limit| limit.left);
                let (ink, color) = left(percent);
                match whose {
                    Some(whose) => {
                        sketch.strip(whose);
                        sketch.label(whose.name.text(), 42, (120, 0.5), 10, 212, SOFT);
                    }
                    None => sketch.large_word(name as u32, 4, SOFT),
                }
                sketch.text(&known(percent, "%"), LARGE, 120, 58, ink);
                sketch.enlarge(sketch.word_cut(left_word(weekly) as u32), 1.5, 140, INK);
                sketch.bar_at((24, SIDE - 48), (204, 16), percent.unwrap_or(0), color);
            }
            Reading::Resets(name, whose, usage) => {
                sketch.titled(name, whose, Word::Resets, 6);
                for ((word, limit, _), y) in both(usage).into_iter().zip([82, 154]) {
                    sketch.word_at(word as u32, 1.2, 14, y + 8, SOFT);
                    let wide = sketch.word_cut(word as u32).2 as f32 * 1.2;
                    sketch.between(&reset_text(limit), 1.4, (14 + wide as u32 + 8, 228), y, INK);
                }
            }
            Reading::Compare(name, weekly, all) => {
                let what = if weekly { Word::Week } else { Word::Session };
                sketch.titled(name, None, what, 6);
                let count = all.iter().flatten().count();
                if count == 0 {
                    sketch.text("--", LARGE, 120, 82, INK);
                }
                let (first, step, by) = if count > 2 {
                    (62, 58, 1.2)
                } else {
                    (66, 80, 1.45)
                };
                for (at, (whose, limit)) in all.into_iter().flatten().enumerate() {
                    let y = first + at as u32 * step;
                    let percent = limit.map(|limit| limit.left);
                    let (ink, color) = left(percent);
                    let size = if count > 2 { 32 } else { 38 };
                    sketch.label(whose.name.text(), size, (14, 0.0), y + 4, 118, hue(whose));
                    sketch.sized(&known(percent, "%"), by, (228, 1.0), y, ink);
                    let bar = if count > 2 { (y + 47, 6) } else { (y + 60, 10) };
                    sketch.bar_at((14, 212), bar, percent.unwrap_or(0), color);
                }
            }
            Reading::Usage(name, whose, usage) => {
                sketch.titled(name, whose, Word::Left, 6);
                for (word, limit, y) in [(66, 0), (146, 1)].map(|(y, at)| {
                    let (word, limit, _) = both(usage)[at];
                    (word, limit, y)
                }) {
                    let percent = limit.map(|limit| limit.left);
                    let (ink, color) = left(percent);
                    sketch.word_at(word as u32, 1.35, 14, y + 6, SOFT);
                    sketch.sized(&known(percent, "%"), 1.45, (228, 1.0), y, ink);
                    sketch.bar_at((14, 212), (y + 60, 10), percent.unwrap_or(0), color);
                }
            }
            Reading::Disk(disk) => {
                let (ink, color) = left(disk.map(|disk| disk.free_percent));
                let text = disk.map_or("--".into(), |disk| disk.free_gb.to_string());
                let percent = disk.map_or(0, |disk| disk.free_percent);
                value(Word::DiskFree, text, Some(percent), ink, color);
            }
            Reading::Date(now) => {
                let day = Word::Sunday as u32 + u32::from(now.weekday % 7);
                sketch.text(&format!("{}/{}", now.month, now.day), LARGE, 120, 52, INK);
                sketch.large_word(day, 162, SOFT);
            }
            Reading::Page(number, count) => {
                let text = format!("{number}/{count}");
                value(Word::PageNumber, text, None, INK, INK);
            }
            Reading::Temperatures(..) => return None,
        }
        SourceImage::from_rgb888(SIDE, SIDE, &sketch.pixels).ok()
    }

    /// Draws a countdown tile (`MM:SS`) matching the dark-gradient icon aesthetic of the key deck.
    pub fn draw_timer_tile(&self, mmss: &str, phase: &str, alerting: bool) -> Option<SourceImage> {
        let (top_rgb, bot_rgb, accent, status_text) = if alerting || phase == "flashing" {
            ([168u8, 31, 44], [24u8, 10, 14], [255u8, 93, 85], "時間到")
        } else if phase == "paused" {
            ([58u8, 60, 69], [15u8, 14, 19], [255u8, 169, 46], "已暫停")
        } else {
            let status = if phase == "counting" {
                "計時中"
            } else {
                "倒數中"
            };
            ([85u8, 54, 18], [15u8, 14, 19], [255u8, 176, 87], status)
        };
        let mut pixels = vec![0u8; (SIDE * SIDE * 3) as usize];
        for y in 0..SIDE {
            let t = y as f32 / (SIDE - 1) as f32;
            let row = [
                (top_rgb[0] as f32 * (1.0 - t) + bot_rgb[0] as f32 * t).round() as u8,
                (top_rgb[1] as f32 * (1.0 - t) + bot_rgb[1] as f32 * t).round() as u8,
                (top_rgb[2] as f32 * (1.0 - t) + bot_rgb[2] as f32 * t).round() as u8,
            ];
            for x in 0..SIDE {
                let at = ((y * SIDE + x) * 3) as usize;
                pixels[at..at + 3].copy_from_slice(&row);
            }
        }
        let mut sketch = Sketch {
            sheet: self.sheet.bytes(),
            pixels,
            look: None,
            edge: None,
        };
        // Subtle perimeter border matching the active accent tone.
        let edge = if alerting || phase == "flashing" {
            10u32
        } else {
            5u32
        };
        for y in 0..SIDE {
            for x in 0..SIDE {
                if x < edge || y < edge || x + edge >= SIDE || y + edge >= SIDE {
                    let at = ((y * SIDE + x) * 3) as usize;
                    sketch.pixels[at..at + 3].copy_from_slice(&accent);
                }
            }
        }
        // Small status indicator at the top center (amber/red dot or pause bars).
        if phase == "paused" {
            for y in 26..50 {
                for x in (104..114).chain(126..136) {
                    let at = ((y * SIDE + x) * 3) as usize;
                    sketch.pixels[at..at + 3].copy_from_slice(&accent);
                }
            }
        } else {
            for y in 24..52 {
                for x in 106..134 {
                    let dx = x as f32 - 120.0;
                    let dy = y as f32 - 38.0;
                    if dx * dx + dy * dy <= 10.0 * 10.0 {
                        let at = ((y * SIDE + x) * 3) as usize;
                        sketch.pixels[at..at + 3].copy_from_slice(&accent);
                    }
                }
            }
        }
        sketch.text(mmss, LARGE, 120, 68, INK);
        // Convert to RGBA8 briefly to stamp the crisp Traditional Chinese status label below.
        let mut rgba = vec![255u8; (SIDE * SIDE * 4) as usize];
        for i in 0..(SIDE * SIDE) as usize {
            rgba[i * 4] = sketch.pixels[i * 3];
            rgba[i * 4 + 1] = sketch.pixels[i * 3 + 1];
            rgba[i * 4 + 2] = sketch.pixels[i * 3 + 2];
        }
        hub_win32::text::draw_text_rgba(
            &mut rgba,
            SIDE,
            SIDE,
            hub_lang::tr(status_text),
            34,
            true,
            [244, 241, 236],
            (16, 174, 224, 224),
            true,
        );
        SourceImage::from_rgba8(SIDE, SIDE, rgba).ok()
    }
}

fn left_word(weekly: bool) -> Word {
    if weekly {
        Word::WeekLeft
    } else {
        Word::SessionLeft
    }
}
fn reset_text(limit: Option<Limit>) -> String {
    let resets = limit.and_then(|limit| limit.resets);
    resets.map_or("--".into(), Reset::text)
}
/// The rows of a picture with both limits, and where they are on the dial.
fn both(usage: Option<Usage>) -> [(Word, Option<Limit>, u32); 2] {
    [
        (Word::Session, usage.and_then(|usage| usage.session), 54),
        (Word::Week, usage.and_then(|usage| usage.week), 114),
    ]
}

/// The lowest and the highest temperature of the day.
fn range(weather: Weather) -> String {
    format!("{}/{}°", weather.low, weather.high)
}

/// For a processor or graphics card: fine, warm, hot.
fn heat(degrees: Option<u8>) -> [u8; 3] {
    match degrees {
        Some(90..) => RED,
        Some(80..) => AMBER,
        Some(_) => GREEN,
        None => SOFT,
    }
}

impl Sketch<'_> {
    /// What a colour is in the style that is in use.
    fn tone(&self, color: [u8; 3]) -> [u8; 3] {
        let Some(look) = self.look else {
            return color;
        };
        match color {
            INK => look.ink,
            SOFT => look.soft,
            RAIL => look.track,
            CYAN => look.tones.cyan,
            GREEN => look.tones.green,
            AMBER => look.tones.amber,
            RED => look.tones.red,
            // On a disc of one of these colours.
            PAPER if look.light => [255; 3],
            // Of an account. They are made for a dark ground.
            _ if look.light && HUES.contains(&color) => color.map(|n| n / 2),
            _ => color,
        }
    }
    fn dot(&mut self, x: u32, y: u32, color: [u8; 3], strength: f32) {
        let (x, y, color) = match self.edge {
            Some((edge, dx, dy)) => (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy), edge),
            None => (x, y, self.tone(color)),
        };
        if x >= SIDE || y >= SIDE {
            return;
        }
        let at = ((y * SIDE + x) * 3) as usize;
        for (old, new) in self.pixels[at..at + 3].iter_mut().zip(color) {
            let mixed = f32::from(*old) + (f32::from(new) - f32::from(*old)) * strength;
            *old = mixed.round() as u8;
        }
    }
    fn ink(&self, x: u32, y: u32) -> u8 {
        self.sheet[((y * SHEET.0 + x) * 4) as usize]
    }
    /// The columns of a part that have anything on them.
    fn trim(&self, (left, top, width, height): Cut) -> Cut {
        let used = |x: &u32| (top..top + height).any(|y| self.ink(*x, y) > 40);
        let mut columns = left..left + width;
        let first = columns.find(used).unwrap_or(left);
        let last = columns.rfind(used).unwrap_or(first);
        (first, top, last + 1 - first, height)
    }
    fn stamp(&mut self, (left, top, width, height): Cut, x: u32, y: u32, color: [u8; 3]) {
        for row in 0..height {
            for column in 0..width {
                let ink = f32::from(self.ink(left + column, top + row)) / 255.0;
                self.dot(x + column, y + row, color, ink);
            }
        }
    }
    /// Digits have the same width, so that a number does not jump while it changes.
    fn text(&mut self, text: &str, size: (u32, u32), middle: u32, y: u32, color: [u8; 3]) {
        let top = if size == LARGE { 0 } else { LARGE.1 };
        let digit = size.0 * 3 / 4;
        let signs: Vec<_> = text
            .chars()
            .map(|c| {
                let Some(at) = SIGNS.iter().position(|sign| *sign == c) else {
                    return (None, digit);
                };
                let cell = (at as u32 * size.0, top, size.0, size.1);
                if at < 10 {
                    let edge = (size.0 - digit) / 2;
                    return (Some((cell.0 + edge, top, digit, size.1)), digit);
                }
                let cut = self.trim(cell);
                (Some(cut), cut.2 + size.0 / 8)
            })
            .collect();
        let whole: u32 = signs.iter().map(|(_, width)| width).sum();
        let mut x = middle.saturating_sub(whole / 2);
        for (cut, width) in signs {
            match cut {
                Some(cut) => self.stamp(cut, x + (width - cut.2) / 2, y, color),
                // Not known.
                None => {
                    for row in 0..size.1 / 14 {
                        for column in 0..width * 2 / 3 {
                            self.dot(x + width / 6 + column, y + size.1 / 2 + row, SOFT, 1.0);
                        }
                    }
                }
            }
            x += width;
        }
    }
    fn word_cut(&self, word: u32) -> Cut {
        let top = LARGE.1 + SMALL.1;
        let cell = (word % 4 * WORD.0, top + word / 4 * WORD.1, WORD.0, WORD.1);
        self.trim(cell)
    }
    fn word(&mut self, word: u32, y: u32, color: [u8; 3]) {
        let cut = self.word_cut(word);
        // Long words are made smaller, so that they stay inside the ring of the round screen.
        const MOST: u32 = 150;
        if cut.2 > MOST {
            return self.enlarge(cut, MOST as f32 / cut.2 as f32, y + 2, color);
        }
        self.stamp(cut, SIDE / 2 - cut.2 / 2, y, color);
    }
    /// A part of the sheet, enlarged and in the middle.
    fn enlarge(&mut self, cut: Cut, by: f32, y: u32, color: [u8; 3]) {
        let by = by.min((SIDE - 36) as f32 / cut.2 as f32);
        let x = SIDE / 2 - (cut.2 as f32 * by) as u32 / 2;
        self.enlarge_at(cut, by, (x, y), color);
    }
    fn enlarge_at(&mut self, cut: Cut, by: f32, at: (u32, u32), color: [u8; 3]) {
        let (left, top, width, height) = cut;
        let sheet = self.sheet;
        let ink = |x, y| sheet[(((top + y) * SHEET.0 + left + x) * 4) as usize];
        self.blow_up(ink, (width, height), by, at, color);
    }
    /// Draws something of this size larger or smaller, smoothly.
    fn blow_up(
        &mut self,
        ink: impl Fn(u32, u32) -> u8,
        (width, height): (u32, u32),
        by: f32,
        (x, y): (u32, u32),
        color: [u8; 3],
    ) {
        let (w, h) = ((width as f32 * by) as u32, (height as f32 * by) as u32);
        for row in 0..h {
            for column in 0..w {
                let place = |at: u32, size: u32| {
                    let at = ((at as f32 + 0.5) / by - 0.5).clamp(0.0, (size - 1) as f32);
                    (at as u32, (at as u32 + 1).min(size - 1), at.fract())
                };
                let (x0, x1, right) = place(column, width);
                let (y0, y1, down) = place(row, height);
                let ink = |x, y| f32::from(ink(x, y)) / 255.0;
                let mix = |a: f32, b: f32, part: f32| a + (b - a) * part;
                let strength = mix(
                    mix(ink(x0, y0), ink(x1, y0), right),
                    mix(ink(x0, y1), ink(x1, y1), right),
                    down,
                );
                self.dot(x + column, y + row, color, strength);
            }
        }
    }
    fn large_word(&mut self, word: u32, y: u32, color: [u8; 3]) {
        self.enlarge(self.word_cut(word), 1.8, y, color);
    }
    /// As wide as this, or as high as a word can well be.
    fn wide_word(&mut self, word: u32, width: u32, y: u32, color: [u8; 3]) {
        let cut = self.word_cut(word);
        self.enlarge(cut, (width as f32 / cut.2 as f32).min(2.2), y, color);
    }
    /// For example `3 個對話`.
    fn counted(&mut self, count: u8, y: u32, color: [u8; 3]) {
        let cut = self.word_cut(Word::Sessions as u32);
        let digits = count.to_string();
        let width = digits.len() as u32 * SMALL.0 * 3 / 4;
        let left = SIDE / 2 - (width + 8 + cut.2) / 2;
        self.text(&digits, SMALL, left + width / 2, y, color);
        self.stamp(cut, left + width + 8, y + 1, color);
    }
    /// Digits as large as such a word.
    fn large_text(&mut self, text: &str, y: u32, color: [u8; 3]) {
        self.sized(text, 1.5, (120, 0.5), y, color);
    }
    /// Small digits in another size. `place`: a column, and which part of the text is left of it.
    fn sized(&mut self, text: &str, by: f32, place: (u32, f32), y: u32, color: [u8; 3]) {
        let (line, first, width) = self.written(text);
        let ink = |x: u32, y: u32| line.pixels[((y * SIDE + x) * 3) as usize];
        let left = place.0 as f32 - width as f32 * by * place.1;
        let at = (left.max(0.0) as u32, y);
        self.blow_up(|x, y| ink(first + x, y), (width, SMALL.1), by, at, color);
    }
    /// At the right end of the room, and only as large as fits in it.
    fn between(&mut self, text: &str, by: f32, room: (u32, u32), y: u32, color: [u8; 3]) {
        let fits = by.min((room.1 - room.0) as f32 / self.written(text).2 as f32);
        let down = (SMALL.1 as f32 * (by - fits) / 2.0) as u32;
        self.sized(text, fits, (room.1, 1.0), y + down, color);
    }
    /// The text in the usual small size on a sheet of its own, where it begins there and its width.
    fn written(&self, text: &str) -> (Self, u32, u32) {
        let mut line = Sketch {
            sheet: self.sheet,
            pixels: vec![0; (SIDE * SIDE * 3) as usize],
            look: None,
            edge: None,
        };
        line.text(text, SMALL, 120, 0, [255; 3]);
        let ink = |x: u32, y: u32| line.pixels[((y * SIDE + x) * 3) as usize];
        let used = |x: &u32| (0..SMALL.1).any(|y| ink(*x, y) > 40);
        let first = (0..SIDE).find(used).unwrap_or(0);
        let width = (first..SIDE).rfind(used).unwrap_or(first) + 1 - first;
        (line, first, width)
    }
    fn word_at(&mut self, word: u32, by: f32, x: u32, y: u32, color: [u8; 3]) {
        self.enlarge_at(self.word_cut(word), by, (x, y), color);
    }
    /// For example `Claude 剩餘`, as wide as a key has room for. One of several accounts has its
    /// own name and colour there.
    fn titled(&mut self, name: Word, whose: Option<Whose>, what: Word, y: u32) {
        if let Some(whose) = whose {
            self.strip(whose);
            let what = self.word_cut(what as u32);
            let by = (90.0 / what.2 as f32).min(1.25);
            let (after, room) = ((what.2 as f32 * by) as u32, SIDE - 28);
            let text = whose.name.text();
            let wide = self.label_width(text, 36, room - after - 8);
            let x = SIDE / 2 - (wide + 8 + after) / 2;
            self.label(text, 36, (x, 0.0), y + 7, room - after - 8, SOFT);
            self.enlarge_at(what, by, (x + wide + 8, y + 7), SOFT);
            return;
        }
        let (name, left) = (self.word_cut(name as u32), self.word_cut(what as u32));
        let width = name.2 + 8 + left.2;
        let by = ((SIDE - 36) as f32 / width as f32).min(1.5);
        let x = SIDE / 2 - (width as f32 * by) as u32 / 2;
        self.enlarge_at(name, by, (x, y), SOFT);
        let x = x + ((name.2 + 8) as f32 * by) as u32;
        self.enlarge_at(left, by, (x, y), SOFT);
    }
    /// At the upper edge of a key, in the colour of the account.
    fn strip(&mut self, whose: Whose) {
        for y in 0..10 {
            for x in 8..SIDE - 8 {
                self.dot(x, y, hue(whose), 1.0);
            }
        }
    }
    /// The service on the round screen, or the one of its accounts.
    fn owner(&mut self, name: Word, whose: Option<Whose>, y: u32) {
        match whose {
            Some(whose) => self.label(whose.name.text(), 27, (120, 0.5), y, 108, hue(whose)),
            None => self.word(name as u32, y, SOFT),
        }
    }
    fn label_width(&self, text: &str, size: i32, most: u32) -> u32 {
        let wide = hub_win32::text::measure_text_width(text, size, true) + 2;
        u32::try_from(wide).unwrap_or(0).min(most)
    }
    /// A text of the user, which the sheet cannot have. `place` as in [`Sketch::sized`]; what is
    /// longer than `most` ends with dots.
    fn label(
        &mut self,
        text: &str,
        size: i32,
        place: (u32, f32),
        y: u32,
        most: u32,
        color: [u8; 3],
    ) {
        let wide = self.label_width(text, size, most);
        let left = (place.0 as f32 - wide as f32 * place.1).max(0.0) as i32;
        let mut ink = [0, 0, 0, 255].repeat((SIDE * SIDE) as usize);
        let rect = (left, y as i32, left + wide as i32, y as i32 + size * 5 / 4);
        let white = [255; 3];
        hub_win32::text::draw_text_rgba(&mut ink, SIDE, SIDE, text, size, true, white, rect, false);
        for (at, pixel) in ink.chunks(4).enumerate().filter(|(_, pixel)| pixel[1] > 0) {
            let at = at as u32;
            self.dot(at % SIDE, at / SIDE, color, f32::from(pixel[1]) / 255.0);
        }
    }
    /// The number and the words of a reading where its scene has room for them.
    fn scene(&mut self, reading: &Reading, mut number: Spot, mut label: Spot) {
        let known = |n: Option<u8>, unit| n.map_or("--".into(), |n| format!("{n}{unit}"));
        let (text, word) = match *reading {
            Reading::Percent(word, level) => (known(level, "%"), word),
            Reading::Degrees(word, degrees) => (known(degrees, "°"), word),
            Reading::Disk(disk) => (
                disk.map_or("--".into(), |disk| disk.free_gb.to_string()),
                Word::DiskFree,
            ),
            Reading::Limit(name, whose, weekly, limit) => {
                self.named(name, whose);
                if let Some(reset) = limit.and_then(|limit| limit.resets) {
                    // A third line, so the other two go up.
                    self.resets(Some(reset), 178);
                    (number.y, label.y) = (155.0, 175.0);
                    (number.size, label.size) = (number.size.min(38.0), 16.0);
                }
                let left = limit.map(|limit| limit.left);
                (known(left, "%"), left_word(weekly))
            }
            Reading::Resets(name, whose, usage) => {
                self.named(name, whose);
                // Both limits, one line for each.
                let x = number.x;
                for ((word, limit, _), y) in both(usage).into_iter().zip([169.0, 197.0]) {
                    let (text, cut) = (reset_text(limit), self.word_cut(word as u32));
                    let (wide, room) = (
                        self.written(&text).2 as f32,
                        150.0 - 2.0 * (x - 120.0).abs(),
                    );
                    let (large, small) = (0.92_f32, 0.72_f32);
                    let whole = wide * large + 8.0 + cut.2 as f32 * small;
                    let by = (room / whole).min(1.0);
                    let left = x - whole * by / 2.0;
                    self.on_line(
                        &text,
                        large * by,
                        left + (cut.2 as f32 * small + 8.0) * by,
                        y,
                        number.fill,
                    );
                    self.word_on_line(cut, small * by, left, y, label.fill);
                }
                return;
            }
            _ => return,
        };
        let begin = |spot: Spot, width: f32| match spot.anchor {
            Anchor::Start => spot.x,
            Anchor::Middle => spot.x - width / 2.0,
        };
        let wide = self.written(&text).2 as f32;
        let by = (number.size / 30.0).min(number.most / wide);
        self.on_line(&text, by, begin(number, wide * by), number.y, number.fill);
        let cut = self.word_cut(word as u32);
        let by = (label.size / 26.0).min(label.most / cut.2 as f32);
        self.word_on_line(
            cut,
            by,
            begin(label, cut.2 as f32 * by),
            label.y,
            label.fill,
        );
    }
    /// Small digits that stand on the line `y`.
    fn on_line(&mut self, text: &str, by: f32, x: f32, y: f32, color: [u8; 3]) {
        self.sized(
            text,
            by,
            (x.max(0.0) as u32, 0.0),
            (y - 32.0 * by) as u32,
            color,
        );
    }
    fn word_on_line(&mut self, cut: Cut, by: f32, x: f32, y: f32, color: [u8; 3]) {
        self.enlarge_at(cut, by, (x.max(0.0) as u32, (y - 23.0 * by) as u32), color);
    }
    /// Whose it is, above a scene. An edge keeps it readable on whatever is there.
    fn named(&mut self, name: Word, whose: Option<Whose>) {
        let light = self.look.is_some_and(|look| look.light);
        let edge = if light { [255; 3] } else { PAPER };
        for (x, y) in [
            (-2, 0),
            (2, 0),
            (0, -2),
            (0, 2),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ] {
            self.edge = Some((edge, x, y));
            self.owner(name, whose, 14);
        }
        self.edge = None;
        self.owner(name, whose, 14);
    }
    /// For example `3H07M 後重置`, between the two ends of the ring.
    fn resets(&mut self, reset: Option<Reset>, y: u32) {
        let Some(reset) = reset else { return };
        let text = reset.text();
        let cut = self.word_cut(Word::ToReset as u32);
        let width = self.written(&text).2 as f32;
        let (large, small) = ((74.0 / width).min(0.75), (52.0 / cut.2 as f32).min(0.8));
        let (wide, after) = (width * large, cut.2 as f32 * small);
        let left = 120.0 - (wide + 5.0 + after) / 2.0;
        // Both stand on the same line.
        let (down, lower) = (31.0 * large, 27.0 * small);
        self.sized(&text, large, (left as u32, 0.0), y, SOFT);
        let place = ((left + wide + 5.0) as u32, y + (down - lower) as u32);
        self.enlarge_at(cut, small, place, SOFT);
    }
    /// The whole round screen.
    fn disc(&mut self, color: [u8; 3]) {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let away = (x as f32 - 119.5).hypot(y as f32 - 119.5);
                self.dot(x, y, color, (117.0 - away).clamp(0.0, 1.0));
            }
        }
    }
    fn bar(&mut self, percent: u8, color: [u8; 3]) {
        self.bar_at((24, SIDE - 48), (200, 16), percent, color);
    }
    /// `across`: left and width, `down`: top and height.
    fn bar_at(&mut self, across: (u32, u32), down: (u32, u32), percent: u8, color: [u8; 3]) {
        let end = across.0 + across.1 * u32::from(percent.min(100)) / 100;
        let parts = self.look.map_or(0, |look| look.bar.segments);
        let gap = self.look.map_or(0.0, |look| look.bar.gap);
        for y in down.0..down.0 + down.1 {
            for x in across.0..across.0 + across.1 {
                if parts > 0 {
                    let part = across.1 as f32 / f32::from(parts);
                    if (x - across.0) as f32 % part >= part - gap {
                        continue;
                    }
                }
                self.dot(x, y, if x < end { color } else { RAIL }, 1.0);
            }
        }
    }
    fn at_left(&mut self, word: u32, x: u32, y: u32, color: [u8; 3]) {
        let cut = self.word_cut(word);
        self.stamp(cut, x, y, color);
    }
    fn gauge(&mut self, word: Word, level: Option<u8>, unit: &str, color: [u8; 3]) {
        self.ring(level.unwrap_or(0), color);
        let text = level.map_or("--".into(), |n| format!("{n}{unit}"));
        self.text(&text, LARGE, 120, 66, INK);
        self.word(word as u32, 164, SOFT);
    }
    /// Three quarters of a circle, open below, filled clockwise.
    fn ring(&mut self, percent: u8, color: [u8; 3]) {
        const USUAL: Ring = Ring {
            r: 106.0,
            width: 12.0,
            round: true,
            segments: 0,
            gap: 0.0,
        };
        let shape = self.look.map_or(USUAL, |look| look.ring);
        let (radius, half) = (shape.r, shape.width / 2.0);
        let point = |turn: f32| {
            let (sin, cos) = (turn - 135.0).to_radians().sin_cos();
            (radius * sin, -radius * cos)
        };
        let part_of = 270.0 / f32::from(shape.segments.max(1));
        let end = f32::from(percent.min(100)) * 2.7;
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (dx, dy) = (x as f32 - 119.5, y as f32 - 119.5);
                let away = dx.hypot(dy);
                if (away - radius).abs() > half + 1.0 {
                    continue;
                }
                // Degrees from where it begins, lower left.
                let turn = (dx.atan2(-dy).to_degrees() + 135.0).rem_euclid(360.0);
                let mut part = |to: f32, color| {
                    if !shape.round {
                        // Blunt ends, and gaps between the parts if it has any. In pixels along it.
                        let turn = if turn > 315.0 { turn - 360.0 } else { turn };
                        let mut inside = turn.min(to - turn);
                        if shape.segments > 0 {
                            let at = turn.rem_euclid(part_of);
                            inside = inside.min(at - shape.gap / 2.0);
                            inside = inside.min(part_of - shape.gap / 2.0 - at);
                        }
                        let along = inside.to_radians() * radius + 0.5;
                        let across = half + 0.5 - (away - radius).abs();
                        self.dot(x, y, color, along.min(across).clamp(0.0, 1.0));
                        return;
                    }
                    let near = |(px, py): (f32, f32)| (dx - px).hypot(dy - py);
                    let off = if turn <= to {
                        (away - radius).abs()
                    } else {
                        near(point(0.0)).min(near(point(to)))
                    };
                    let strength = (half + 0.5 - off).clamp(0.0, 1.0);
                    self.dot(x, y, color, strength);
                };
                part(270.0, RAIL);
                if percent > 0 {
                    part(end, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Nick;

    fn reader(level: Option<(u8, bool)>) -> Arc<VolumeReader> {
        Arc::new(Box::new(move || level))
    }

    /// To look at what was drawn.
    fn sample(kind: &str, language: &str, number: usize, frame: &RenderedFrame) {
        let Some(folder) = std::env::var_os("MASTERHUB_DIAL_SAMPLES") else {
            return;
        };
        let path = std::path::Path::new(&folder).join(format!("{kind}-{language}-{number:02}.png"));
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, SIDE, SIDE);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(frame.bytes()).unwrap();
    }

    fn nobody() -> Arc<Accounts> {
        let path = std::path::Path::new("not-there/profiles.json");
        Arc::new(Accounts::open(path, true, false))
    }
    fn nowhere() -> Arc<WeatherReader> {
        let nowhere = std::path::Path::new("nowhere/profiles.json");
        Arc::new(WeatherReader::open(nowhere, true, false))
    }

    #[test]
    fn every_value_has_a_picture_of_its_own_that_fits_the_round_screen() {
        let clock = |minute, weekday| {
            Reading::Clock(Clock {
                month: 12,
                day: 26,
                weekday,
                hour: 23,
                minute,
            })
        };
        let mut all = vec![clock(58, 6), clock(59, 6), clock(58, 0)];
        for level in [None, Some(0), Some(7), Some(45), Some(100)] {
            all.push(Reading::Percent(Word::Volume, level));
            all.push(Reading::Percent(Word::Muted, level));
            all.push(Reading::Degrees(Word::CpuTemperature, level));
            all.push(Reading::Temperatures(level, Some(88)));
        }
        all.extend(agents());
        let Reading::Clock(today) = clock(58, 6) else {
            unreachable!()
        };
        all.push(Reading::Date(today));
        for (language, _) in hub_lang::all() {
            let pen = Pen::speaking(language).unwrap();
            let mut seen = std::collections::HashSet::new();
            for reading in &all {
                let image = pen.draw(reading).unwrap();
                let target =
                    DisplayTarget::new(SIDE, SIDE, ColorFormat::Rgba8, ByteOrder::LittleEndian);
                let frame = render(&image, &target.unwrap(), FitMode::CenterCrop, [0; 3]);
                for (at, pixel) in frame.bytes().chunks(4).enumerate() {
                    let (x, y) = (at as f32 % 240.0 - 119.5, (at / 240) as f32 - 119.5);
                    assert!(
                        x.hypot(y) < 118.0 || pixel[..3] == PAPER,
                        "{language}: {reading:?} at {x} {y}"
                    );
                }
                sample("dial", language, seen.len(), &frame);
                assert!(seen.insert(frame.key()), "{language}: {reading:?}");
            }
        }
    }

    fn whose(name: &str, at: u8) -> Whose {
        let name = Nick::new(name);
        Whose { name, at }
    }

    fn agents() -> Vec<Reading> {
        let agent = |doing, count| Some(Agent { doing, count });
        let limit = |left, resets| Some(Limit { left, resets });
        let time = Some(Reset(6 * 1440 + 23 * 60 + 59));
        let usage = |session, week| Some(Usage { session, week });
        let weather = |sky, now| {
            let (low, high) = (-18, 35);
            Reading::Weather(Report::Known(Weather {
                sky,
                now,
                low,
                high,
            }))
        };
        vec![
            Reading::Agent(Word::Claude, None),
            Reading::Agent(Word::Codex, agent(Doing::Idle, 3)),
            Reading::Agent(Word::Claude, agent(Doing::Busy, 1)),
            Reading::Agent(Word::Claude, agent(Doing::Busy, 12)),
            Reading::Agent(Word::Claude, agent(Doing::Waiting, 2)),
            Reading::Agent(Word::Codex, agent(Doing::Done, 1)),
            Reading::Calling(Word::Claude, 1),
            Reading::Calling(Word::Codex, 12),
            Reading::Usage(Word::Claude, None, None),
            Reading::Usage(
                Word::Claude,
                None,
                usage(limit(100, time), limit(100, None)),
            ),
            Reading::Usage(
                Word::Antigravity,
                None,
                usage(limit(28, time), limit(7, None)),
            ),
            Reading::Limit(Word::Claude, None, false, None),
            Reading::Limit(Word::Claude, None, false, limit(100, time)),
            Reading::Limit(
                Word::Codex,
                None,
                true,
                limit(28, Some(Reset(23 * 60 + 48))),
            ),
            Reading::Limit(Word::Antigravity, None, true, limit(7, time)),
            Reading::Resets(Word::Codex, None, None),
            Reading::Resets(
                Word::Antigravity,
                None,
                usage(limit(28, time), limit(7, Some(Reset(23 * 60 + 48)))),
            ),
            Reading::Compare(Word::Claude, false, [None; 3]),
            Reading::Compare(
                Word::Codex,
                true,
                [Some((whose("公司", 0), None)), None, None],
            ),
            Reading::Compare(
                Word::Codex,
                false,
                [("公司", 21), ("個人", 64), ("Very long name", 100)]
                    .map(|(name, left)| Some((whose(name, left / 60), limit(left, time)))),
            ),
            Reading::Disk(None),
            Reading::Disk(Some(Disk {
                free_gb: 1862,
                free_percent: 88,
            })),
            Reading::Weather(Report::NoPlace),
            Reading::Weather(Report::Unknown),
            weather(Sky::Clear, 31),
            weather(Sky::Drizzle, -12),
        ]
    }

    #[test]
    fn a_key_has_room_for_every_value() {
        let speeds = [0, 999_499, 999_500, 12_340_000, 99_960_000, 1_250_000_000];
        let texts = speeds.map(|n| Speed::of(n).text());
        assert_eq!(texts, ["0", "999", "1.0", "12.3", "100", "1250"]);
        let mut all = vec![Reading::Clock(Clock {
            month: 12,
            day: 26,
            weekday: 6,
            hour: 23,
            minute: 58,
        })];
        for level in [None, Some(0), Some(45), Some(100)] {
            all.push(Reading::Percent(Word::GpuLoad, level));
            all.push(Reading::Degrees(Word::CpuTemperature, level));
        }
        for speed in speeds {
            all.push(Reading::Traffic(false, Some(Speed::of(speed))));
            all.push(Reading::Traffic(true, Some(Speed::of(speed))));
        }
        all.extend(agents());
        let plain = Skins::open(std::path::Path::new(""));
        for (language, _) in hub_lang::all() {
            let pen = Pen::speaking(language).unwrap();
            let mut seen = std::collections::HashSet::new();
            for reading in &all {
                let image = pen.draw_key(reading, &plain).unwrap();
                let target =
                    DisplayTarget::new(SIDE, SIDE, ColorFormat::Rgba8, ByteOrder::LittleEndian);
                let frame = render(&image, &target.unwrap(), FitMode::CenterCrop, [0; 3]);
                for (at, pixel) in frame.bytes().chunks(4).enumerate() {
                    let x = at % SIDE as usize;
                    assert!(
                        (4..236).contains(&x)
                            || pixel[..3] == PAPER
                            || matches!(reading, Reading::Calling(..)),
                        "{language}: {reading:?} at {x}"
                    );
                }
                sample("key", language, seen.len(), &frame);
                assert!(seen.insert(frame.key()), "{language}: {reading:?}");
            }
            assert!(pen
                .draw_key(&Reading::Temperatures(None, None), &plain)
                .is_none());
        }
    }

    #[test]
    fn virtual_mode_and_tests_never_ask_this_computer() {
        let gauges = Gauges::new(true, true, reader(Some((9, true))), nowhere(), nobody());
        assert!(gauges.thread.is_none());
        assert_eq!(gauges.volume(), Reading::Percent(Word::Volume, Some(50)));
        let gauges = Gauges::new(false, false, reader(Some((9, true))), nowhere(), nobody());
        assert!(gauges.thread.is_none());
        assert_eq!(gauges.volume(), Reading::Percent(Word::Muted, Some(9)));
        let none = Reading::Degrees(Word::CpuTemperature, None);
        assert_eq!(
            gauges.read(Shown {
                face: DialFace::CpuTemperature,
                account: None
            }),
            none
        );
    }
}
