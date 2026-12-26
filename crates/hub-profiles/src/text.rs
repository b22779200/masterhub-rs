//! Words for the user, and safe display of words from a file.

use serde::Serialize;
use std::fmt::Display;

/// The same sentence in both languages that a review was first written in, and in the one in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalizedText {
    pub zh_tw: String,
    pub en: String,
    /// In the language that the user has chosen.
    pub text: String,
}

/// Which of the three texts is being written.
#[derive(Clone, Copy)]
pub(crate) enum Tongue {
    Chinese,
    English,
    Chosen,
}

impl Tongue {
    /// `{0}` stands for the first value.
    pub fn say(self, zh: &'static str, en: &'static str, values: &[&dyn Display]) -> String {
        match self {
            Self::Chinese => hub_lang::fill_in(hub_lang::ORIGINAL, zh, values),
            Self::English => hub_lang::fill_in(hub_lang::ORIGINAL, en, values),
            Self::Chosen => hub_lang::fill(zh, values),
        }
    }
    pub fn of(self, text: &LocalizedText) -> &str {
        match self {
            Self::Chinese => &text.zh_tw,
            Self::English => &text.en,
            Self::Chosen => &text.text,
        }
    }
}

impl LocalizedText {
    pub(crate) fn new(zh: &'static str, en: &'static str) -> Self {
        Self::each(|tongue| tongue.say(zh, en, &[]))
    }
    pub(crate) fn each(write: impl Fn(Tongue) -> String) -> Self {
        Self {
            zh_tw: write(Tongue::Chinese),
            en: write(Tongue::English),
            text: write(Tongue::Chosen),
        }
    }
}

/// Longest text from a file in one line of the review.
const MAX_SHOWN_CHARS: usize = 200;

/// One line of text from an untrusted file, so that it cannot disguise itself.
///
/// Runs of blanks become one space, so they cannot push a part out of view. Characters that
/// are invisible or reverse the reading direction become `U+FFFD`. When text is cut, the
/// number of missing characters is shown.
pub(crate) fn plain(text: &str) -> String {
    let mut shown = String::new();
    for word in text.split_whitespace() {
        if !shown.is_empty() {
            shown.push(' ');
        }
        shown.extend(
            word.chars()
                .map(|c| if is_deceptive(c) { '\u{FFFD}' } else { c }),
        );
    }
    let total = shown.chars().count();
    if total > MAX_SHOWN_CHARS {
        let kept: String = shown.chars().take(MAX_SHOWN_CHARS).collect();
        return format!("{kept}… (+{})", total - MAX_SHOWN_CHARS);
    }
    shown
}

/// `U+200D` stays, because emoji are joined with it.
pub(crate) fn is_deceptive(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{AD}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{180E}' | '\u{200B}' | '\u{200C}'
            | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
            | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}' | '\u{E0000}'..='\u{E007F}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_from_a_file_cannot_disguise_itself() {
        assert_eq!(plain("  tool.exe\r\n\t   --wipe "), "tool.exe --wipe");
        assert_eq!(plain("photo\u{202E}gpj.exe"), "photo\u{FFFD}gpj.exe");
        assert_eq!(plain("👩\u{200D}💻 直播"), "👩\u{200D}💻 直播");
        let long = plain(&format!("{}!", "字".repeat(MAX_SHOWN_CHARS)));
        assert!(long.ends_with("字… (+1)"), "{long}");
    }
}
