//! Second line of defence for exported text.
//!
//! No action has a field for a password, token or path. This module covers the case where
//! someone typed one into a name or message field anyway.

/// Replaces the whole text when any part of it looks private.
pub const REDACTED: &str = "<redacted>";

const LONG_TOKEN_CHARS: usize = 24;

const PRIVATE_MARKERS: [&str; 11] = [
    "file:",
    "obsws://",
    "obswss://",
    "oauth:",
    "bearer ",
    "password=",
    "password:",
    "token=",
    "token:",
    "secret=",
    "secret:",
];

pub(crate) fn public_text(text: &str) -> String {
    if looks_private(text) {
        REDACTED.to_string()
    } else {
        text.to_string()
    }
}

fn looks_private(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    PRIVATE_MARKERS.iter().any(|marker| lower.contains(marker))
        || has_drive_path(lower.as_bytes())
        || lower
            .split(|c: char| c.is_whitespace() || "\"'`()[]{}<>=,;|".contains(c))
            .any(is_local_path)
        || lower
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .any(is_long_token)
}

/// `c:\` or `c:/`, but not the end of `https://`.
fn has_drive_path(lower: &[u8]) -> bool {
    lower.windows(3).enumerate().any(|(i, w)| {
        w[0].is_ascii_lowercase()
            && w[1] == b':'
            && matches!(w[2], b'\\' | b'/')
            && (i == 0 || !lower[i - 1].is_ascii_alphanumeric())
    })
}

/// `/etc/x`, `~/x`, `\\server\share` or `appdata\roaming\x`, but not a chat command like `/me`.
fn is_local_path(word: &str) -> bool {
    word.starts_with("~/")
        || word
            .strip_prefix('/')
            .is_some_and(|rest| rest.contains('/'))
        || word.matches('\\').count() >= 2
}

/// Long runs that mix letters and digits are far more often keys than names.
fn is_long_token(word: &str) -> bool {
    word.len() >= LONG_TOKEN_CHARS
        && word.bytes().any(|b| b.is_ascii_digit())
        && word.bytes().any(|b| b.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_paths_and_credentials() {
        for text in [
            "C:\\Users\\example\\obs.json",
            "scene d:/obs/basic.ini",
            "AppData\\Roaming\\obs-studio",
            "\\\\server\\share",
            "/home/example/.config/obs",
            "path=/etc/obs/config",
            "~/obs",
            "file:///tmp/x",
            "obsws://127.0.0.1:4455/pass",
            "OAuth:abc",
            "Authorization: Bearer abc",
            "password: hunter2",
            "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3",
        ] {
            assert_eq!(public_text(text), REDACTED, "{text}");
        }
    }

    #[test]
    fn keeps_ordinary_names_and_messages() {
        for text in [
            "",
            "Scene 12",
            "開場畫面",
            "Mic/Aux",
            "/me waves",
            "BRB / Lunch",
            "¯\\_(ツ)_/¯",
            "https://example.com/a/b?v=abc123",
            "OBSBasic.StartStreaming",
            "OBS_KEY_F13",
            "16:9/4K",
        ] {
            assert_eq!(public_text(text), text);
        }
    }
}
