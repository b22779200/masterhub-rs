//! What is behind the values on the screens: the backgrounds, moving scenes and figures of the style
//! that the user has chosen for the icons.
//!
//! The page draws them once for each style (`app/skins.js`) and hands them over as sheets of
//! pictures, eight in a row. They are kept beside the configuration, so that nothing has to be open
//! for the dial to move. Everything here can be drawn again, so losing it costs nothing.
use crate::pictures::lock;
use crate::preview::decode_base64;
use crate::server::ApiResult;
use hub_display::decode_png;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::{fs, io};

pub(crate) const SIDE: u32 = 240;
const ACROSS: u32 = 8;
/// For one sheet, as Base64 in a request, and all of them of one style.
pub(crate) const MAX_BODY: usize = 12 * 1024 * 1024;
const MAX_SHEET: usize = 8 * 1024 * 1024;
/// Styles that are kept, so that going back to one is quick.
const KEPT: usize = 3;
/// Sheets that stay in memory: what the dial shows, its level and a movement or two.
const LOADED: usize = 6;
/// How long one picture of a movement is there, and how many there are.
pub(crate) const STEP_MS: u64 = 66;
pub(crate) const STEPS: u64 = 8;

pub(crate) type Rgb = [u8; 3];
fn color<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Rgb, D::Error> {
    let text = String::deserialize(from)?;
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6);
    digits
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
        .ok_or_else(|| serde::de::Error::custom("not a colour"))
}

