//! Native Windows user-mode backend for masterhub-rs.
//!
//! Provides:
//! - Privacy-preserving dynamic HID device discovery (`Win32HidDiscovery`)
//! - Native desktop action execution (`Win32ActionBackend`: SendInput, Core Audio, URL/App launch)
//! - Gentle read-only official MasterHUB coexistence detection (`OfficialSoftwareProbe`)

pub mod audio;
pub mod audio_endpoints;
pub mod coexistence;
pub mod console;
pub mod foreground;
pub mod hid;
pub mod keys;
pub mod privacy;
pub mod tray_win32;

pub use coexistence::{CoexistenceMode, CoexistenceStatus, OfficialSoftwareProbe};
pub use hid::{Win32HidDiscovery, COOLER_MASTER_VID};
pub use privacy::{is_safe_web_url, OpaqueIdHasher};

use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome};
use std::process::Command;

/// Native Windows `ActionBackend` requiring zero UAC elevation.
#[derive(Debug, Default)]
pub struct Win32ActionBackend;

impl ActionBackend for Win32ActionBackend {
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        match action {
            ActionKind::Hotkey { keys } => {
                keys::send_hotkey_chord(keys)?;
                Ok(ActionOutcome {
                    executed: true,
                    summary: format!("sent hotkey ({} keys)", keys.len()),
                })
            }
            ActionKind::Media { command } => {
                let vk = keys::media_command_to_vk(command);
                keys::send_single_vk(vk)?;
                Ok(ActionOutcome {
                    executed: true,
                    summary: format!("sent media command {command:?}"),
                })
            }
            ActionKind::Audio { target, op } => {
                let summary = audio::apply_audio_action(target, op)?;
                Ok(ActionOutcome {
                    executed: true,
                    summary,
                })
            }
            ActionKind::OpenUrl { url } => {
                if !is_safe_web_url(url) {
                    return Err(ActionError::ExecutionFailed(
                        "only http:// and https:// URLs are allowed".to_string(),
                    ));
                }
                open_url_safely(url)?;
                Ok(ActionOutcome {
                    executed: true,
                    summary: "opened web URL".to_string(),
                })
            }
            ActionKind::LaunchApp { program, args } => {
                if program.trim().is_empty() {
                    return Err(ActionError::ExecutionFailed(
                        "empty program path".to_string(),
                    ));
                }
                Command::new(program)
                    .args(args)
                    .spawn()
                    .map_err(|e| ActionError::ExecutionFailed(format!("launch failed: {e}")))?;
                Ok(ActionOutcome {
                    executed: true,
                    summary: "launched application".to_string(),
                })
            }
            ActionKind::SwitchProfile { profile_id } => Ok(ActionOutcome {
                executed: true,
                summary: format!("profile switch handled by flow ({profile_id})"),
            }),
            ActionKind::SetBrightness { level } => Ok(ActionOutcome {
                executed: true,
                summary: format!("brightness request ({level}%)"),
            }),
            ActionKind::ExternalPlugin { plugin_id, .. } => Err(ActionError::ExecutionFailed(
                format!("external plugin '{plugin_id}' requires Phase 2 plugin host"),
            )),
        }
    }

    fn release_held_keys(&mut self, keys: &[String]) {
        keys::release_vks(keys);
    }
}

#[cfg(windows)]
fn open_url_safely(url: &str) -> Result<(), ActionError> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;

    let op: Vec<u16> = OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let target: Vec<u16> = OsStr::new(url)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: Null-terminated UTF-16 strings passed to standard `ShellExecuteW`.
    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD(1),
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(ActionError::ExecutionFailed(format!(
            "ShellExecuteW returned code {}",
            res.0 as isize
        )));
    }
    Ok(())
}

#[cfg(not(windows))]
fn open_url_safely(_url: &str) -> Result<(), ActionError> {
    Ok(())
}
