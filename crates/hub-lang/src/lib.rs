//! The languages of everything that people read. The texts are in `app/lang`, one file for each
//! language, and the console in the browser uses the same files.
//!
//! The code says everything in Traditional Chinese, and that text is also the key in the files.
//! What a file does not have is shown in English. `text` holds sentences; `keys` holds the short
//! names that have to fit on a key.
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// What the code itself is written in.
pub const ORIGINAL: &str = "zh-Hant";
const ENGLISH: usize = 1;
const FILES: [(&str, &str); 5] = [
    (ORIGINAL, include_str!("../../../app/lang/zh-Hant.json")),
    ("en", include_str!("../../../app/lang/en.json")),
    ("zh-Hans", include_str!("../../../app/lang/zh-Hans.json")),
    ("ja", include_str!("../../../app/lang/ja.json")),
    ("de", include_str!("../../../app/lang/de.json")),
];

struct Table {
    name: String,
    text: HashMap<String, String>,
    keys: HashMap<String, String>,
}

fn table(at: usize) -> &'static Table {
    static TABLES: [OnceLock<Table>; FILES.len()] = [const { OnceLock::new() }; FILES.len()];
    TABLES[at].get_or_init(|| {
        let file: Value = serde_json::from_str(FILES[at].1).unwrap_or_default();
        let part = |name: &str| {
            let all = file[name].as_object().into_iter().flatten();
            all.filter_map(|(key, text)| Some((key.clone(), text.as_str()?.to_owned())))
                .collect()
        };
        Table {
            name: file["name"].as_str().unwrap_or(FILES[at].0).to_owned(),
            text: part("text"),
            keys: part("keys"),
        }
    })
}

static NOW: AtomicUsize = AtomicUsize::new(0);

fn now() -> usize {
    NOW.load(Ordering::Relaxed)
}
fn position(code: &str) -> Option<usize> {
    FILES.iter().position(|(known, _)| *known == code)
}

/// The code of the language in use, such as `zh-Hant`.
pub fn current() -> &'static str {
    FILES[now()].0
}

/// False, and nothing changes, if there is no such language.
pub fn choose(code: &str) -> bool {
    let at = position(code);
    if let Some(at) = at {
        NOW.store(at, Ordering::Relaxed);
    }
    at.is_some()
}

/// The code and the own name of every language.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    (0..FILES.len()).map(|at| (FILES[at].0, table(at).name.as_str()))
}

/// The language for somebody whose computer uses this one, such as `de-AT`.
pub fn nearest(locale: &str) -> &'static str {
    let locale = locale.to_ascii_lowercase().replace('_', "-");
    let mut parts = locale.split('-');
    match parts.next().unwrap_or_default() {
        "zh" if parts.any(|part| matches!(part, "hant" | "tw" | "hk" | "mo")) => ORIGINAL,
        "zh" => "zh-Hans",
        first => FILES
            .iter()
            .find(|(code, _)| *code == first)
            .map_or(FILES[ENGLISH].0, |(code, _)| *code),
    }
}

type Part = fn(&Table) -> &HashMap<String, String>;