#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Tones {
    #[serde(deserialize_with = "color")]
    pub cyan: Rgb,
    #[serde(deserialize_with = "color")]
    pub green: Rgb,
    #[serde(deserialize_with = "color")]
    pub amber: Rgb,
    #[serde(deserialize_with = "color")]
    pub red: Rgb,
}
#[derive(Deserialize, Clone, Copy, Debug)]
pub(crate) struct Ring {
    pub r: f32,
    pub width: f32,
    pub round: bool,
    pub segments: u16,
    /// In degrees.
    pub gap: f32,
}
#[derive(Deserialize, Clone, Copy, Debug)]
pub(crate) struct Bar {
    pub segments: u16,
    pub gap: f32,
}
#[derive(Deserialize, Clone, Copy, Debug)]
pub(crate) struct Motion {
    pub key_delay: u32,
    pub dial_frames: u32,
    pub dial_delay: u32,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anchor {
    Start,
    Middle,
}
/// Where a scene has room for a text; `y` is the line that it stands on.
#[derive(Deserialize, Clone, Copy, Debug)]
pub(crate) struct Spot {
    pub x: f32,
    pub y: f32,
    pub most: f32,
    pub size: f32,
    pub anchor: Anchor,
    #[serde(deserialize_with = "color")]
    pub fill: Rgb,
}
#[derive(Deserialize, Clone, Copy, Debug)]
pub(crate) struct Words {
    pub number: Spot,
    pub label: Spot,
}
/// Everything of a style but its pictures.
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Look {
    /// What it was made of. The page makes it again when that is something else now.
    pub stamp: String,
    #[serde(deserialize_with = "color")]
    pub ink: Rgb,
    #[serde(deserialize_with = "color")]
    pub soft: Rgb,
    #[serde(deserialize_with = "color")]
    pub track: Rgb,
    pub tones: Tones,
    /// Dark letters on a light ground.
    pub light: bool,
    pub ring: Ring,
    pub bar: Bar,
    #[serde(default)]
    pub motion: Option<Motion>,
    /// For each kind of scene, by level in steps of five.
    #[serde(default)]
    pub words: HashMap<String, Vec<Words>>,
}
impl Look {
    fn is_possible(&self) -> bool {
        let spot = |s: &Spot| {
            [s.x, s.y].iter().all(|n| (0.0..=240.0).contains(n))
                && (1.0..=240.0).contains(&s.most)
                && (4.0..=120.0).contains(&s.size)
        };
        self.stamp.len() <= 400
            && (40.0..=118.0).contains(&self.ring.r)
            && (1.0..=30.0).contains(&self.ring.width)
            && self.ring.segments <= 90
            && (0.0..=20.0).contains(&self.ring.gap)
            && self.bar.segments <= 60
            && (0.0..=20.0).contains(&self.bar.gap)
            && self.motion.is_none_or(|m| {
                (66..=2000).contains(&m.key_delay)
                    && (66..=2000).contains(&m.dial_delay)
                    && (1..=24).contains(&m.dial_frames)
            })
            && self.words.len() <= 12
            && (self.words.values())
                .all(|all| all.len() == 21 && all.iter().all(|w| spot(&w.number) && spot(&w.label)))
    }
}

/// Pictures of the dial, one after the other.
pub(crate) struct Sheet {
    pixels: Vec<u8>,
    across: u32,
    count: u32,
}
impl Sheet {
    fn read(file: &[u8]) -> Option<Self> {
        let image = decode_png(file).ok()?;
        let (width, height) = image.size();
        let (across, down) = (width / SIDE, height / SIDE);
        let whole = across > 0 && down > 0 && across <= ACROSS && down <= 3;
        (whole && width % SIDE == 0 && height % SIDE == 0).then(|| Self {
            pixels: image.rgba().to_vec(),
            across,
            count: across * down,
        })
    }
    #[cfg(test)]
    pub fn count(&self) -> u32 {
        self.count
    }
    /// Lays one of its pictures over what is there, `SIDE` × `SIDE` with four bytes each.
    pub fn over(&self, at: u32, under: &mut [u8]) {
        let at = at % self.count;
        let (left, top) = (at % self.across * SIDE, at / self.across * SIDE);
        let line = (self.across * SIDE * 4) as usize;
        let (rows, _) = under.as_chunks_mut::<{ SIDE as usize * 4 }>();
        for (y, row) in rows.iter_mut().enumerate() {
            let from = (top as usize + y) * line + (left * 4) as usize;
            blend(row, &self.pixels[from..][..SIDE as usize * 4]);
        }
    }
}
/// Lays pixels over others. Both have four bytes each.
pub(crate) fn blend(under: &mut [u8], over: &[u8]) {
    let (under, _) = under.as_chunks_mut::<4>();
    let (over, _) = over.as_chunks::<4>();
    for (old, new) in under.iter_mut().zip(over) {
        match new[3] {
            0 => (),
            255 => *old = *new,
            alpha => {
                let (a, rest) = (u32::from(alpha), 255 - u32::from(alpha));
                for (old, new) in old.iter_mut().zip(&new[..3]) {
                    *old = ((u32::from(*new) * a + u32::from(*old) * rest + 127) / 255) as u8;
                }
            }
        }
    }
}

#[derive(Default)]
struct Now {
    art: String,
    still: bool,
    look: Option<Arc<Look>>,
    /// Changes whenever something would look different.
    version: u64,
    sheets: Vec<(String, Option<Arc<Sheet>>)>,
}
/// The styles that are there, and the one in use.
pub(crate) struct Skins {
    folder: PathBuf,
    now: Mutex<Now>,
}
/// The style as it is at one moment.
#[derive(Clone)]
pub(crate) struct Skin {
    pub look: Arc<Look>,
    pub version: u64,
    /// Nothing moves, because the user wants it so.
    pub still: bool,
}
impl Skin {
    pub fn motion(&self) -> Option<Motion> {
        self.look.motion.filter(|_| !self.still)
    }
}

fn is_art(text: &str) -> bool {
    (1..=16).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase())
}
fn is_sheet(text: &str) -> bool {
    let plain = |b| matches!(b, b'a'..=b'z' | b'_' | b'-');
    (1..=24).contains(&text.len()) && text != "look" && text.bytes().all(plain)
}

impl Skins {
    /// Nothing is created before there is something to keep.
    pub fn open(config: &Path) -> Self {
        Self {
            folder: config.with_file_name("skins"),
            now: Mutex::default(),
        }
    }
    fn file(&self, art: &str, name: &str) -> PathBuf {
        let kind = if name == "look" { "json" } else { "png" };
        self.folder.join(art).join(format!("{name}.{kind}"))
    }
    fn read_look(&self, art: &str) -> Option<Look> {
        let raw = fs::read(self.file(art, "look")).ok()?;
        serde_json::from_slice(&raw).ok().filter(Look::is_possible)
    }

