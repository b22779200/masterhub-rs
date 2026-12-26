//! Native Windows user-mode backend for masterhub-rs.
//!
//! Provides:
//! - Privacy-preserving dynamic HID device discovery (`Win32HidDiscovery`)
//! - Native desktop action execution (`Win32ActionBackend`: SendInput, Core Audio, URL/App launch)
//! - Gentle read-only official MasterHUB coexistence detection (`OfficialSoftwareProbe`)

pub mod apps;
pub mod audio;
pub mod audio_endpoints;
pub mod away;
pub mod brightness;
pub mod coexistence;
pub mod console;
pub mod console_window;
pub mod foreground;
pub mod helper;
pub mod hid;
pub mod input;
pub mod keys;
pub mod language;
pub mod media;
pub mod privacy;
pub mod record;
pub mod sensors;
pub mod text;
pub mod transcode;
pub mod tray_win32;
#[cfg(any(windows, test))]
mod volume_bar;
pub mod web;

pub use coexistence::{CoexistenceMode, CoexistenceStatus, OfficialSoftwareProbe};
pub use hid::{Win32HidDiscovery, COOLER_MASTER_VID};
pub use privacy::{is_safe_web_url, OpaqueIdHasher};

use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome, MediaCommand};

/// Native Windows `ActionBackend` requiring zero UAC elevation.
#[derive(Debug, Default)]
pub struct Win32ActionBackend;

impl ActionBackend for Win32ActionBackend {
    fn input(&mut self, step: &hub_actions::InputStep) -> Result<(), ActionError> {
        input::perform(step)
    }
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        match action {
            ActionKind::Hotkey { keys } => {
                keys::send_hotkey_chord(keys)?;
                Ok(ActionOutcome {
                    executed: true,
                    summary: hub_lang::fill("已按 {0}", &[&(keys.join(" + "))]),
                })
            }
            ActionKind::Media { command } => {
                if !media::send_command(command) {
                    let vk = keys::media_command_to_vk(command);
                    keys::send_single_vk(vk)?;
                }
                Ok(ActionOutcome {
                    executed: true,
                    summary: match command {
                        MediaCommand::PlayPause => hub_lang::tr("已按播放／暫停"),
                        MediaCommand::NextTrack => hub_lang::tr("已跳到下一首"),
                        MediaCommand::PrevTrack => hub_lang::tr("已回到上一首"),
                        MediaCommand::Stop => hub_lang::tr("已按停止"),
                        MediaCommand::VolumeMute => hub_lang::tr("已切換電腦靜音"),
                    }
                    .into(),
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
                    summary: hub_lang::tr("已打開網頁").to_string(),
                })
            }
            ActionKind::LaunchApp { program, args } => {
                if program.trim().is_empty() {
                    return Err(ActionError::ExecutionFailed(
                        "empty program path".to_string(),
                    ));
                }
                apps::open(program, args)?;
                Ok(ActionOutcome {
                    executed: true,
                    summary: hub_lang::tr("已打開程式").to_string(),
                })
            }
            ActionKind::SwitchProfile { profile_id } => Ok(ActionOutcome {
                executed: true,
                summary: format!("profile switch handled by flow ({profile_id})"),
            }),
            ActionKind::Alternate { .. } => Err(ActionError::Told(
                hub_lang::tr("這裡不能放輪流的動作").into(),
            )),
            ActionKind::KeyPage { .. } | ActionKind::DialPage { .. } => Ok(ActionOutcome {
                executed: true,
                summary: "page of keys handled by flow".into(),
            }),
            ActionKind::SetBrightness { level } => Ok(ActionOutcome {
                executed: true,
                summary: brightness::change(brightness::Change::To(*level))?,
            }),
            ActionKind::StepBrightness { step } => Ok(ActionOutcome {
                executed: true,
                summary: brightness::change(brightness::Change::By(*step))?,
            }),
            ActionKind::TypeText { text } => {
                keys::send_unicode_text(text)?;
                Ok(ActionOutcome {
                    executed: true,
                    summary: hub_lang::tr("已輸入常用文字").to_string(),
                })
            }
            ActionKind::ScreensOff => Err(ActionError::Told(
                hub_lang::tr("這個動作要由引擎執行").into(),
            )),
            ActionKind::Timer { .. } => Ok(ActionOutcome {
                executed: true,
                summary: hub_lang::tr("計時器已切換").to_string(),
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
