//! Last look at a file before it is shared. Works on plain JSON text, so it also covers
//! fields that the sanitisers of the other crates do not know.
//!
//! It recognises patterns. A name or password without any sign of what it is stays unnoticed,
//! and a harmless text that looks like a key is masked. When unsure it removes more.

use hub_macros::scrub_user_paths;
use serde::Serialize;
use serde_json::Value;
use std::ops::Range;

const REDACTED: &str = hub_integrations::REDACTED;
const PATH: &str = "<path>";
const USER: &str = "<user>";
const DEVICE: &str = "<device>";

/// How many places were masked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct ScanCounts {
    /// Home directories, folders on a drive and network shares.
    pub personal_paths: usize,
    /// Passwords, tokens and login parts of addresses.
    pub credentials: usize,
    pub usb_paths: usize,
}

impl ScanCounts {
    pub fn total(&self) -> usize {
        self.personal_paths + self.credentials + self.usb_paths
    }

    pub(crate) fn add(&mut self, other: Self) {
        self.personal_paths += other.personal_paths;
        self.credentials += other.credentials;
        self.usb_paths += other.usb_paths;
    }
}

/// Masks every text and key in the tree.
pub(crate) fn clean_value(value: &mut Value, counts: &mut ScanCounts) {
    match value {
        Value::String(text) => *text = clean_text(text, counts),
        Value::Array(items) => {
            // `["--password", "example"]`: the value is in the next argument.
            let mut value_of_flag = false;
            for item in items {
                let is_flag = item.as_str().is_some_and(is_secret_flag);
                if value_of_flag && !item.as_str().is_some_and(|text| text.starts_with('-')) {
                    hide(item, counts);
                }
                clean_value(item, counts);
                value_of_flag = is_flag;
            }
        }
        Value::Object(map) => {
            for (key, mut item) in std::mem::take(map) {
                if is_secret_name(&key) {
                    hide(&mut item, counts);
                }
                clean_value(&mut item, counts);
                map.insert(clean_text(&key, counts), item);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn hide(value: &mut Value, counts: &mut ScanCounts) {
    let nothing_there = match value {
        Value::Null | Value::Bool(_) => true,
        Value::String(text) => text.is_empty() || text == REDACTED,
        _ => false,
    };
    if !nothing_there {
        *value = REDACTED.into();
        counts.credentials += 1;
    }
}

pub(crate) fn clean_text(text: &str, counts: &mut ScanCounts) -> String {
    let mut found = ScanCounts::default();
    let clean = clean_visible(text, &mut found);
    if found.total() > 0 {
        counts.add(found);
        return clean;
    }
    // `C:%5CUsers%5C…`: the parts cannot be told apart safely, so the whole text goes.
    if let Some(decoded) = percent_decoded(text) {
        clean_visible(&decoded, &mut found);
        if found.total() > 0 {
            counts.add(found);
            return REDACTED.to_string();
        }
    }
    clean
}

fn clean_visible(text: &str, counts: &mut ScanCounts) -> String {
    let text = mask(text, usb_paths(text), DEVICE, &mut counts.usb_paths);
    let scrubbed = scrub_user_paths(&text);
    counts.personal_paths += usize::from(scrubbed != text);
    let text = shorten_paths(&scrubbed, &mut counts.personal_paths);
    mask(&text, credentials(&text), REDACTED, &mut counts.credentials)
}

/// Replaces all ranges. Overlapping ones count once.
fn mask(text: &str, mut ranges: Vec<Range<usize>>, with: &str, count: &mut usize) -> String {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for range in ranges {
        if range.start >= copied {
            out.push_str(&text[copied..range.start]);
            out.push_str(with);
            *count += 1;
        }
        copied = copied.max(range.end);
    }
    out.push_str(&text[copied..]);
    out
}

// ---- USB ----

fn usb_paths(text: &str) -> Vec<Range<usize>> {
    words(text, |c| c.is_whitespace() || "\"'`,;()<>|".contains(c))
        .filter(|range| {
            let lower = text[range.clone()].to_ascii_lowercase();
            let is_instance = ["hid#", "usb#", "usbstor"]
                .iter()
                .any(|sign| lower.contains(sign))
                && lower.matches(['#', '\\']).count() >= 2;
            is_instance
                || (lower.contains("vid_") && lower.contains("pid_"))
                || lower.starts_with("usb\\")
                || lower.starts_with("hid\\")
        })
        .collect()
}

// ---- Paths ----

/// Turns `D:\private\tool.exe` and `\\server\private\tool.exe` into `<path>\tool.exe`.
fn shorten_paths(text: &str, count: &mut usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    while let Some((start, first_folder)) = next_path(text, at) {
        let end = path_end(text, first_folder);
        let folders: Vec<&str> = text[first_folder..end]
            .split(['\\', '/'])
            .filter(|part| !part.is_empty())
            .collect();
        let on_a_drive = !text[start..].starts_with('\\');
        if folders.len() < 2 || (on_a_drive && is_same_on_every_computer(&folders)) {
            at = first_folder;
            continue;
        }
        let name_at = text[..end].rfind(['\\', '/']).map_or(end, |pos| pos + 1);
        out.push_str(&text[copied..start]);
        out.push_str(PATH);
        out.push('\\');
        out.push_str(&text[name_at..end]);
        *count += 1;
        copied = end;
        at = end;
    }
    out.push_str(&text[copied..]);
    out
}

/// Start of the next path at or after `from`, and where its first folder begins.
fn next_path(text: &str, from: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let is_separator = |index: usize| matches!(bytes.get(index), Some(b'\\' | b'/'));
    (from..bytes.len()).find_map(|start| {
        let before = start.checked_sub(1).map(|index| bytes[index]);
        let folder = if bytes[start].is_ascii_alphabetic()
            && bytes.get(start + 1) == Some(&b':')
            && is_separator(start + 2)
            && !before.is_some_and(|b| b.is_ascii_alphanumeric())
        {
            start + 2
        } else if bytes[start..].starts_with(b"\\\\")
            && before.is_none_or(|b| b.is_ascii_whitespace() || b"\"'`=(,;[".contains(&b))
        {
            // Also `\\?\` and `\\.\`, which lead to a path or device on this computer.
            start
                + if matches!(&bytes[start + 2..], [b'?' | b'.', b'\\', ..]) {
                    3
                } else {
                    1
                }
        } else {
            return None;
        };
        let skipped = bytes[folder..]
            .iter()
            .take_while(|b| matches!(b, b'\\' | b'/'))
            .count();
        Some((start, folder + skipped))
    })
}

/// A path can hold blanks, so it goes on to a character that no file name can have.
fn path_end(text: &str, start: usize) -> usize {
    let mut end = start;
    loop {
        let rest = &text[end..];
        if let Some(mark) = [USER, PATH].iter().find(|mark| rest.starts_with(**mark)) {
            end += mark.len();
            continue;
        }
        match rest.chars().next() {
            Some(c) if !c.is_control() && !"\"<>|*?".contains(c) => end += c.len_utf8(),
            _ => return end,
        }
    }
}

/// Folders of Windows and of installed programs have the same names for everyone, and an
/// imported key needs them to find the program.
fn is_same_on_every_computer(folders: &[&str]) -> bool {
    let lower: Vec<String> = folders.iter().map(|f| f.to_ascii_lowercase()).collect();
    let lower: Vec<&str> = lower.iter().map(String::as_str).collect();
    !lower.contains(&"..")
        && matches!(
            lower.as_slice(),
            [
                "program files" | "program files (x86)" | "windows" | "programdata",
                ..
            ] | ["users", USER]
                | ["users", USER, "appdata", ..]
        )
}

// ---- Credentials ----

const SECRET_WORDS: [&str; 20] = [
    "password",
    "passwd",
    "passphrase",
    "passcode",
    "pwd",
    "token",
    "secret",
    "credential",
    "credentials",
    "api_key",
    "api-key",
    "apikey",
    "access_key",
    "access-key",
    "private_key",
    "private-key",
    "authorization",
    "auth",
    "密碼",
    "權杖",
];

/// `obs-password`, `accessToken` or `API_KEY`, but not `token_count`.
fn is_secret_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    SECRET_WORDS.iter().any(|word| name.ends_with(word)) || name.ends_with("accesskey")
}

fn is_secret_flag(argument: &str) -> bool {
    argument
        .strip_prefix(['-', '/'])
        .is_some_and(|name| !name.contains(char::is_whitespace) && is_secret_name(name))
}

fn credentials(text: &str) -> Vec<Range<usize>> {
    let lower = text.to_ascii_lowercase();
    let mut ranges = Vec::new();
    for word in SECRET_WORDS {
        for (at, _) in lower.match_indices(word) {
            ranges.extend(value_after(text, at, at + word.len()));
        }
    }
    for (at, sign) in lower.match_indices("bearer ") {
        ranges.extend(next_value(text, at + sign.len()));
    }
    for (at, sign) in lower.match_indices("://") {
        let start = at + sign.len();
        let rest = &text[start..];
        // OBS puts the password behind the address: `obsws://host:port/password`.
        if lower[..at].ends_with("obsws") || lower[..at].ends_with("obswss") {
            ranges.extend(next_value(text, start));
            continue;
        }
        let host_end = rest
            .find(|c: char| c.is_whitespace() || "/?#\"'".contains(c))
            .unwrap_or(rest.len());
        if let Some(login_end) = rest[..host_end].rfind('@') {
            ranges.extend(unless_masked(text, start..start + login_end));
        }
    }
    ranges.extend(
        words(text, |c| {
            !(c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
        .filter(|range| looks_like_a_key(&text[range.clone()])),
    );
    ranges
}

/// The value in `word=value`, `word: "value"` or `--word value`.
fn value_after(text: &str, word_start: usize, word_end: usize) -> Option<Range<usize>> {
    let rest = &text[word_end..];
    let after_name = rest.trim_start_matches(['"', '\'', ' ']);
    if let Some(value) = after_name.strip_prefix([':', '=', '：']) {
        return next_value(text, text.len() - value.len());
    }
    let is_flag = text[..word_start]
        .rsplit(char::is_whitespace)
        .next()
        .is_some_and(|argument| argument.starts_with(['-', '/']));
    if is_flag && rest.starts_with(' ') && !after_name.starts_with('-') {
        return next_value(text, word_end);
    }
    None
}

fn next_value(text: &str, from: usize) -> Option<Range<usize>> {
    let rest = &text[from..];
    let value = rest.trim_start_matches([' ', '=']);
    let start = text.len() - value.len();
    if let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        let len = value[1..].find(quote).unwrap_or(value.len() - 1);
        return unless_masked(text, start + 1..start + 1 + len);
    }
    let end_of = |from: usize| {
        text[from..]
            .find(|c: char| c.is_whitespace() || "\"'&;,)]}".contains(c))
            .map_or(text.len(), |len| from + len)
    };
    let mut end = end_of(start);
    // `Authorization: Basic abc` has the kind of login in front of the value.
    let kind = text[start..end].to_ascii_lowercase();
    if matches!(kind.as_str(), "basic" | "bearer" | "digest" | "token") {
        let login = text[end..].trim_start();
        end = end_of(text.len() - login.len());
    }
    unless_masked(text, start..end)
}

fn unless_masked(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let value = &text[range.clone()];
    (!value.is_empty() && value != REDACTED).then_some(range)
}

/// A long run that mixes letters and digits. `Scene-2026-Winter-Opening` is a name: each of
/// its parts is a word or a number.
fn looks_like_a_key(run: &str) -> bool {
    const MIN_CHARS: usize = 24;
    let mixed = |part: &str| {
        part.bytes().any(|b| b.is_ascii_digit()) && part.bytes().any(|b| b.is_ascii_alphabetic())
    };
    run.len() >= MIN_CHARS && run.split(['-', '_']).any(mixed)
}

// ---- Helpers ----

fn words<'a>(
    text: &'a str,
    is_separator: impl Fn(char) -> bool + 'a,
) -> impl Iterator<Item = Range<usize>> + 'a {
    let start_of = move |word: &str| word.as_ptr() as usize - text.as_ptr() as usize;
    text.split(is_separator)
        .filter(|word| !word.is_empty())
        .map(move |word| start_of(word)..start_of(word) + word.len())
}

/// `None` when nothing in the text is percent-encoded.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match code {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    (out.len() < bytes.len()).then(|| String::from_utf8_lossy(&out).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The masked text, after checking that a second scan finds nothing more.
    fn cleaned(text: &str) -> (String, ScanCounts) {
        let mut counts = ScanCounts::default();
        let clean = clean_text(text, &mut counts);
        let mut again = ScanCounts::default();
        assert_eq!(clean_text(&clean, &mut again), clean);
        assert_eq!(again.total(), 0, "{text} -> {clean}");
        (clean, counts)
    }

    #[test]
    fn personal_paths_keep_only_the_file_name() {
        for (text, expected) in [
            ("D:\\Example Person\\tools\\a b.exe", "<path>\\a b.exe"),
            ("d:/example/x/", "<path>\\"),
            ("C:\\Users\\example\\Desktop\\a.exe", "<path>\\a.exe"),
            ("\\\\nas\\example\\a.exe", "<path>\\a.exe"),
            ("\\\\?\\D:\\example\\a.exe", "<path>\\a.exe"),
            ("\\\\\\\\nas\\\\example\\\\a", "<path>\\a"),
            ("run \"E:\\example\\a\" now", "run \"<path>\\a\" now"),
            ("工具D:\\王小明\\a.exe", "工具<path>\\a.exe"),
            ("file:///D:/example/a.html", "file:///<path>\\a.html"),
            ("C:\\Program Files\\..\\example\\a.exe", "<path>\\a.exe"),
            (
                "C:\\Windows\\notepad.exe D:\\example\\a.txt",
                "C:\\Windows\\notepad.exe <path>\\a.txt",
            ),
            ("D:%5Cexample%5Ca.txt", REDACTED),
        ] {
            let (clean, counts) = cleaned(text);
            assert_eq!(clean, expected, "{text}");
            assert!(counts.personal_paths > 0, "{text}");
        }
    }

    #[test]
    fn credentials_are_masked_and_their_names_kept() {
        for (text, expected) in [
            ("password=example", "password=<redacted>"),
            ("--obs-password example -x", "--obs-password <redacted> -x"),
            ("/token:example", "/token:<redacted>"),
            ("密碼：example", "密碼：<redacted>"),
            ("PWD = 'two words' x", "PWD = '<redacted>' x"),
            ("{\"apiKey\": \"example\"}", "{\"apiKey\": \"<redacted>\"}"),
            ("Authorization: Basic ZXg=", "Authorization: <redacted>"),
            ("Bearer example", "Bearer <redacted>"),
            ("oauth:example", "oauth:<redacted>"),
            ("obsws://127.0.0.1:4455/example", "obsws://<redacted>"),
            (
                "https://me:example@example.com/a",
                "https://<redacted>@example.com/a",
            ),
            (
                "https://example.com/?token=example&page=2",
                "https://example.com/?token=<redacted>&page=2",
            ),
            (
                "https://example.com/hooks/a1b2c3d4e5f6a7b8c9d0e1f2/x",
                "https://example.com/hooks/<redacted>/x",
            ),
        ] {
            let (clean, counts) = cleaned(text);
            assert_eq!(clean, expected);
            assert_eq!(counts.credentials, 1, "{text}");
        }
    }

    #[test]
    fn usb_paths_are_masked_whole() {
        let hid = concat!("\\\\?\\hi", "d#vid_2516&pid_0199#8&example&0&0000#{guid}");
        for (text, expected) in [
            (hid.to_string(), "<device>"),
            (format!("open {hid}, then"), "open <device>, then"),
            ("USB\\VID_2516&PID_0199\\EXAMPLE".to_string(), "<device>"),
            ("usb\\root_hub30\\4&example".to_string(), "<device>"),
        ] {
            let (clean, counts) = cleaned(&text);
            assert_eq!(clean, expected);
            assert_eq!(counts.usb_paths, 1);
        }
    }

    #[test]
    fn ordinary_text_stays() {
        for text in [
            "",
            "開場 / BRB",
            "Scene-2026-Winter-Opening-Night",
            "C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe",
            "C:/Windows/System32/notepad.exe",
            "C:\\Users\\<user>\\AppData\\Local\\Discord\\Update.exe",
            "C:\\tool.exe",
            "https://example.com/users/42?tokens=3#top",
            "https://example.com/%E5%A0%B4%E6%99%AF",
            "100% volume",
            "Author: example",
            "USB microphone",
            "USB#1 mic",
            "Ctrl",
            "¯\\_(ツ)_/¯",
            "\\",
            "a:",
        ] {
            assert_eq!(cleaned(text), (text.to_string(), ScanCounts::default()));
        }
    }

    /// Pieces that meet in odd ways must neither panic nor need more than one extra pass.
    #[test]
    fn odd_combinations_settle() {
        const PIECES: [&str; 26] = [
            "C:\\",
            "D:/",
            "\\\\",
            "\\?\\",
            "Users\\",
            "/home/",
            "example",
            "王小明",
            " ",
            "\u{3000}",
            "\"",
            "'",
            "password",
            "--token",
            ":",
            "=",
            "：",
            "Basic",
            "bearer ",
            "://",
            "@",
            "%5C",
            "obsws://",
            "<user>",
            "a1b2c3d4e5f6a7b8c9d0e1f2",
            "&",
        ];
        let mut state = 1u64;
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..8 {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                text.push_str(PIECES[(state >> 33) as usize % PIECES.len()]);
            }
            let mut clean = text.clone();
            for _ in 0..2 {
                clean = clean_text(&clean, &mut ScanCounts::default());
            }
            let mut left = ScanCounts::default();
            clean_text(&clean, &mut left);
            assert_eq!(left.total(), 0, "{text:?} -> {clean:?}");
        }
    }

    #[test]
    fn json_structure_shows_what_is_secret() {
        let mut value = json!({
            "password": "example",
            "accessToken": 123,
            "nested": { "secret": ["example"], "token_count": 5, "secret_empty": "" },
            "args": ["--api-key", "example", "--token", "--verbose", "keep"],
            "D:\\example\\key": 1,
        });
        let mut counts = ScanCounts::default();
        clean_value(&mut value, &mut counts);
        assert_eq!(
            value,
            json!({
                "password": REDACTED,
                "accessToken": REDACTED,
                "nested": { "secret": REDACTED, "token_count": 5, "secret_empty": "" },
                "args": ["--api-key", REDACTED, "--token", "--verbose", "keep"],
                "<path>\\key": 1,
            })
        );
        assert_eq!((counts.credentials, counts.personal_paths), (4, 1));
        let before = value.clone();
        clean_value(&mut value, &mut ScanCounts::default());
        assert_eq!(value, before);
    }
}