    /// Says which style is in use from now on.
    pub fn choose(&self, art: &str, still: bool) {
        let mut now = lock(&self.now);
        if now.art != art {
            let look = is_art(art).then(|| self.read_look(art)).flatten();
            *now = Now {
                art: art.into(),
                still,
                look: look.map(Arc::new),
                version: now.version + 1,
                sheets: Vec::new(),
            };
        } else if now.still != still {
            now.still = still;
            now.version += 1;
        }
    }
    pub fn now(&self) -> Option<Skin> {
        let now = lock(&self.now);
        now.look.clone().map(|look| Skin {
            look,
            version: now.version,
            still: now.still,
        })
    }
    pub fn version(&self) -> u64 {
        lock(&self.now).version
    }
    /// A sheet of the style in use. The latest ones stay in memory.
    pub fn sheet(&self, name: &str) -> Option<Arc<Sheet>> {
        let mut now = lock(&self.now);
        now.look.as_ref()?;
        let known = now.sheets.iter().position(|(known, _)| known == name);
        let one = match known {
            Some(at) => now.sheets.remove(at),
            None => {
                let file = fs::read(self.file(&now.art, name)).ok();
                let sheet = file.and_then(|file| Sheet::read(&file)).map(Arc::new);
                (name.to_owned(), sheet)
            }
        };
        let sheet = one.1.clone();
        now.sheets.push(one);
        if now.sheets.len() > LOADED {
            now.sheets.remove(0);
        }
        sheet
    }

    /// Whether the page has to draw a style, and what is there of it.
    pub fn describe(&self, art: &str) -> ApiResult {
        if !is_art(art) {
            return Err((404, "沒有這種圖示風格"));
        }
        let look = self.read_look(art);
        let names = fs::read_dir(self.folder.join(art)).into_iter().flatten();
        let mut sheets: Vec<_> = names
            .flatten()
            .filter_map(|file| {
                let name = file.file_name().into_string().ok()?;
                name.strip_suffix(".png").map(str::to_owned)
            })
            .collect();
        sheets.sort();
        Ok(json!({"stamp": look.map(|look| look.stamp), "sheets": sheets}))
    }

