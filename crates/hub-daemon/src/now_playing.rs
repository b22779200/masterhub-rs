//! Cached Windows "Now Playing" reader for the screen dial (M131E) and web console preview.

use crate::preview::encode_base64;
use hub_win32::media::{self, NowPlaying};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const REFRESH_PACE: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
struct Cached {
    checked: Option<Instant>,
    track: Option<NowPlaying>,
}

/// Polls Windows GSMTC at most once every 2 seconds; returns a demo track in virtual mode.
pub struct NowPlayingReader {
    simulated: bool,
    cache: Arc<Mutex<Cached>>,
}

impl NowPlayingReader {
    pub fn new(simulated: bool) -> Self {
        Self {
            simulated,
            cache: Arc::default(),
        }
    }

    pub fn current(&self) -> Option<NowPlaying> {
        if self.simulated {
            return Some(NowPlaying {
                title: "MasterHUB 示範曲目".to_string(),
                artist: "Demo Artist".to_string(),
                playing: true,
                thumbnail: None,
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
