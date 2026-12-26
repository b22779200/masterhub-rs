//! Which actions need the user's consent after an import. Decided from the action alone.

use crate::describe;
use crate::text::{is_deceptive, plain, LocalizedText};
use hub_actions::ActionKind;
use hub_flow::BindingAction;
use hub_integrations::{IntegrationAction, IntegrationKind};
use hub_macros::SequenceStep;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskKind {
    LaunchProgram,
    Obs,
    Discord,
    Streamlabs,
    Twitch,
    /// Belongs to a plugin or action that this program does not know.
    UnknownPlugin,
    /// Not an ordinary `http` or `https` address.
    UnusualAddress,
    /// Opens the Start menu or a similar Windows box, then confirms with Enter. That can
    /// start any program, although it is made of hotkeys only.
    TypeIntoWindows,
    /// Holds keys or uses the mouse.
    HandsOn,
}

/// One action that needs consent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RiskyAction {
    /// Position in a multi-action sequence, counted from 1. `None` for a single action.
    pub step: Option<usize>,
    pub kind: RiskKind,
    pub action: LocalizedText,
    /// Program, address, scene and so on, taken from the file. Empty if there is none.
    pub target: String,
}

/// Every risky action of one key. Empty means safe for everyday use.
pub(crate) fn assess(action: &BindingAction) -> Vec<RiskyAction> {
    match action {
        BindingAction::Single(ActionKind::Alternate { first, second }) => [first, second]
            .into_iter()
            .enumerate()
            .filter_map(|(index, action)| assess_one(action, Some(index + 1)))
            .collect(),
        BindingAction::Single(action) => assess_one(action, None).into_iter().collect(),
        BindingAction::Sequence(sequence) => {
            let mut risks = Vec::new();
            let mut windows_box_open = false;
            let mut hands_on = false;
            for (index, step) in sequence.steps().iter().enumerate() {
                let action = match step {
                    SequenceStep::Action(action) => action,
                    SequenceStep::Input(_) if !hands_on => {
                        hands_on = true;
                        risks.push(RiskyAction {
                            step: Some(index + 1),
                            kind: RiskKind::HandsOn,
                            action: LocalizedText::new(
                                "會按住按鍵或操作滑鼠，等於有人在動這台電腦",
                                "Holds keys or uses the mouse, as if somebody sat at this computer",
                            ),
                            target: plain(sequence.name()),
                        });
                        continue;
                    }
                    _ => continue,
                };
                let step = Some(index + 1);
                risks.extend(assess_one(action, step));
                if let ActionKind::Hotkey { keys } = action {
                    if windows_box_open && has_key(keys, &["ENTER", "RETURN"]) {
                        risks.push(RiskyAction {
                            step,
                            kind: RiskKind::TypeIntoWindows,
                            action: LocalizedText::new(
                                "用按鍵操作開始功能表或「執行」視窗，可能會啟動程式",
                                "Operates the Start menu or Run box with keys, which can start \
                                 a program",
                            ),
                            target: plain(&keys.join("+")),
                        });
                        windows_box_open = false;
                    }
                    windows_box_open |= opens_windows_box(keys);
                }
            }
            risks
        }
    }
}

fn assess_one(action: &ActionKind, step: Option<usize>) -> Option<RiskyAction> {
    let (kind, (zh_tw, en), target) = match action {
        ActionKind::LaunchApp { program, args } => (
            RiskKind::LaunchProgram,
            ("啟動外部程式", "Starts a program"),
            command_line(program, args),
        ),
        ActionKind::ExternalPlugin {
            plugin_id,
            action: name,
            payload,
        } => match IntegrationAction::from_action_kind(action) {
            Ok(known) => {
                let kind = match known.kind() {
                    IntegrationKind::Obs => RiskKind::Obs,
                    IntegrationKind::Discord => RiskKind::Discord,
                    IntegrationKind::Streamlabs => RiskKind::Streamlabs,
                    IntegrationKind::Twitch => RiskKind::Twitch,
                };
                let (words, target) = describe::integration(&known);
                (kind, words, target)
            }
            Err(_) => (
                RiskKind::UnknownPlugin,
                ("使用不認識的外掛", "Uses an unknown plugin"),
                format!("{plugin_id} / {name} {payload}"),
            ),
        },
        ActionKind::OpenUrl { url } if !is_ordinary_web_address(url) => (
            RiskKind::UnusualAddress,
            ("開啟不尋常的位址", "Opens an unusual address"),
            url.clone(),
        ),
        // Only a single control can have it, and there both are looked at.
        ActionKind::Alternate { .. } => (
            RiskKind::UnknownPlugin,
            (
                "在不該出現的地方輪流執行動作",
                "Takes turns where that is not possible",
            ),
            String::new(),
        ),
        ActionKind::OpenUrl { .. }
        | ActionKind::Hotkey { .. }
        | ActionKind::Media { .. }
        | ActionKind::Audio { .. }
        | ActionKind::SwitchProfile { .. }
        | ActionKind::KeyPage { .. }
        | ActionKind::DialPage { .. }
        | ActionKind::SetBrightness { .. }
        | ActionKind::StepBrightness { .. }
        | ActionKind::TypeText { .. }
        | ActionKind::ScreensOff
        | ActionKind::Timer { .. } => return None,
    };
    Some(RiskyAction {
        step,
        kind,
        action: LocalizedText::new(zh_tw, en),
        target: plain(&target),
    })
}

