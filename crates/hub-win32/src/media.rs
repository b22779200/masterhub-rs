//! Currently playing song title, artist, and album cover from Windows GSMTC
//! (`GlobalSystemMediaTransportControlsSessionManager`).
//!
//! Uses only the existing `windows` crate (MIT OR Apache-2.0) with strict size limits.

use serde::{Deserialize, Serialize};

/// Maximum bytes accepted for an album art thumbnail (2 MiB).
pub const MAX_THUMBNAIL_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Encoded image bytes (typically PNG or JPEG) from the active media session, if provided.
    #[serde(skip)]
    pub thumbnail: Option<Vec<u8>>,
}

/// Reads the current system media session (Spotify, YouTube in browser, Apple Music, etc.).
#[cfg(windows)]
pub fn current() -> Option<NowPlaying> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::{Buffer, InputStreamOptions};

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    let session = manager.GetCurrentSession().ok()?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;

    let title = props.Title().ok()?.to_string().trim().to_string();
    let artist = props
        .Artist()
        .ok()
        .map(|s| s.to_string().trim().to_string())
        .unwrap_or_default();
    if title.is_empty() && artist.is_empty() {
        return None;
    }

    let playing = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|info| info.PlaybackStatus().ok())
        .is_some_and(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);

    let thumbnail = props
        .Thumbnail()
        .ok()
        .and_then(|thumb| thumb.OpenReadAsync().ok()?.get().ok())
        .and_then(|stream| {
            let size = stream.Size().ok()?;
            if size == 0 || size as usize > MAX_THUMBNAIL_BYTES {
                return None;
            }
            let buf = Buffer::Create(size as u32).ok()?;
            let filled = stream
                .ReadAsync(&buf, size as u32, InputStreamOptions::None)
                .ok()?
                .get()
                .ok()?;
            let len = filled.Length().ok()? as usize;
            if len == 0 || len > MAX_THUMBNAIL_BYTES {
                return None;
            }
            let reader = windows::Storage::Streams::DataReader::FromBuffer(&filled).ok()?;
            let mut bytes = vec![0u8; len];
            reader.ReadBytes(&mut bytes).ok()?;
            Some(bytes)
        });

    Some(NowPlaying {
        title,
        artist,
        playing,
        thumbnail,
    })
}

#[cfg(not(windows))]
pub fn current() -> Option<NowPlaying> {
    None
}

/// Sends a media transport command directly via Windows GSMTC (works reliably for YT Music,
/// Spotify, Chrome/Edge PWAs even when unfocused). Returns `true` if a session handled it.
#[cfg(windows)]
pub fn send_command(command: &hub_actions::MediaCommand) -> bool {
    use hub_actions::MediaCommand;
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;

    if matches!(command, MediaCommand::VolumeMute) {
        return false;
    }

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return false;
    };
    let Ok(manager) = op.get() else {
        return false;
    };

    let try_session =
        |session: &windows::Media::Control::GlobalSystemMediaTransportControlsSession| -> bool {
            let res = match command {
                MediaCommand::PlayPause => session.TryTogglePlayPauseAsync(),
                MediaCommand::NextTrack => session.TrySkipNextAsync(),
                MediaCommand::PrevTrack => session.TrySkipPreviousAsync(),
                MediaCommand::Stop => session.TryStopAsync(),
                MediaCommand::VolumeMute => return false,
            };
            res.ok().and_then(|o| o.get().ok()).unwrap_or(false)
        };

    if let Ok(session) = manager.GetCurrentSession() {
        if try_session(&session) {
            return true;
        }
    }
    if let Ok(sessions) = manager.GetSessions() {
        if let Ok(count) = sessions.Size() {
            for i in 0..count {
                if let Ok(session) = sessions.GetAt(i) {
                    if try_session(&session) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[cfg(not(windows))]
pub fn send_command(_command: &hub_actions::MediaCommand) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_media_query_does_not_panic() {
        let _ = current();
    }
}
