//! Gentle, read-only official Cooler Master software coexistence detector.
//!
//! Never kills official processes and never requests UAC elevation.

use serde::{Deserialize, Serialize};

#[cfg(windows)]
const OFFICIAL_PROCESS_NAMES: &[&str] = &["masterhub.exe", "mhdaemon.exe", "masterplus.exe"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoexistenceMode {
    /// No conflicting vendor daemon detected — safe for normal direct control.
    DirectReady,
    /// Official MasterHUB daemon is running — advise user or stay in non-intrusive mode.
    OfficialSoftwareDetected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoexistenceStatus {
    pub official_running: bool,
    pub detected_processes: Vec<String>,
    pub recommended_mode: CoexistenceMode,
}

pub struct OfficialSoftwareProbe;

impl OfficialSoftwareProbe {
    pub fn scan() -> CoexistenceStatus {
        let detected = scan_official_processes();
        let official_running = !detected.is_empty();
        CoexistenceStatus {
            official_running,
            detected_processes: detected,
            recommended_mode: if official_running {
                CoexistenceMode::OfficialSoftwareDetected
            } else {
                CoexistenceMode::DirectReady
            },
        }
    }
}

#[cfg(windows)]
fn scan_official_processes() -> Vec<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut found = Vec::new();
    // SAFETY: Standard Win32 read-only process snapshot with proper handle cleanup.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let lower = name.to_ascii_lowercase();
                if OFFICIAL_PROCESS_NAMES.contains(&lower.as_str())
                    && !found
                        .iter()
                        .any(|existing: &String| existing.eq_ignore_ascii_case(&name))
                {
                    found.push(name);
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    found
}

#[cfg(not(windows))]
fn scan_official_processes() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_scans_without_panicking() {
        let status = OfficialSoftwareProbe::scan();
        assert_eq!(
            status.official_running,
            !status.detected_processes.is_empty()
        );
    }
}
