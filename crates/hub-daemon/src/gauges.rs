//! What the screen dial can show by itself: the time, a volume, temperatures and load.
//!
//! The engine draws it, because no page has to be open. Digits and words come from one picture that
//! `scripts/draw-default-faces.mjs` makes.
use crate::agents::{About, Agent, Agents, Doing, Usage};
use crate::audio_devices::VolumeReader;
use crate::now_playing::png;
use crate::pictures::{fit, KEY_SIDE};
use crate::preview::encode_base64;
use crate::server::ApiResult;
use crate::weather::{Report, Sky, Weather, WeatherReader};
use hub_display::{
    decode_png, render, ByteOrder, ColorFormat, DisplayTarget, FitMode, RenderedFrame, SourceImage,
};
use hub_flow::DialFace;
use hub_win32::sensors::{self, Clock, Readings, Sensors};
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
    PageNumber = 23,
    Claude,
    Codex,
    Busy,
    Waiting,
    Done,
    Idle,
    Closed,
    ClaudeSession,
    ClaudeWeek,
    CodexSession,
    CodexWeek,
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
    /// `true` for Codex.
    Usage(bool, Option<Usage>),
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
fn usage(codex: bool, usage: Option<Usage>) -> (Word, Option<u8>, [u8; 3]) {
    let word = match (codex, usage.is_some_and(|usage| usage.weekly)) {
        (false, false) => Word::ClaudeSession,
        (false, true) => Word::ClaudeWeek,
        (true, false) => Word::CodexSession,
        (true, true) => Word::CodexWeek,
    };
    let percent = usage.map(|usage| usage.percent);
    let color = match percent {
        Some(90..) => RED,
        Some(70..) => AMBER,
        _ => CYAN,
    };
    (word, percent, color)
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
    ) -> Self {
        let mut gauges = Self {
            shared: Arc::default(),
            volume,
            agents: Agents::new(simulated, sensors),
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

    pub fn read(&self, face: DialFace) -> Reading {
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
            DialFace::ClaudeUsage => {
                return Reading::Usage(false, self.agents.latest(About::Usage).claude_usage)
            }
            DialFace::CodexUsage => {
                return Reading::Usage(true, self.agents.latest(About::Usage).codex_usage)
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

    /// For the page, which shows the same: `null` for what is not known.
    pub fn describe(&self, face: Option<DialFace>) -> Value {
        let Some(face) = face else { return Value::Null };
        let agent = match face {
            DialFace::Claude => (self.agents.latest(About::Claude).claude).map(Agent::json),
            DialFace::Codex => (self.agents.latest(About::Codex).codex).map(Agent::json),
            DialFace::ClaudeUsage => {
                (self.agents.latest(About::Usage).claude_usage).map(Usage::json)
            }
            DialFace::CodexUsage => (self.agents.latest(About::Usage).codex_usage).map(Usage::json),
            _ => None,
        };
        let weather = (face == DialFace::Weather).then(|| match self.weather.latest() {
            Report::Known(weather) => weather.json(),
            Report::NoPlace => json!("no_place"),
            Report::Unknown => Value::Null,
        });
        let now = self.latest(face);
        json!({"weather": weather, "agent": agent, "cpu_temperature": now.cpu_temperature, "gpu_temperature": now.gpu_temperature,
            "cpu_load": now.cpu_load, "gpu_load": now.gpu_load, "memory": now.memory,
            "download": now.download, "upload": now.upload})
    }

    /// The very pictures that the keys get for these values, which have commas between them.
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
            let face: DialFace = serde_json::from_value(json!(name)).map_err(|_| WRONG)?;
            if !face.fits_key() {
                return Err(WRONG);
            }
            let picture = self.key_png(&pen, &self.read(face)).ok_or(failed)?;
            faces.insert(name.into(), json!(picture));
        }
        Ok(Value::Object(faces))
    }
    fn key_png(&self, pen: &Pen, reading: &Reading) -> Option<String> {
        let frame = fit(&pen.draw_key(reading)?, KEY_SIDE)?;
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
static GLYPHS: &[u8] = include_bytes!("../assets/dial-glyphs.png");
const SHEET: (u32, u32) = (960, 568);
const LARGE: (u32, u32) = (60, 96);
const SMALL: (u32, u32) = (26, 40);
const WORD: (u32, u32) = (210, 36);
const SIGNS: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ':', '%', '°', '/', '.', '-',
];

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
}
/// A part of the sheet: left, top, width, height.
type Cut = (u32, u32, u32, u32);

impl Pen {
    pub fn new() -> Option<Self> {
        let (w, h) = SHEET;
        let target = DisplayTarget::new(w, h, ColorFormat::Rgba8, ByteOrder::LittleEndian).ok()?;
        let sheet = decode_png(GLYPHS).ok()?;
        let sheet = render(&sheet, &target, FitMode::CenterCrop, [0; 3]);
        Some(Self { sheet })
    }

    pub fn draw(&self, reading: &Reading) -> Option<SourceImage> {
        let mut sketch = Sketch {
            sheet: self.sheet.bytes(),
            pixels: PAPER.repeat((SIDE * SIDE) as usize),
        };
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
            Reading::Usage(codex, used) => {
                let (word, percent, color) = usage(codex, used);
                sketch.gauge(word, percent, "%", color);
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
        SourceImage::from_rgb888(SIDE, SIDE, &sketch.pixels).ok()
    }

    /// The same for a key, which is square and much smaller: larger words, and a bar for the ring.
    pub fn draw_key(&self, reading: &Reading) -> Option<SourceImage> {
        let mut sketch = Sketch {
            sheet: self.sheet.bytes(),
            pixels: PAPER.repeat((SIDE * SIDE) as usize),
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
            Reading::Usage(codex, used) => {
                let (word, percent, color) = usage(codex, used);
                let text = known(percent, "%");
                value(word, text, Some(percent.unwrap_or(0)), INK, color);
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
            status_text,
            34,
            true,
            [244, 241, 236],
            (16, 174, 224, 224),
            true,
        );
        SourceImage::from_rgba8(SIDE, SIDE, rgba).ok()
    }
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
    fn dot(&mut self, x: u32, y: u32, color: [u8; 3], strength: f32) {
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
        self.stamp(cut, SIDE / 2 - cut.2 / 2, y, color);
    }
    /// A part of the sheet, enlarged and in the middle.
    fn enlarge(&mut self, (left, top, width, height): Cut, by: f32, y: u32, color: [u8; 3]) {
        let by = by.min((SIDE - 36) as f32 / width as f32);
        let (w, h) = ((width as f32 * by) as u32, (height as f32 * by) as u32);
        let x = SIDE / 2 - w / 2;
        for row in 0..h {
            for column in 0..w {
                let place = |at: u32, size: u32| {
                    let at = ((at as f32 + 0.5) / by - 0.5).clamp(0.0, (size - 1) as f32);
                    (at as u32, (at as u32 + 1).min(size - 1), at.fract())
                };
                let (x0, x1, right) = place(column, width);
                let (y0, y1, down) = place(row, height);
                let ink = |x, y| f32::from(self.ink(left + x, top + y)) / 255.0;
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
        // Written once in the usual size on a sheet of its own.
        let mut line = Sketch {
            sheet: self.sheet,
            pixels: vec![0; (SIDE * SIDE * 3) as usize],
        };
        line.text(text, SMALL, 120, 0, [255; 3]);
        for row in 0..SMALL.1 * 3 / 2 {
            for column in 0..SIDE {
                let from = (120.0 + (column as f32 - 120.0) / 1.5) as u32;
                let at = ((row * 2 / 3 * SIDE + from) * 3) as usize;
                let strength = f32::from(line.pixels[at]) / 255.0;
                self.dot(column, y + row, color, strength);
            }
        }
    }
    fn bar(&mut self, percent: u8, color: [u8; 3]) {
        let (left, width) = (24, SIDE - 48);
        let end = left + width * u32::from(percent.min(100)) / 100;
        for y in 200..216 {
            for x in left..left + width {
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
        const RADIUS: f32 = 106.0;
        const HALF: f32 = 6.0;
        let point = |turn: f32| {
            let (sin, cos) = (turn - 135.0).to_radians().sin_cos();
            (RADIUS * sin, -RADIUS * cos)
        };
        let end = f32::from(percent.min(100)) * 2.7;
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (dx, dy) = (x as f32 - 119.5, y as f32 - 119.5);
                let away = dx.hypot(dy);
                if (away - RADIUS).abs() > HALF + 1.0 {
                    continue;
                }
                // Degrees from where it begins, lower left.
                let turn = (dx.atan2(-dy).to_degrees() + 135.0).rem_euclid(360.0);
                let mut part = |to: f32, color| {
                    let near = |(px, py): (f32, f32)| (dx - px).hypot(dy - py);
                    let off = if turn <= to {
                        (away - RADIUS).abs()
                    } else {
                        near(point(0.0)).min(near(point(to)))
                    };
                    let strength = (HALF + 0.5 - off).clamp(0.0, 1.0);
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

    fn reader(level: Option<(u8, bool)>) -> Arc<VolumeReader> {
        Arc::new(Box::new(move || level))
    }

    fn nowhere() -> Arc<WeatherReader> {
        let nowhere = std::path::Path::new("nowhere/profiles.json");
        Arc::new(WeatherReader::open(nowhere, true, false))
    }

    #[test]
    fn every_value_has_a_picture_of_its_own_that_fits_the_round_screen() {
        let pen = Pen::new().unwrap();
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
        let mut seen = std::collections::HashSet::new();
        for reading in all {
            let image = pen.draw(&reading).unwrap();
            let target =
                DisplayTarget::new(SIDE, SIDE, ColorFormat::Rgba8, ByteOrder::LittleEndian);
            let frame = render(&image, &target.unwrap(), FitMode::CenterCrop, [0; 3]);
            for (at, pixel) in frame.bytes().chunks(4).enumerate() {
                let (x, y) = (at as f32 % 240.0 - 119.5, (at / 240) as f32 - 119.5);
                assert!(
                    x.hypot(y) < 118.0 || pixel[..3] == PAPER,
                    "{reading:?} at {x} {y}"
                );
            }
            if let Some(folder) = std::env::var_os("MASTERHUB_DIAL_SAMPLES") {
                let path = std::path::Path::new(&folder).join(format!("{}.png", seen.len()));
                let file = std::fs::File::create(path).unwrap();
                let mut encoder = png::Encoder::new(file, SIDE, SIDE);
                encoder.set_color(png::ColorType::Rgba);
                let mut writer = encoder.write_header().unwrap();
                writer.write_image_data(frame.bytes()).unwrap();
            }
            assert!(seen.insert(frame.key()), "{reading:?}");
        }
    }

    fn agents() -> Vec<Reading> {
        let agent = |doing, count| Some(Agent { doing, count });
        let usage = |weekly, percent| Some(Usage { weekly, percent });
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
            Reading::Usage(false, None),
            Reading::Usage(false, usage(true, 100)),
            Reading::Usage(true, usage(false, 72)),
            Reading::Weather(Report::NoPlace),
            Reading::Weather(Report::Unknown),
            weather(Sky::Clear, 31),
            weather(Sky::Drizzle, -12),
        ]
    }

    #[test]
    fn a_key_has_room_for_every_value() {
        let pen = Pen::new().unwrap();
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
        let mut seen = std::collections::HashSet::new();
        for reading in all {
            let image = pen.draw_key(&reading).unwrap();
            let target =
                DisplayTarget::new(SIDE, SIDE, ColorFormat::Rgba8, ByteOrder::LittleEndian);
            let frame = render(&image, &target.unwrap(), FitMode::CenterCrop, [0; 3]);
            for (at, pixel) in frame.bytes().chunks(4).enumerate() {
                let x = at % SIDE as usize;
                assert!(
                    (4..236).contains(&x) || pixel[..3] == PAPER,
                    "{reading:?} at {x}"
                );
            }
            assert!(seen.insert(frame.key()), "{reading:?}");
        }
        assert!(pen.draw_key(&Reading::Temperatures(None, None)).is_none());
    }

    #[test]
    fn virtual_mode_and_tests_never_ask_this_computer() {
        let gauges = Gauges::new(true, true, reader(Some((9, true))), nowhere());
        assert!(gauges.thread.is_none());
        assert_eq!(gauges.volume(), Reading::Percent(Word::Volume, Some(50)));
        let gauges = Gauges::new(false, false, reader(Some((9, true))), nowhere());
        assert!(gauges.thread.is_none());
        assert_eq!(gauges.volume(), Reading::Percent(Word::Muted, Some(9)));
        let none = Reading::Degrees(Word::CpuTemperature, None);
        assert_eq!(gauges.read(DialFace::CpuTemperature), none);
    }
}