fn command_line(program: &str, args: &[String]) -> String {
    let mut line = program.to_string();
    for arg in args {
        line.push(' ');
        if arg.is_empty() || arg.contains(char::is_whitespace) {
            line.push_str(&format!("\"{arg}\""));
        } else {
            line.push_str(arg);
        }
    }
    line
}

/// `http(s)://host…` without blanks, invisible characters or a login part. The login part in
/// `https://bank.example@other.example/` makes an address look like it leads elsewhere.
fn is_ordinary_web_address(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let Some(rest) = ["https://", "http://"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty()
        && !authority.starts_with(':')
        && !authority.contains('@')
        && !url.contains(|c: char| c.is_whitespace() || is_deceptive(c) || c == '\\' || c == '"')
}

/// Key names as `hub-win32` reads them.
fn has_key(keys: &[String], names: &[&str]) -> bool {
    keys.iter().any(|key| {
        names
            .iter()
            .any(|name| key.trim().eq_ignore_ascii_case(name))
    })
}

fn opens_windows_box(keys: &[String]) -> bool {
    has_key(keys, &["WIN", "LWIN", "RWIN", "SUPER", "META"])
        || (has_key(keys, &["CTRL", "CONTROL", "LCTRL", "RCTRL"])
            && has_key(keys, &["ESC", "ESCAPE"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_macros::ActionSequence;

    fn chord(keys: &str) -> SequenceStep {
        SequenceStep::Action(ActionKind::Hotkey {
            keys: keys.split('+').map(str::to_string).collect(),
        })
    }

    fn kinds(steps: Vec<SequenceStep>) -> Vec<(Option<usize>, RiskKind)> {
        let sequence = ActionSequence::new("test", steps).unwrap();
        assess(&sequence.into())
            .iter()
            .map(|risk| (risk.step, risk.kind))
            .collect()
    }

    #[test]
    fn only_ordinary_web_addresses_are_safe() {
        for url in [
            "https://example.com",
            "HTTP://127.0.0.1:8080/a?b=c@d#e",
            "https://例子.測試/路徑",
        ] {
            assert!(is_ordinary_web_address(url), "{url}");
        }
        for url in [
            "",
            "https://",
            "https:///x",
            "https://:80",
            "file:///C:/Windows/a.exe",
            "ms-settings:about",
            "javascript:alert(1)",
            "https://bank.example@other.example/",
            "https://example.com/ a",
            " https://example.com",
            "https://example.com\\@other.example",
            "https://exam\u{200B}ple.com",
        ] {
            assert!(!is_ordinary_web_address(url), "{url}");
        }
    }

    #[test]
    fn hotkeys_that_could_type_a_command_need_consent() {
        let typed = RiskKind::TypeIntoWindows;
        for opener in ["Win+R", "lwin", " Meta ", "Ctrl+Esc"] {
            assert_eq!(
                kinds(vec![
                    chord(opener),
                    SequenceStep::DelayMs(200),
                    chord("C"),
                    chord("Ctrl+Shift+Enter"),
                ]),
                [(Some(4), typed)],
                "{opener}"
            );
        }
    }

    #[test]
    fn ordinary_hotkey_sequences_are_safe() {
        for steps in [
            vec![chord("Win+D")],
            vec![chord("Enter"), chord("Win+Shift+S")],
            vec![
                chord("Ctrl+C"),
                chord("Alt+Tab"),
                chord("Ctrl+V"),
                chord("Enter"),
            ],
            vec![chord("Win+Enter")],
        ] {
            assert_eq!(kinds(steps), []);
        }
    }

    #[test]
    fn arguments_with_blanks_are_quoted() {
        let args = ["-c".to_string(), "del a".to_string(), String::new()];
        assert_eq!(command_line("cmd", &args), "cmd -c \"del a\" \"\"");
    }
}
