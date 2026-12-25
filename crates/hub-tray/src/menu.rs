use crate::text::{self, words};
use crate::{StatusSummary, TrayCommand, TrayState};

/// More profiles than this are left to the settings page, so the menu fits on the screen.
pub const MAX_LISTED_PROFILES: usize = 12;

const MAX_NAME_CHARS: usize = 32;

/// Holds profile names for display. Log the [`StatusSummary`] instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenu {
    pub items: Vec<TrayMenuItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayMenuItem {
    /// Text that cannot be clicked.
    Status {
        label: String,
    },
    Command {
        label: String,
        is_checked: bool,
        /// Shown in grey and without effect if `false`.
        is_enabled: bool,
        command: TrayCommand,
    },
    Submenu {
        label: String,
        items: Vec<TrayMenuItem>,
    },
    Separator,
}

impl TrayMenuItem {
    fn status(label: impl Into<String>) -> Self {
        Self::Status {
            label: label.into(),
        }
    }

    fn command(label: impl Into<String>, command: TrayCommand) -> Self {
        Self::Command {
            label: label.into(),
            is_checked: false,
            is_enabled: true,
            command,
        }
    }
}

impl TrayMenu {
    pub(crate) fn build(state: &TrayState, summary: &StatusSummary) -> Self {
        let words = words(state.language);
        let mut items = vec![TrayMenuItem::status(text::status(summary))];
        if summary.is_shutting_down {
            return Self { items };
        }
        if state.official_software_running {
            items.push(TrayMenuItem::status(words.official_software));
        }
        items.push(TrayMenuItem::Separator);
        items.push(TrayMenuItem::Command {
            label: words.open_console.to_string(),
            is_checked: false,
            is_enabled: state.console_port.is_some(),
            command: open_console(state.console_port.unwrap_or_default()),
        });
        if !state.profiles.is_empty() {
            items.push(TrayMenuItem::Submenu {
                label: words.switch_profile.to_string(),
                items: profile_items(state),
            });
        }
        items.push(if state.paused {
            TrayMenuItem::command(words.resume, TrayCommand::Resume)
        } else {
            TrayMenuItem::command(words.pause, TrayCommand::Pause)
        });
        items.push(TrayMenuItem::Separator);
        items.push(TrayMenuItem::command(words.quit, TrayCommand::Shutdown));
        Self { items }
    }
}

pub(crate) fn open_console(port: u16) -> TrayCommand {
    TrayCommand::OpenConsole {
        url: format!("http://127.0.0.1:{port}"),
    }
}

/// The first profiles in their own order. The active one is always among them.
fn profile_items(state: &TrayState) -> Vec<TrayMenuItem> {
    let is_active = |index: usize| state.profiles[index].id == state.active_profile_id;
    let count = state.profiles.len();
    let mut shown: Vec<usize> = (0..count.min(MAX_LISTED_PROFILES)).collect();
    if let Some(active) = (shown.len()..count).find(|index| is_active(*index)) {
        shown.pop();
        shown.push(active);
    }
    let mut items: Vec<_> = shown
        .iter()
        .map(|&index| {
            let profile = &state.profiles[index];
            TrayMenuItem::Command {
                label: display_name(&profile.name)
                    .unwrap_or_else(|| text::unnamed_profile(state.language, index + 1)),
                is_checked: is_active(index),
                is_enabled: true,
                command: TrayCommand::SelectProfile {
                    id: profile.id.clone(),
                },
            }
        })
        .collect();
    if count > shown.len() {
        let more = text::more_profiles(state.language, count - shown.len());
        items.push(TrayMenuItem::status(more));
    }
    items
}

/// One short line. Tabs and line breaks would shift or split a native menu entry.
fn display_name(name: &str) -> Option<String> {
    let words: Vec<_> = name
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let line = words.join(" ");
    if line.chars().count() <= MAX_NAME_CHARS {
        return (!line.is_empty()).then_some(line);
    }
    let mut short: String = line.chars().take(MAX_NAME_CHARS - 1).collect();
    short.push('…');
    Some(short)
}

#[cfg(test)]
mod tests {
    use super::display_name;

    #[test]
    fn names_become_one_short_line() {
        for (name, expected) in [
            ("遊戲", Some("遊戲".to_string())),
            (" A & B\t1\r\n2 ", Some("A & B 1 2".to_string())),
            (" \n\u{0}", None),
            (&"長".repeat(32), Some("長".repeat(32))),
            (&"長".repeat(33), Some("長".repeat(31) + "…")),
        ] {
            assert_eq!(display_name(name), expected);
        }
    }
}
