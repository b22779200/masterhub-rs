//! Pictures or films across all fifteen key screens, until a key is pressed. Several take turns or
//! belong to a page of keys.
//!
//! The page cuts it into finished JPEGs. The engine checks and keeps them beside the configuration;
//! the thread of `pictures.rs` plays them. The panel has no animations of its own, so every changed
//! tile of every frame is sent.
use crate::preview::{decode_base64, encode_base64};
use crate::server::ApiResult;
use serde_json::{json, Value};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{fs, io, io::Read};

pub(crate) const TILES: usize = 15;
const SIDE: u16 = 72;
/// Half a minute at twenty pictures a second.
const MAX_FRAMES: usize = 600;
/// About 300 tiles a second. The panel takes a few more, but the keys have to stay quick.
const MIN_DELAY_MS: u64 = 50;
const MAX_TILE: usize = 16 * 1024;
const MAX_TOTAL: usize = 32 * 1024 * 1024;
/// How long the icons stay after the last key press, unless the user chose something else.
const IDLE: u64 = 30;
const MAX_SECONDS: u64 = 3600;
const MAX_WALLS: usize = 8;

type Refusal = (u16, &'static str);
const WRONG: Refusal = (400, "拼圖牆的資料格式不對，請重新選一次檔案");
const GONE: Refusal = (404, "找不到這面拼圖牆，請重新整理後再試");
const FULL: Refusal = (507, "最多放 8 面拼圖牆。請先移除一面，再加新的。");

/// The tiles of all frames, one after the other, in the order of the keys.
pub(crate) struct Film {
    name: String,
    delay_ms: u64,
    /// The quarter turns that the tiles were turned by, for a panel that is not mounted upright.
    turns: u8,
    data: Vec<u8>,
    at: Vec<Range<usize>>,
}
impl Film {
    fn new(head: &Value) -> Result<(Self, usize), Refusal> {
        let number = |name: &str| head[name].as_u64().ok_or(WRONG);
        let frames = usize::try_from(number("frames")?).map_err(|_| WRONG)?;
        let (delay_ms, turns) = (number("delay_ms")?, number("turns")?);
        let name = head["name"].as_str().ok_or(WRONG)?;
        if !(1..=MAX_FRAMES).contains(&frames)
            || !(MIN_DELAY_MS..=60_000).contains(&delay_ms)
            || turns > 3
        {
            return Err(WRONG);
        }
        let film = Self {
            name: name.chars().take(80).collect(),
            delay_ms,
            turns: turns as u8,
            data: Vec::new(),
            at: Vec::new(),
        };
        Ok((film, frames))
    }
    fn head(&self) -> Value {
        json!({"name": self.name, "delay_ms": self.delay_ms, "turns": self.turns,
            "frames": self.frames()})
    }
    pub fn frames(&self) -> usize {
        self.at.len() / TILES
    }
    fn add(&mut self, tile: &[u8]) -> Result<(), Refusal> {
        if !is_tile(tile) {
            return Err(WRONG);
        }
        if self.data.len() + tile.len() > MAX_TOTAL {
            return Err((413, "拼圖牆太大了，請選短一點的片段"));
        }
        let start = self.data.len();
        self.data.extend_from_slice(tile);
        self.at.push(start..self.data.len());
        Ok(())
    }
    pub fn tile(&self, frame: usize, slot: usize) -> &[u8] {
        &self.data[self.at[frame * TILES + slot].clone()]
    }
    /// The frame to show after this time, and when the next one is due.
    pub fn frame_at(&self, elapsed: Duration) -> (usize, Option<Duration>) {
        let elapsed = elapsed.as_millis() as u64;
        let number = elapsed / self.delay_ms;
        let next = Duration::from_millis((number + 1) * self.delay_ms - elapsed);
        let frames = self.frames();
        (
            (number % frames as u64) as usize,
            (frames > 1).then_some(next),
        )
    }

    fn write(&self) -> Vec<u8> {
        let head = self.head().to_string().into_bytes();
        let mut file = Vec::with_capacity(self.data.len() + self.at.len() * 4 + 256);
        let mut part = |bytes: &[u8]| {
            file.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            file.extend_from_slice(bytes);
        };
        part(&head);
        for at in &self.at {
            part(&self.data[at.clone()]);
        }
        file
    }
    /// What a file says about itself, without reading its tiles.
    fn head_of(path: &Path) -> Option<Value> {
        let mut file = fs::File::open(path).ok()?;
        if file.metadata().ok()?.len() > 2 * MAX_TOTAL as u64 {
            return None;
        }
        let mut size = [0; 4];
        file.read_exact(&mut size).ok()?;
        let mut head = Vec::new();
        file.take(u64::from(u32::from_le_bytes(size)).min(4096))
            .read_to_end(&mut head)
            .ok()?;
        let head = serde_json::from_slice(&head).ok()?;
        Self::new(&head).ok()?;
        Some(head)
    }
    fn read(mut file: &[u8]) -> Option<Self> {
        let mut part = || {
            let (size, rest) = file.split_first_chunk::<4>()?;
            let (bytes, rest) = rest.split_at_checked(u32::from_le_bytes(*size) as usize)?;
            file = rest;
            Some(bytes)
        };
        let head = serde_json::from_slice(part()?).ok()?;
        let (mut film, frames) = Self::new(&head).ok()?;
        for _ in 0..frames * TILES {
            film.add(part()?).ok()?;
        }
        Some(film)
    }
}

/// Whether it is what the keys are known to show: a complete baseline JPEG in colour and in size.
fn is_tile(jpeg: &[u8]) -> bool {
    if jpeg.len() > MAX_TILE || !jpeg.starts_with(&[0xff, 0xd8]) || !jpeg.ends_with(&[0xff, 0xd9]) {
        return false;
    }
    let mut at = 2;
    while let Some(&[0xff, marker, high, low]) = jpeg.get(at..at + 4) {
        let size = usize::from(u16::from_be_bytes([high, low]));
        match marker {
            0xc0 => {
                let side = SIDE.to_be_bytes();
                let wanted = [8, side[0], side[1], side[0], side[1], 3];
                return jpeg.get(at + 4..at + 10) == Some(&wanted[..]);
            }
            // Tables and notes come before it. Anything else is another kind of JPEG.
            0xc4 | 0xdb | 0xdd | 0xe0..=0xef | 0xfe if size >= 2 => at += 2 + size,
            _ => return false,
        }
    }
    false
}

struct Upload {
    id: u64,
    film: Film,
    frames: usize,
}

/// One wall that is kept. Its tiles are read only when it is shown.
struct Item {
    id: u64,
    head: Value,
    /// The page of keys that it belongs to; without one it is for all that have none of their own.
    page: Option<String>,
}
struct Shown {
    id: u64,
    film: Arc<Film>,
    since: Instant,
    /// The user asked for this one, whatever page of keys is active.
    asked: bool,
}

struct State {
    folder: PathBuf,
    items: Vec<Item>,
    /// Whether it comes back by itself.
    on: bool,
    /// Seconds without a key press before it comes back, `None` for never.
    idle: Option<u64>,
    /// Seconds before the next wall has its turn, `None` for never.
    change: Option<u64>,
    shown: Option<Shown>,
    last: u64,
    touched: Instant,
    /// The keys show the values for when nobody uses them.
    resting: bool,
    upload: Option<Upload>,
    uploads: u64,
}

pub(crate) struct Wall(Mutex<State>);

/// The first one has the name that the only one had before there could be several.
fn file_name(id: u64) -> String {
    if id == 1 {
        return "film.bin".into();
    }
    format!("film-{id}.bin")
}

impl Wall {
    /// Nothing is created before there is something to keep. After a start the icons come first.
    pub fn open(config_path: &Path) -> Self {
        let folder = config_path.with_file_name("wall");
        let settings: Value = fs::read(folder.join("wall.json"))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        let known = match settings["walls"].as_array() {
            Some(walls) => walls.clone(),
            None => vec![json!({"id": 1})],
        };
        let item = |wall: &Value| {
            let id = wall["id"].as_u64()?;
            let page = wall["page"].as_str().map(str::to_owned);
            let head = Film::head_of(&folder.join(file_name(id)))?;
            Some(Item { id, head, page })
        };
        let items: Vec<_> = known.iter().take(MAX_WALLS).filter_map(item).collect();
        let idle = match &settings["idle_seconds"] {
            Value::Null if settings["on"].is_boolean() => None,
            value => Some(value.as_u64().unwrap_or(IDLE).clamp(5, MAX_SECONDS)),
        };
        let change = settings["change_seconds"].as_u64();
        Self(Mutex::new(State {
            folder,
            on: !items.is_empty() && settings["on"] == true,
            items,
            idle,
            change: change.map(|seconds| seconds.clamp(5, MAX_SECONDS)),
            shown: None,
            last: settings["last"].as_u64().unwrap_or(0),
            touched: Instant::now(),
            resting: false,
            upload: None,
            uploads: 0,
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is on the screens instead of the icons while this page of keys is active, and for how
    /// long already.
    pub fn playing(&self, now: Instant, page: &str) -> Option<(Arc<Film>, Duration)> {
        let mut state = self.state();
        if !state.on {
            return None;
        }
        let fits = state.fitting(page);
        let over = |shown: &Shown| {
            let time = now.saturating_duration_since(shown.since).as_secs();
            fits.len() > 1 && state.change.is_some_and(|change| time >= change)
        };
        let rested = |idle| now.saturating_duration_since(state.touched).as_secs() >= idle;
        let after = |id| {
            let at = fits.iter().position(|fit| *fit == id);
            at.map_or(0, |at| (at + 1) % fits.len().max(1))
        };
        let next = match &state.shown {
            Some(shown) if (shown.asked || fits.contains(&shown.id)) && !over(shown) => {
                let time = now.saturating_duration_since(shown.since);
                return Some((Arc::clone(&shown.film), time));
            }
            Some(shown) => after(shown.id),
            None if !state.idle.is_some_and(rested) => return None,
            None if state.change.is_some() => after(state.last),
            None => fits.iter().position(|id| *id == state.last).unwrap_or(0),
        };
        state.shown = None;
        let id = *fits.get(next)?;
        state.show(id, now, false);
        let film = Arc::clone(&state.shown.as_ref()?.film);
        Some((film, Duration::ZERO))
    }

    pub fn is_showing(&self) -> bool {
        self.state().shown.is_some()
    }

    /// Whether nobody pressed a key for this many seconds, `None` if that does not matter.
    pub fn rest(&self, now: Instant, after: Option<u16>) -> bool {
        let mut state = self.state();
        let still = now.saturating_duration_since(state.touched).as_secs();
        state.resting = after.is_some_and(|after| still >= u64::from(after));
        state.resting
    }

    pub fn is_resting(&self) -> bool {
        self.state().resting
    }

    /// A key was pressed or the keys were changed: the icons come back. Whether the wall or the
    /// values for when nobody is there were on the keys.
    pub fn touch(&self) -> bool {
        let mut state = self.state();
        state.touched = Instant::now();
        let rested = std::mem::take(&mut state.resting);
        state.shown.take().is_some() || rested
    }

    pub fn describe(&self) -> Value {
        let state = self.state();
        let walls = state.items.iter().map(|item| {
            let mut wall = item.head.clone();
            (wall["id"], wall["page"]) = (json!(item.id), json!(item.page));
            wall
        });
        json!({"walls": walls.collect::<Vec<_>>(), "on": state.on, "idle_seconds": state.idle,
            "change_seconds": state.change, "showing": state.shown.as_ref().map(|shown| shown.id),
            "limits": {"frames": MAX_FRAMES, "delay_ms": MIN_DELAY_MS, "bytes": MAX_TOTAL, "walls": MAX_WALLS}})
    }

    /// The first picture of a wall, for the page.
    pub fn cover(&self, id: &str) -> ApiResult {
        let id = id.parse::<u64>().map_err(|_| GONE)?;
        let film = self.state().film(id).ok_or(GONE)?;
        let tiles = (0..TILES).map(|slot| encode_base64(film.tile(0, slot)));
        Ok(json!({"turns": film.turns, "tiles": tiles.collect::<Vec<_>>()}))
    }

    pub fn post(&self, what: &str, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let seconds = |name: &str| match &body[name] {
            Value::Null => Ok(None),
            value => {
                let value = value.as_u64().ok_or(WRONG)?;
                Ok(Some(value.clamp(5, MAX_SECONDS)))
            }
        };
        let mut state = self.state();
        let known = |state: &State| {
            let id = body["id"].as_u64();
            state.items.iter().position(|i| Some(i.id) == id)
        };
        match what {
            "begin" => return state.begin(&body),
            "tiles" => return state.tiles(&body),
            "finish" => state.finish(&body)?,
            "show" => {
                let id = state.items[known(&state).ok_or(GONE)?].id;
                state.on = true;
                if !state.show(id, Instant::now(), true) {
                    return Err(GONE);
                }
                state.save()?;
            }
            "icons" => {
                (state.shown, state.touched) = (None, Instant::now());
            }
            "page" => {
                let at = known(&state).ok_or(GONE)?;
                let page = body["page"].as_str().filter(|page| page.len() <= 256);
                state.items[at].page = page.map(str::to_owned);
                state.save()?;
            }
            "settings" => {
                let on = body["on"].as_bool().ok_or(WRONG)?;
                (state.idle, state.change) = (seconds("idle_seconds")?, seconds("change_seconds")?);
                state.on = on && !state.items.is_empty();
                if !state.on {
                    state.shown = None;
                }
                state.save()?;
            }
            "remove" => {
                let at = known(&state).ok_or(GONE)?;
                let id = state.items[at].id;
                match fs::remove_file(state.folder.join(file_name(id))) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => {
                        return Err((500, "檔案刪不掉，請稍後再試一次"));
                    }
                    _ => (),
                }
                state.items.remove(at);
                if state.shown.as_ref().is_some_and(|shown| shown.id == id) {
                    state.shown = None;
                }
                state.on &= !state.items.is_empty();
                state.save()?;
            }
            _ => return Err((404, "route not found")),
        }
        drop(state);
        Ok(self.describe())
    }
}

impl State {
    /// The walls for a page of keys, in their order.
    fn fitting(&self, page: &str) -> Vec<u64> {
        let of = |page: Option<&str>| -> Vec<u64> {
            let items = self.items.iter().filter(|i| i.page.as_deref() == page);
            items.map(|i| i.id).collect()
        };
        let own = of(Some(page));
        if own.is_empty() {
            of(None)
        } else {
            own
        }
    }
    fn film(&self, id: u64) -> Option<Arc<Film>> {
        if let Some(shown) = self.shown.as_ref().filter(|shown| shown.id == id) {
            return Some(Arc::clone(&shown.film));
        }
        self.items.iter().find(|item| item.id == id)?;
        let file = fs::read(self.folder.join(file_name(id))).ok()?;
        Film::read(&file).map(Arc::new)
    }
    /// One that cannot be read any more is not tried again.
    fn show(&mut self, id: u64, now: Instant, asked: bool) -> bool {
        let Some(film) = self.film(id) else {
            self.items.retain(|item| item.id != id);
            return false;
        };
        self.last = id;
        self.shown = Some(Shown {
            id,
            film,
            since: now,
            asked,
        });
        true
    }

    fn begin(&mut self, body: &Value) -> ApiResult {
        let (film, frames) = Film::new(body)?;
        if self.items.len() >= MAX_WALLS {
            return Err(FULL);
        }
        self.uploads += 1;
        let id = self.uploads;
        self.upload = Some(Upload { id, film, frames });
        Ok(json!({"upload": id}))
    }

    fn tiles(&mut self, body: &Value) -> ApiResult {
        let upload = self.upload.as_mut();
        let upload = upload.filter(|u| body["upload"] == u.id).ok_or(WRONG)?;
        for tile in body["tiles"].as_array().ok_or(WRONG)? {
            if upload.film.at.len() >= upload.frames * TILES {
                return Err(WRONG);
            }
            let tile = tile.as_str().and_then(decode_base64).ok_or(WRONG)?;
            upload.film.add(&tile)?;
        }
        Ok(json!({"received": upload.film.at.len()}))
    }

    fn finish(&mut self, body: &Value) -> Result<(), Refusal> {
        let ready = |u: &Upload| body["upload"] == u.id && u.film.at.len() == u.frames * TILES;
        if !self.upload.as_ref().is_some_and(ready) {
            return Err(WRONG);
        }
        if self.items.len() >= MAX_WALLS {
            return Err(FULL);
        }
        let film = self.upload.take().ok_or(WRONG)?.film;
        let id = self.items.iter().map(|item| item.id).max().unwrap_or(0) + 1;
        self.write(&file_name(id), &film.write())
            .map_err(|_| (500, "拼圖牆沒有存成功，請確認磁碟還有空間"))?;
        self.items.push(Item {
            id,
            head: film.head(),
            page: None,
        });
        self.on = true;
        self.show(id, Instant::now(), true);
        self.save()
    }

    fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let (path, tmp) = (self.folder.join(name), self.folder.join("new.tmp"));
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, path)
    }
    fn save(&self) -> Result<(), Refusal> {
        let walls = self.items.iter();
        let walls = walls.map(|item| json!({"id": item.id, "page": item.page}));
        let settings = json!({"on": self.on, "idle_seconds": self.idle, "last": self.last,
            "change_seconds": self.change, "walls": walls.collect::<Vec<_>>()});
        self.write("wall.json", settings.to_string().as_bytes())
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// As a browser makes it, as far as the engine looks at it; `shade` tells them apart.
    pub(crate) fn tile(side: u8, kind: u8, shade: u8) -> Vec<u8> {
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, shade, 0, 0xff, kind, 0, 17, 8];
        jpeg.extend([0, side, 0, side, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        jpeg.extend([0xff, 0xda, 0, 2, shade, 0xff, 0xd9]);
        jpeg
    }

    /// `shades`: one for each frame, for all of its tiles.
    pub(crate) fn put(wall: &Wall, shades: &[u8]) {
        let post = |what, body: Value| wall.post(what, body.to_string().as_bytes()).unwrap();
        let head = json!({"name": "a.mp4", "delay_ms": 100, "turns": 0, "frames": shades.len()});
        let id = post("begin", head)["upload"].clone();
        for shade in shades {
            let tiles = vec![encode_base64(&tile(72, 0xc0, *shade)); TILES];
            post("tiles", json!({"upload": id, "tiles": tiles}));
        }
        post("finish", json!({"upload": id}));
    }

    #[test]
    fn half_a_minute_fits_at_every_speed_that_the_page_offers() {
        let page = include_str!("../../../app/wall.js");
        assert!(page.contains("SPEEDS = [10, 15, 20], MAX_SECONDS = 30"));
        for speed in [10u64, 15, 20] {
            let delay_ms = (1000 + speed / 2) / speed;
            let frames = (30_000 + delay_ms / 2) / delay_ms;
            let head = json!({"name": "a", "delay_ms": delay_ms, "turns": 0, "frames": frames});
            assert!(Film::new(&head).is_ok(), "{speed}");
        }
        for (delay_ms, frames) in [(49, 600), (50, 601)] {
            let head = json!({"name": "a", "delay_ms": delay_ms, "turns": 0, "frames": frames});
            assert!(Film::new(&head).is_err());
        }
    }

    #[test]
    fn only_what_the_keys_can_show_is_taken() {
        assert!(is_tile(&tile(72, 0xc0, 1)));
        // Another size, a progressive one, a cut off one, a gray one, no picture at all.
        assert!(!is_tile(&tile(71, 0xc0, 1)));
        assert!(!is_tile(&tile(72, 0xc2, 1)));
        let whole = tile(72, 0xc0, 1);
        for end in 0..whole.len() {
            assert!(!is_tile(&whole[..end]));
        }
        let mut gray = whole.clone();
        gray[17] = 1;
        assert!(!is_tile(&gray));
        assert!(!is_tile(&[0xff, 0xd8, 0xff, 0xd9]));
        assert!(!is_tile(&[0xff, 0xd8, 0xff, 0xe0, 0, 0, 0xff, 0xd9]));
    }

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("masterhub-wall-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }
        fn open(&self) -> Wall {
            Wall::open(&self.0.join("profiles.json"))
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn post(wall: &Wall, what: &str, body: Value) -> ApiResult {
        wall.post(what, body.to_string().as_bytes())
    }

    #[test]
    fn a_wall_is_kept_and_comes_back_after_a_while() {
        let folder = Folder::new("kept");
        let wall = folder.open();
        assert!(!folder.0.exists(), "nothing is written without need");
        assert!(post(&wall, "show", json!({"id": 1})).is_err());
        put(&wall, &[1, 2, 3]);
        let now = Instant::now();
        assert_eq!(wall.playing(now, "a").unwrap().0.frames(), 3);
        assert!(wall.touch() && !wall.touch());
        let soon = now + Duration::from_secs(IDLE - 1);
        assert!(wall.playing(soon, "a").is_none());
        let later = Instant::now() + Duration::from_secs(IDLE);
        let (film, elapsed) = wall.playing(later, "a").unwrap();
        assert_eq!(elapsed, Duration::ZERO);
        let at = |ms| film.frame_at(Duration::from_millis(ms));
        assert_eq!(at(0), (0, Some(Duration::from_millis(100))));
        assert_eq!(at(250), (2, Some(Duration::from_millis(50))));
        assert_eq!(at(300).0, 0);
        assert_eq!(film.tile(1, 14), tile(72, 0xc0, 2));

        // An unfinished one changes nothing.
        let head = json!({"name": "b", "delay_ms": 100, "turns": 0, "frames": 1});
        let id = post(&wall, "begin", head).unwrap()["upload"].clone();
        assert!(post(&wall, "finish", json!({"upload": id})).is_err());

        // After a restart the icons are there first. Without a time it waits to be asked.
        let again = folder.open();
        assert_eq!(again.describe()["walls"][0]["name"], "a.mp4");
        assert!(again.playing(Instant::now(), "a").is_none());
        let after = later + Duration::from_secs(5);
        assert!(again.playing(after, "a").is_some());
        post(&again, "settings", json!({"on": true})).unwrap();
        again.touch();
        assert!(again.playing(later, "a").is_none());
        let again = folder.open();
        assert_eq!(again.describe()["idle_seconds"], Value::Null);
        post(&again, "show", json!({"id": 1})).unwrap();
        assert!(again.is_showing());
        post(&again, "remove", json!({"id": 1})).unwrap();
        assert!(!again.is_showing());
        assert_eq!(folder.open().describe()["walls"], json!([]));
        // A damaged file counts as none.
        fs::remove_file(folder.0.join("wall/wall.json")).unwrap();
        fs::write(folder.0.join("wall/film.bin"), [9, 0, 0, 0, 1]).unwrap();
        assert_eq!(folder.open().describe()["walls"], json!([]));
    }

    #[test]
    fn several_walls_take_turns_and_follow_the_page_of_keys() {
        let folder = Folder::new("several");
        let wall = folder.open();
        put(&wall, &[1]);
        // As the version that knew only one left it.
        let old = json!({"on": true, "idle_seconds": 10}).to_string();
        fs::write(folder.0.join("wall/wall.json"), old).unwrap();
        let wall = folder.open();
        put(&wall, &[2, 2]);
        put(&wall, &[3, 3, 3]);
        let start = Instant::now();
        wall.touch();
        let frames = |wall: &Wall, seconds, page| {
            let film = wall.playing(start + Duration::from_secs(seconds), page);
            film.map_or(0, |(film, _)| film.frames())
        };
        assert_eq!(frames(&wall, 5, "a"), 0);
        assert_eq!(frames(&wall, 20, "a"), 3, "the last one again");
        assert_eq!(frames(&wall, 9000, "a"), 3, "without a time it stays");
        let turns = json!({"on": true, "idle_seconds": 10, "change_seconds": 60});
        post(&wall, "settings", turns).unwrap();
        let wall = folder.open();
        let seen = [20, 79, 80, 140, 200].map(|s| frames(&wall, s, "a"));
        assert_eq!(seen, [1, 1, 2, 3, 1]);

        post(&wall, "page", json!({"id": 2, "page": "b"})).unwrap();
        assert_eq!(frames(&wall, 210, "b"), 2);
        assert_eq!(frames(&wall, 400, "b"), 2, "the only one of its page");
        assert_ne!(frames(&wall, 401, "a"), 2);
        // One that is asked for is shown on every page, until a key is pressed.
        post(&wall, "show", json!({"id": 2})).unwrap();
        assert_eq!(frames(&wall, 0, "a"), 2);
        for id in [1, 3] {
            post(&wall, "remove", json!({"id": id})).unwrap();
        }
        wall.touch();
        assert_eq!(frames(&wall, 500, "a"), 0, "none is left for this page");
        for _ in 1..MAX_WALLS {
            put(&wall, &[1]);
        }
        let head = json!({"name": "b", "delay_ms": 100, "turns": 0, "frames": 1});
        assert_eq!(post(&wall, "begin", head).unwrap_err().0, 507);
    }
}
