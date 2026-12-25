//! Removes local user names from paths before a sequence or macro is shared.

use crate::MacroError;
use hub_actions::ActionKind;
use serde_json::Value;

const PLACEHOLDER: &str = "<user>";

/// Applies `ActionKind::sanitized_for_export`, then scrubs every remaining text field.
///
/// The second pass is needed because the first one only covers `LaunchApp` paths of the form
/// `\Users\name\`. Going through JSON also covers plugin payloads and any future action.
pub(crate) fn sanitize_action(action: &ActionKind) -> Result<ActionKind, MacroError> {
    let mut value = serde_json::to_value(action.sanitized_for_export())?;
    scrub_value(&mut value);
    Ok(serde_json::from_value(value)?)
}

fn scrub_value(value: &mut Value) {
    match value {
        Value::String(text) => *text = scrub_user_paths(text),
        Value::Array(items) => items.iter_mut().for_each(scrub_value),
        Value::Object(map) => {
            for (key, mut item) in std::mem::take(map) {
                scrub_value(&mut item);
                map.insert(scrub_user_paths(&key), item);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Replaces the user name in Windows, macOS and Linux home paths with `<user>`.
///
/// Handles any letter case, `\` and `/`, doubled separators, several paths in one string and
/// a path that ends at the user name. Web URLs are left alone. When it is unclear where a
/// name ends, more is removed rather than less.
pub fn scrub_user_paths(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    let mut out = String::with_capacity(raw.len());
    let mut copied = 0;
    let mut search = 0;

    while let Some(found) = lower[search..].find(['\\', '/']) {
        let separator = search + found;
        search = separator + 1;
        let Some(dir_len) = ["users", "home"]
            .iter()
            .find(|dir| lower[search..].starts_with(**dir))
            .map(|dir| dir.len())
        else {
            continue;
        };
        let after_dir = &raw[search + dir_len..];
        let name_and_rest = after_dir.trim_start_matches(['\\', '/']);
        if name_and_rest.len() == after_dir.len() || is_inside_web_url(&lower, separator) {
            continue;
        }
        let name_start = raw.len() - name_and_rest.len();
        let name_len = name_and_rest
            .find(|c: char| c.is_control() || "\\/:*?\"<>|".contains(c))
            .unwrap_or(name_and_rest.len());
        if name_len > 0 {
            out.push_str(&raw[copied..name_start]);
            out.push_str(PLACEHOLDER);
            copied = name_start + name_len;
        }
        search = name_start + name_len;
    }
    out.push_str(&raw[copied..]);
    out
}

/// True when the separator belongs to the path of an `http(s)://` URL, such as
/// `https://example.com/users/42`. A drive letter just before it means a local path.
fn is_inside_web_url(lower: &str, separator: usize) -> bool {
    let before = &lower[..separator];
    if before.ends_with(':') || lower[separator..].starts_with('\\') {
        return false;
    }
    // Splitting is safe with separators of several bytes, such as the full-width space.
    let token = before
        .rsplit(|c: char| c.is_whitespace() || "\"'<>|".contains(c))
        .next()
        .unwrap_or(before);
    token.contains("http://") || token.contains("https://")
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_actions::AudioTarget;
    use serde_json::json;

    #[test]
    fn scrubs_every_path_spelling() {
        for (raw, expected) in [
            ("C:\\Users\\example\\x.exe", "C:\\Users\\<user>\\x.exe"),
            ("c:\\uSERS\\Alice", "c:\\uSERS\\<user>"),
            ("C:/Users/example/x", "C:/Users/<user>/x"),
            ("C:\\\\Users\\\\example\\\\x", "C:\\\\Users\\\\<user>\\\\x"),
            ("C:\\Users\\John Smith\\x", "C:\\Users\\<user>\\x"),
            ("C:\\Users\\王小明\\x", "C:\\Users\\<user>\\x"),
            ("file:///C:/Users/example/x", "file:///C:/Users/<user>/x"),
            ("C:\\Users\\<user>\\x", "C:\\Users\\<user>\\x"),
            (
                "C:\\Users\\example\\a D:\\Users\\bob\\b",
                "C:\\Users\\<user>\\a D:\\Users\\<user>\\b",
            ),
        ] {
            assert_eq!(scrub_user_paths(raw), expected);
        }
        assert_eq!(
            scrub_user_paths("工具\u{3000}/home/example/x"),
            "工具\u{3000}/home/<user>/x"
        );
        assert_eq!(scrub_user_paths("/home/example/x"), "/home/<user>/x");
        assert_eq!(scrub_user_paths("/Users/example/x"), "/Users/<user>/x");
        assert_eq!(
            scrub_user_paths("/mnt/c/Users/example"),
            "/mnt/c/Users/<user>"
        );
    }

    #[test]
    fn leaves_other_text_alone() {
        for raw in [
            "",
            "Ctrl",
            "https://example.com/users/42/home/page",
            "C:\\Program Files\\Users Guide\\a.txt",
            "C:\\Users",
            "C:\\Users\\",
            "home/office",
        ] {
            assert_eq!(scrub_user_paths(raw), raw);
        }
        assert_eq!(
            scrub_user_paths("https://example.com/?f=C:/Users/example/x"),
            "https://example.com/?f=C:/Users/<user>/x"
        );
    }

    #[test]
    fn covers_fields_the_action_level_sanitizer_skips() {
        let path = "C:\\Users\\example\\obs.json";
        let actions = [
            ActionKind::ExternalPlugin {
                plugin_id: "obs".to_string(),
                action: "load".to_string(),
                payload: json!({ "files": [path], "nested": { path: 1.5 } }),
            },
            ActionKind::Audio {
                target: AudioTarget::NamedApp(path.to_string()),
                op: hub_actions::AudioOp::ToggleMute,
            },
            ActionKind::OpenUrl {
                url: "file:///C:/Users/example/a.html".to_string(),
            },
            ActionKind::LaunchApp {
                program: "C:/Users/example/a".to_string(),
                args: vec![format!("{path};{path}")],
            },
        ];
        for action in actions {
            let clean = serde_json::to_string(&sanitize_action(&action).unwrap()).unwrap();
            assert!(!clean.contains("example"), "{clean}");
        }
    }
}
