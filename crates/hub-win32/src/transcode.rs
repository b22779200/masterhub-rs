//! Turns a film that browsers cannot play into a small MP4, with what Windows itself can decode.
use std::path::Path;

/// Longer films are cut off here: only a short part is ever used.
pub const MAX_SECONDS: u64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscodeError {
    /// Windows has nothing that reads this kind of film, or the file is damaged.
    Unreadable,
    /// This Windows comes without its media features, or this is not Windows.
    Unavailable,
    /// Reading worked, but writing the result did not.
    Failed,
}

/// Both paths have to be absolute. No sound, and at most 640 pixels on the longer side.
#[cfg(windows)]
pub fn to_small_mp4(input: &Path, output: &Path) -> Result<(), TranscodeError> {
    use windows::core::HSTRING;
    use windows::Foundation::TimeSpan;
    use windows::Media::MediaProperties::{MediaEncodingProfile, VideoEncodingQuality};
    use windows::Media::Transcoding::{MediaTranscoder, TranscodeFailureReason};
    use windows::Storage::{CreationCollisionOption, StorageFile, StorageFolder};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use TranscodeError::{Failed, Unavailable, Unreadable};

    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: matches the successful call below, on the same thread.
                unsafe { CoUninitialize() }
            }
        }
    }
    // SAFETY: no arguments that could be wrong; undone by the guard, after everything below.
    let _com = Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok());

    let small = || -> windows::core::Result<Result<(), TranscodeError>> {
        let source = StorageFile::GetFileFromPathAsync(&HSTRING::from(input))?.get()?;
        let film = source.Properties()?.GetVideoPropertiesAsync()?.get()?;
        let (mut width, mut height) = (film.Width()?, film.Height()?);
        if width == 0 || height == 0 {
            // Windows keeps no such notes for every kind of film, but can look into the film itself.
            let own = MediaEncodingProfile::CreateFromFileAsync(&source)?.get()?;
            let video = own.Video()?;
            (width, height) = (video.Width()?, video.Height()?);
        }
        if width == 0 || height == 0 {
            return Ok(Err(Unreadable));
        }
        let shrink = (640.0 / f64::from(width.max(height))).min(1.0);
        // Encoders take even sizes only.
        let even = |side: u32| (((f64::from(side) * shrink) / 2.0).round() as u32 * 2).max(64);
        let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Vga)?;
        profile.SetAudio(None)?;
        let video = profile.Video()?;
        video.SetWidth(even(width))?;
        video.SetHeight(even(height))?;
        video.SetBitrate(3_000_000)?;

        let folder = output.parent().unwrap_or(output);
        let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(folder))?.get()?;
        let name = HSTRING::from(output.file_name().unwrap_or_default());
        let target = folder
            .CreateFileAsync(&name, CreationCollisionOption::ReplaceExisting)?
            .get()?;
        let transcoder = MediaTranscoder::new()?;
        transcoder.SetAlwaysReencode(true)?;
        // With the help of the graphics card it failed on some computers, and small films need none.
        transcoder.SetHardwareAccelerationEnabled(false)?;
        if let Ok(v) = std::env::var("HW") {
            transcoder.SetHardwareAccelerationEnabled(v == "1")?;
        }
        let ticks = |seconds: u64| seconds as i64 * 10_000_000;
        if film.Duration()?.Duration > ticks(MAX_SECONDS) {
            transcoder.SetTrimStopTime(TimeSpan {
                Duration: ticks(MAX_SECONDS),
            })?;
        }
        let ready = transcoder
            .PrepareFileTranscodeAsync(&source, &target, &profile)?
            .get()?;
        if !ready.CanTranscode()? {
            return Ok(Err(match ready.FailureReason()? {
                TranscodeFailureReason::InvalidProfile => Failed,
                _ => Unreadable,
            }));
        }
        ready.TranscodeAsync()?.get()?;
        Ok(Ok(()))
    };
    const CLASS_NOT_REGISTERED: i32 = 0x8004_0154_u32 as i32;
    const NOT_FOUND: i32 = 0x8007_007E_u32 as i32;
    small().unwrap_or_else(|error| {
        Err(match error.code().0 {
            CLASS_NOT_REGISTERED | NOT_FOUND => Unavailable,
            _ => Unreadable,
        })
    })
}

#[cfg(not(windows))]
pub fn to_small_mp4(_: &Path, _: &Path) -> Result<(), TranscodeError> {
    Err(TranscodeError::Unavailable)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [name, &(body.len() as u32).to_le_bytes()[..], body].concat()
    }
    fn list(kind: &[u8; 4], parts: &[Vec<u8>]) -> Vec<u8> {
        chunk(b"LIST", &[&kind[..], &parts.concat()].concat())
    }
    fn numbers(all: &[u32]) -> Vec<u8> {
        all.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    /// Two seconds of an uncompressed film, which no browser plays.
    fn avi() -> Vec<u8> {
        let (width, height, fps, frames) = (160u32, 120u32, 10u32, 20u32);
        let size = width * height * 3;
        let main = [1_000_000 / fps, size * fps, 0, 0x10, frames, 0, 1, size];
        let main = [numbers(&main), numbers(&[width, height, 0, 0, 0, 0])].concat();
        let stream = [0, 0, 0, 1, fps, 0, frames, size, u32::MAX, size, 0];
        let stream = [&b"vidsDIB "[..], &numbers(&stream)].concat();
        let stream = [stream, numbers(&[width | height << 16])].concat();
        let format = numbers(&[40, width, height, 1 | 24 << 16, 0, size, 0, 0, 0, 0]);
        let head = [chunk(b"strh", &stream), chunk(b"strf", &format)];
        let head = list(b"hdrl", &[chunk(b"avih", &main), list(b"strl", &head)]);
        let picture = |n: u32| chunk(b"00db", &vec![(n * 12) as u8; size as usize]);
        let pictures: Vec<_> = (0..frames).map(picture).collect();
        let entry = |n: u32| [&b"00db"[..], &numbers(&[0x10, 4 + n * (size + 8), size])].concat();
        let index: Vec<u8> = (0..frames).flat_map(entry).collect();
        let body = [head, list(b"movi", &pictures), chunk(b"idx1", &index)].concat();
        chunk(b"RIFF", &[&b"AVI "[..], &body].concat())
    }

    #[test]
    fn a_film_that_browsers_cannot_play_becomes_an_mp4() {
        let folder = std::env::temp_dir().join(format!("masterhub-film-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (input, output) = (folder.join("in.avi"), folder.join("out.mp4"));
        std::fs::write(&input, avi()).unwrap();
        let result = to_small_mp4(&input, &output);
        let made = std::fs::read(&output).unwrap_or_default();
        std::fs::write(&input, b"this is not a film at all").unwrap();
        let wrong = to_small_mp4(&input, &folder.join("no.mp4"));
        std::fs::remove_dir_all(&folder).unwrap();
        if result == Err(TranscodeError::Unavailable) {
            eprintln!("skipped: this Windows has no media features");
            return;
        }
        assert_eq!(result, Ok(()));
        assert_eq!(made.get(4..8), Some(&b"ftyp"[..]));
        assert_eq!(wrong, Err(TranscodeError::Unreadable));
    }
}
