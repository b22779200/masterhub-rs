//! Cached Windows "Now Playing" reader for the screen dial (M131E) and web console preview.

use crate::pictures::{song_face, SONG_TITLE};
use crate::preview::encode_base64;
use crate::server::ApiResult;
use crate::skins::Skins;
use hub_flow::MarqueeSpeed;
use hub_win32::media::{self, NowPlaying};
use serde_json::{json, Value};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const REFRESH_PACE: Duration = Duration::from_secs(2);
/// The side of the screen of the dial.
const SIDE: u32 = 240;

pub(crate) fn png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    writer.finish().ok()?;
    Some(file)
}

/// Tells tracks apart, with their state and cover.
fn key_of(track: &NowPlaying) -> String {
    let mut hasher = DefaultHasher::new();
    (&track.title, &track.artist, track.playing, &track.thumbnail).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// A cover for trying things out without a player.
fn demo_cover() -> Option<Vec<u8>> {
    let pixels: Vec<u8> = (0..64u32 * 64)
        .flat_map(|i| [(i % 64 * 4) as u8, 90, (i / 64 * 4) as u8, 255])
        .collect();
    png(64, 64, &pixels)
}

#[derive(Debug, Default)]
struct Cached {
    checked: Option<Instant>,
    track: Option<NowPlaying>,
}

/// Polls Windows GSMTC at most once every 2 seconds; returns a demo track in virtual mode.
pub struct NowPlayingReader {
    simulated: bool,
    cache: Arc<Mutex<Cached>>,
    started: Instant,
}

impl NowPlayingReader {
    pub fn new(simulated: bool) -> Self {
        Self {
            simulated,
            cache: Arc::default(),
            started: Instant::now(),
        }
    }

    /// The moment from which the dial counts how far a long title has moved.
    pub fn started(&self) -> Instant {
        self.started
    }

    pub fn current(&self) -> Option<NowPlaying> {
        if self.simulated {
            return Some(NowPlaying {
                title: hub_lang::tr("Starlatch 示範曲目，長歌名會這樣捲動").to_string(),
                artist: "Demo Artist".to_string(),
                playing: true,
                thumbnail: demo_cover(),
            });
        }
        let mut guard = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let stale = guard.checked.is_none_or(|at| at.elapsed() >= REFRESH_PACE);
        if stale {
            guard.track = media::current();
            guard.checked = Some(Instant::now());
        }
        guard.track.clone()
    }

    /// What changes often, without the cover. `key` changes whenever the dial shows something else.
    pub fn state(&self) -> Value {
        match self.current() {
            Some(track) => json!({"available": true, "key": key_of(&track),
                "title": track.title, "artist": track.artist, "playing": track.playing}),
            None => json!({"available": false, "key": null,
                "title": "", "artist": "", "playing": false}),
        }
    }

    /// The very pictures that the dial gets, so that the page does not have to imitate them: the
    /// first one whole, and the strip with the title of all of them, one below the other.
    pub fn face(&self, speed: &str, skins: Option<&Skins>) -> ApiResult {
        let speed: MarqueeSpeed =
            serde_json::from_value(json!(speed)).map_err(|_| (400, "沒有這種跑馬燈速度"))?;
        let track = self.current().ok_or((404, "目前沒有播歌"))?;
        let failed = (500, "畫面畫不出來");
        let key = key_of(&track);
        let icon = song_face(&track, speed, SIDE, skins).ok_or(failed)?;
        let [left, top, right, bottom] = SONG_TITLE.map(|n| n as usize);
        let row = |y: usize, from: usize, to: usize| {
            (y * SIDE as usize + from) * 4..(y * SIDE as usize + to) * 4
        };
        let frames = icon.frames();
        let strip: Vec<u8> = (frames.iter())
            .flat_map(|f| (top..bottom).flat_map(move |y| &f.frame.bytes()[row(y, left, right)]))
            .copied()
            .collect();
        let whole = png(SIDE, SIDE, frames[0].frame.bytes()).ok_or(failed)?;
        let height = ((bottom - top) * frames.len()) as u32;
        let strip = png((right - left) as u32, height, &strip).ok_or(failed)?;
        Ok(json!({
            "key": key,
            "side": SIDE,
            "whole": encode_base64(&whole),
            "strip": encode_base64(&strip),
            "title": SONG_TITLE,
            "frames": frames.len(),
            "delay_ms": frames[0].delay_ms,
            "at_ms": self.started.elapsed().as_millis() as u64,
        }))
    }

    pub fn to_json(&self) -> Value {
        match self.current() {
            Some(track) => json!({
                "available": true,
                "title": track.title,
                "artist": track.artist,
                "playing": track.playing,
                "cover_base64": track.thumbnail.as_deref().map(encode_base64),
            }),
            None => json!({
                "available": false,
                "title": "",
                "artist": "",
                "playing": false,
                "cover_base64": null,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::decode_base64;

    #[test]
    fn the_page_gets_the_pictures_of_the_dial() {
        let reader = NowPlayingReader::new(true);
        let icon = song_face(&reader.current().unwrap(), MarqueeSpeed::Normal, SIDE, None).unwrap();
        let face = reader.face("normal", None).unwrap();
        assert_eq!(face["key"], reader.state()["key"]);
        assert_eq!(face["frames"], icon.frames().len());
        assert_eq!(face["delay_ms"], icon.frames()[0].delay_ms);
        // Only Windows draws text.
        let moves = icon.frames().len() > 1;
        assert_eq!(moves, cfg!(windows), "a long title moves");

        // Width and height as the head of a PNG has them.
        let size = |name: &str| {
            let file = decode_base64(face[name].as_str().unwrap()).unwrap();
            let number = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap());
            (number(16), number(20))
        };
        assert_eq!(size("whole"), (SIDE, SIDE));
        assert_eq!(size("strip"), (188, 30 * icon.frames().len() as u32));

        // Outside of the title nothing changes, so the first picture and the strip are enough.
        let [left, top, right, bottom] = SONG_TITLE.map(|n| n as usize);
        let first = icon.frames()[0].frame.bytes();
        for frame in icon.frames() {
            for (at, (a, b)) in frame.frame.bytes().iter().zip(first).enumerate() {
                let (x, y) = (at / 4 % SIDE as usize, at / 4 / SIDE as usize);
                assert!(a == b || (left..right).contains(&x) && (top..bottom).contains(&y));
            }
        }
        // The cover is in the middle of the upper half.
        assert_ne!(first[(60 * 240 + 90) * 4], first[(60 * 240 + 150) * 4]);
    }

    #[test]
    fn a_title_that_stands_still_is_one_picture() {
        let reader = NowPlayingReader::new(true);
        assert_eq!(reader.face("off", None).unwrap()["frames"], 1);
        assert_eq!(reader.face("quick", None).unwrap_err().0, 400);
    }
}
