use crate::text;
use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct TrayProfile {
    pub id: String,
    pub name: String,
}

/// Everything the menu depends on. `Debug` shows the [`StatusSummary`] only, because profile
/// names are the user's own words.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TrayState {
    /// A code of `hub-lang`; empty for Traditional Chinese.
    pub language: &'static str,
    /// Port of the settings page, or `None` while it is not running.
    pub console_port: Option<u16>,
    pub modules_detected: usize,
    /// The manufacturer's own program is running next to this one.
    pub official_software_running: bool,
    pub paused: bool,
    pub profiles: Vec<TrayProfile>,
    pub active_profile_id: String,
}

impl TrayState {
    pub(crate) fn summary(&self, is_shutting_down: bool) -> StatusSummary {
        StatusSummary {
            language: self.language,
            modules_detected: self.modules_detected,
            official_software_running: self.official_software_running,
            paused: self.paused,
            profile_count: self.profiles.len(),
            is_shutting_down,
        }
    }
}

impl fmt::Debug for TrayProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TrayProfile(<redacted>)")
    }
}

impl fmt::Debug for TrayState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TrayState")
            .field(&self.summary(false))
            .finish()
    }
}

/// The state in numbers and yes or no, safe to log or attach to a bug report: no names, ids,
/// addresses or serial numbers.
///
/// `Display` gives one sentence that fits the 127 characters of a Windows tray tooltip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusSummary {
    pub language: &'static str,
    pub modules_detected: usize,
    pub official_software_running: bool,
    pub paused: bool,
    pub profile_count: usize,
    pub is_shutting_down: bool,
}

impl fmt::Display for StatusSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&text::tooltip(self))
    }
}