    /// `{"png":…}` for `art/sheet`, or the look itself for `art/look`, which comes last: with it the
    /// style counts as complete.
    pub fn put(&self, path: &str, raw: &[u8]) -> ApiResult {
        const WRONG: (u16, &str) = (400, "圖片資料格式不對");
        let (art, name) = path.split_once('/').ok_or(WRONG)?;
        if !is_art(art) {
            return Err(WRONG);
        }
        let failed = |_| (500, "圖片沒有存成功，請確認磁碟還有空間");
        if name == "look" {
            let look: Look = serde_json::from_slice(raw).map_err(|_| WRONG)?;
            if !look.is_possible() {
                return Err(WRONG);
            }
            self.write(art, name, raw).map_err(failed)?;
            self.sweep(art);
            let mut now = lock(&self.now);
            if now.art == art {
                now.look = Some(Arc::new(look));
                now.version += 1;
                now.sheets.clear();
            }
            return Ok(json!({"complete": true}));
        }
        if !is_sheet(name) {
            return Err(WRONG);
        }
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let file = body["png"].as_str().and_then(decode_base64).ok_or(WRONG)?;
        if file.len() > MAX_SHEET || Sheet::read(&file).is_none() {
            return Err(WRONG);
        }
        self.write(art, name, &file).map_err(failed)?;
        Ok(json!({"complete": false}))
    }
    fn write(&self, art: &str, name: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.file(art, name);
        fs::create_dir_all(self.folder.join(art))?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, path)
    }
    /// Keeps the latest styles and `art`.
    fn sweep(&self, art: &str) {
        let using = lock(&self.now).art.clone();
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut others: Vec<_> = entries
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let time = entry.metadata().ok()?.modified().ok()?;
                (is_art(&name) && name != art && name != using).then(|| (time, entry.path()))
            })
            .collect();
        others.sort();
        others.reverse();
        for (_, folder) in others.into_iter().skip(KEPT - 1) {
            let _ = fs::remove_dir_all(folder);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::now_playing::png;
    use crate::preview::encode_base64;

    /// `count` pictures, each of one colour that `paint` gives for its number.
    pub fn sheet(count: u32, paint: impl Fn(u32) -> [u8; 4]) -> Vec<u8> {
        let (across, down) = (count.min(ACROSS), count.div_ceil(ACROSS));
        let (width, height) = (across * SIDE, down * SIDE);
        let pixels: Vec<u8> = (0..width * height)
            .flat_map(|i| paint(i / width / SIDE * ACROSS + i % width / SIDE))
            .collect();
        let file = png(width, height, &pixels).unwrap();
        json!({"png": encode_base64(&file)})
            .to_string()
            .into_bytes()
    }
    pub fn look(moves: bool) -> Vec<u8> {
        let spot = |y: u32| json!({"x": 120, "y": y, "most": 130, "size": 40, "anchor": "middle", "fill": "#ffffff"});
        let words = vec![json!({"number": spot(182), "label": spot(205)}); 21];
        let motion = moves.then(|| json!({"key_delay": 200, "dial_frames": 24, "dial_delay": 100}));
        json!({"stamp": "1", "ink": "#010203", "soft": "#c0c0c0", "track": "#202020", "light": false,
            "tones": {"cyan": "#00ffff", "green": "#00ff00", "amber": "#ffaa00", "red": "#ff0000"},
            "ring": {"r": 104, "width": 12, "round": true, "segments": 0, "gap": 0},
            "bar": {"segments": 0, "gap": 0}, "motion": motion,
            "words": if moves { json!({"volume": words, "quota": words}) } else { json!({}) }})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn a_style_counts_when_it_is_complete_and_stays_for_the_next_start() {
        let folder = std::env::temp_dir().join(format!("masterhub-skins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let config = folder.join("profiles.json");
        let skins = Skins::open(&config);
        skins.choose("tide", false);
        assert!(skins.now().is_none() && !folder.exists());
        let red = sheet(10, |at| [255, at as u8, 0, 255]);
        skins.put("tide/open", &red).unwrap();
        assert!(skins.now().is_none() && skins.sheet("open").is_none());
        skins.put("tide/look", &look(true)).unwrap();
        assert_eq!(skins.now().unwrap().look.ink, [1, 2, 3]);
        assert_eq!(skins.describe("tide").unwrap()["sheets"], json!(["open"]));

        let again = Skins::open(&config);
        again.choose("tide", false);
        let open = again.sheet("open").unwrap();
        assert_eq!(open.count(), 16, "a row is always whole");
        let mut under = vec![0; (SIDE * SIDE * 4) as usize];
        open.over(9, &mut under);
        assert!(under
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [255, 9, 0, 255]));
        assert!(again.sheet("gauge").is_none());

        // Standing still is something else to look at, and so is another style.
        let version = again.version();
        again.choose("tide", true);
        assert!(again.version() > version && again.now().unwrap().motion().is_none());
        again.choose("steel", true);
        assert!(again.now().is_none());
        for art in ["steel", "folio", "vinyl", "reel"] {
            again.put(&format!("{art}/look"), &look(false)).unwrap();
        }
        let kept = fs::read_dir(folder.join("skins")).unwrap().count();
        assert_eq!(kept, KEPT + 1, "the one in use and the latest");
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn nothing_else_is_kept() {
        let folder =
            std::env::temp_dir().join(format!("masterhub-skinless-{}", std::process::id()));
        let skins = Skins::open(&folder.join("profiles.json"));
        let good = sheet(1, |_| [0; 4]);
        for path in [
            "tide",
            "../open",
            "tide/../../open",
            "Tide/open",
            "tide/open.png",
            "/open",
        ] {
            assert_eq!(skins.put(path, &good).unwrap_err().0, 400, "{path}");
        }
        let small = json!({"png": encode_base64(&png(72, 72, &[0; 72 * 72 * 4]).unwrap())});
        for body in [b"{}".to_vec(), small.to_string().into_bytes()] {
            assert_eq!(skins.put("tide/open", &body).unwrap_err().0, 400);
        }
        let look = String::from_utf8(look(true)).unwrap();
        for (from, to) in [("#010203", "red"), (":104", ":1e9"), (":24,", ":999,")] {
            assert!(look.contains(from), "{from}");
            let wrong = look.replace(from, to);
            assert_eq!(skins.put("tide/look", wrong.as_bytes()).unwrap_err().0, 400);
        }
        assert!(!folder.exists());
        assert_eq!(skins.describe("..").unwrap_err().0, 404);
    }

    #[test]
    fn see_through_pixels_are_mixed() {
        let mut under = [100, 100, 100, 255, 10, 20, 30, 255, 1, 2, 3, 255];
        blend(&mut under, &[200, 0, 100, 128, 9, 9, 9, 0, 7, 8, 9, 255]);
        assert_eq!(under, [150, 50, 100, 255, 10, 20, 30, 255, 7, 8, 9, 255]);
    }
}