fn find(at: usize, part: Part, text: &'static str) -> &'static str {
    if at == 0 {
        return text;
    }
    let of = |at| part(table(at)).get(text).map(String::as_str);
    of(at).or_else(|| of(ENGLISH)).unwrap_or(text)
}

/// The text in the language in use.
pub fn tr(text: &'static str) -> &'static str {
    find(now(), |table| &table.text, text)
}

/// The short name for a key in the language in use.
pub fn key(text: &'static str) -> &'static str {
    find(now(), |table| &table.keys, text)
}

/// Like [`tr`], for a text with places such as `{0}`. `{0|step|steps}` is the first word if that
/// value is 1, and the second one otherwise.
pub fn fill(text: &'static str, values: &[&dyn Display]) -> String {
    put(tr(text), values)
}

/// [`tr`] in a language of its own, whichever is in use.
pub fn tr_in(code: &str, text: &'static str) -> &'static str {
    find(position(code).unwrap_or(0), |table| &table.text, text)
}

/// [`fill`] in a language of its own.
pub fn fill_in(code: &str, text: &'static str, values: &[&dyn Display]) -> String {
    put(tr_in(code, text), values)
}

fn put(text: &str, values: &[&dyn Display]) -> String {
    let mut done = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        done += before;
        let Some((place, next)) = after.split_once('}') else {
            return done + "{" + after;
        };
        let mut parts = place.split('|');
        let number = parts.next().and_then(|n| n.parse::<usize>().ok());
        let value = number.and_then(|n| values.get(n)).map(|v| v.to_string());
        match (value, parts.next(), parts.next()) {
            (Some(value), Some(one), Some(more)) => done += if value == "1" { one } else { more },
            (Some(value), ..) => done += &value,
            (None, ..) => done = done + "{" + place + "}",
        }
        rest = next;
    }
    done + rest
}

/// Everything that the console needs: what is missing is in English already.
pub fn texts(code: &str) -> Option<Value> {
    let at = position(code)?;
    let merged = |part: Part| -> Map<String, Value> {
        let own = part(table(at)).iter();
        let english = part(table(ENGLISH)).iter().filter(|_| at != 0);
        let all = english.chain(own);
        all.map(|(key, text)| (key.clone(), json!(text))).collect()
    };
    Some(
        json!({"code": code, "text": merged(|table| &table.text), "keys": merged(|table| &table.keys)}),
    )
}

/// The name that the program itself gave a key in one language, in another one. `first`: what it
/// would be called, because two names can be the same in one language. `None` for all other names,
/// which belong to the user.
pub fn renamed(label: &str, first: &str, from: &str, to: &str) -> Option<String> {
    let (from, to) = (position(from)?, position(to)?);
    let says = |at: usize, text: &str| -> Option<String> {
        let of = |at: usize| table(at).keys.get(text).cloned();
        if at == 0 {
            return Some(text.to_owned());
        }
        of(at).or_else(|| of(ENGLISH))
    };
    let mut all: Vec<_> = table(ENGLISH).keys.keys().map(String::as_str).collect();
    all.sort_unstable();
    let mut known = std::iter::once(first).chain(all);
    let text = known.find(|text| !text.contains('{') && says(from, text).as_deref() == Some(label));
    says(to, text?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Every place, how often it is there, and the HTML in a text.
    fn shape(text: &str) -> (BTreeSet<String>, Vec<String>) {
        let mut places = BTreeSet::new();
        for part in text.split('{').skip(1) {
            let place = part.split('}').next().unwrap();
            places.insert(place.split('|').next().unwrap().to_owned());
        }
        let tags = text.split('<').skip(1);
        let mut tags: Vec<_> = tags
            .map(|tag| tag.split(['>', ' ']).next().unwrap().to_owned())
            .collect();
        tags.sort();
        (places, tags)
    }

    #[test]
    fn every_language_has_every_text_with_the_same_places() {
        let of = |at: usize, part: Part| part(table(at));
        let parts: [(&str, Part); 2] = [("text", |t| &t.text), ("keys", |t| &t.keys)];
        let mut wrong = Vec::new();
        for (part_name, part) in parts {
            let english: BTreeSet<_> = of(ENGLISH, part).keys().collect();
            assert!(english.len() > 60, "{part_name}");
            for (at, (code, _)) in FILES.iter().enumerate().skip(1) {
                let own: BTreeSet<_> = of(at, part).keys().collect();
                for key in english.symmetric_difference(&own) {
                    wrong.push(format!("{code} {part_name}: not in both files: {key}"));
                }
                for (key, text) in of(at, part) {
                    if shape(key) != shape(text) || text.trim().is_empty() || text.contains('"') {
                        wrong.push(format!("{code} {part_name}: {key} -> {text}"));
                    }
                    if part_name == "keys" && text.chars().count() > 12 {
                        wrong.push(format!("{code}: too long for a key: {text}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn values_go_to_their_places() {
        assert_eq!(put("{1} of {0}", &[&3, &"a"]), "a of 3");
        assert_eq!(put("{0} {0|step|steps}", &[&1]), "1 step");
        assert_eq!(put("{0} {0|step|steps}", &[&2]), "2 steps");
        assert_eq!(put("{7} {x} {", &[&2]), "{7} {x} {");
        // What a value says is never looked at again.
        assert_eq!(put("{0}{1}", &[&"{1}", &"b"]), "{1}b");
    }

    #[test]
    fn a_computer_gets_the_nearest_language() {
        for (locale, code) in [
            ("zh-TW", "zh-Hant"),
            ("zh-Hant-HK", "zh-Hant"),
            ("zh-CN", "zh-Hans"),
            ("zh", "zh-Hans"),
            ("ja-JP", "ja"),
            ("de_AT", "de"),
            ("en-GB", "en"),
            ("fr-FR", "en"),
            ("", "en"),
        ] {
            assert_eq!(nearest(locale), code, "{locale}");
        }
        assert_eq!(all().count(), 5);
        assert!(!choose("xx") && texts("xx").is_none());
    }

    #[test]
    fn only_names_of_the_program_follow_the_language() {
        let to = |label: &str, from, to| renamed(label, "播放", from, to);
        let english = to("播放", "zh-Hant", "en").unwrap();
        assert_ne!(english, "播放");
        assert_eq!(to(&english, "en", "zh-Hant").as_deref(), Some("播放"));
        assert_eq!(to("我自己取的", "zh-Hant", "en"), None);
    }
}
