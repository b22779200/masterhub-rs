//! Windows Core Audio endpoint and per-application session volume control.

use hub_actions::{ActionError, AudioOp, AudioTarget};

#[cfg(windows)]
fn apply_endpoint_action(target: &AudioTarget, op: &AudioOp) -> Result<String, ActionError> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    let flow = match target {
        AudioTarget::DefaultOutput => eRender,
        AudioTarget::DefaultInput => eCapture,
        AudioTarget::NamedEndpoint(_) => eRender,
        _ => {
            return Err(ActionError::ExecutionFailed(
                "unsupported endpoint target".into(),
            ));
        }
    };

    // SAFETY: Standard COM initialization and Core Audio endpoint volume calls.
    unsafe {
        let _com = crate::audio_endpoints::native::ComGuard::new()?;

        let result = (|| -> Result<String, ActionError> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|_| ActionError::ExecutionFailed("COM enumerator failed".into()))?;
            let device = if let AudioTarget::NamedEndpoint(name) = target {
                crate::audio_endpoints::native::named_device(name)?
            } else {
                enumerator
                    .GetDefaultAudioEndpoint(flow, eMultimedia)
                    .map_err(|_| {
                        ActionError::ExecutionFailed("default audio endpoint unavailable".into())
                    })?
            };
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).map_err(|_| {
                ActionError::ExecutionFailed("activate endpoint volume failed".into())
            })?;

            match op {
                AudioOp::SetPercent(pct) => {
                    let scalar = percent_scalar(*pct);
                    volume
                        .SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                        .map_err(|_| ActionError::ExecutionFailed("set volume failed".into()))?;
                    Ok(format!("set volume to {}%", (*pct).min(100)))
                }
                AudioOp::StepPercent(delta) => {
                    let current = volume
                        .GetMasterVolumeLevelScalar()
                        .map_err(|_| ActionError::ExecutionFailed("get volume failed".into()))?;
                    let next = stepped_scalar(current, *delta);
                    volume
                        .SetMasterVolumeLevelScalar(next, std::ptr::null())
                        .map_err(|_| ActionError::ExecutionFailed("step volume failed".into()))?;
                    Ok(format!(
                        "stepped volume to {}%",
                        (next * 100.0).round() as u8
                    ))
                }
                AudioOp::ToggleMute => {
                    let muted = volume
                        .GetMute()
                        .map_err(|_| ActionError::ExecutionFailed("get mute failed".into()))?
                        .as_bool();
                    volume
                        .SetMute(!muted, std::ptr::null())
                        .map_err(|_| ActionError::ExecutionFailed("set mute failed".into()))?;
                    Ok(if !muted {
                        "muted audio endpoint".to_string()
                    } else {
                        "unmuted audio endpoint".to_string()
                    })
                }
                AudioOp::SwitchDefaultOutput(_) => Err(ActionError::ExecutionFailed(
                    "unexpected output switch in endpoint volume handler".into(),
                )),
            }
        })();

        result
    }
}

#[cfg(not(windows))]
pub fn apply_audio_action(_target: &AudioTarget, _op: &AudioOp) -> Result<String, ActionError> {
    Err(ActionError::ExecutionFailed(
        "Core Audio backend is only available on Windows".to_string(),
    ))
}

/// Compare executable basenames, case-insensitively, with an optional `.exe` suffix.
/// Paths are rejected rather than accidentally selecting another application.
pub fn matches_process_name(actual: &str, requested: &str) -> bool {
    fn normalized(name: &str) -> Option<String> {
        let lower = name.to_lowercase();
        let full = if lower.ends_with(".exe") {
            lower
        } else {
            format!("{lower}.exe")
        };
        let safe = crate::foreground::extract_process_basename(&full)?;
        (safe == full).then_some(safe)
    }
    match (normalized(actual), normalized(requested)) {
        (Some(actual), Some(requested)) => actual == requested,
        _ => false,
    }
}

#[cfg(any(windows, test))]
fn percent_scalar(percent: u8) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

#[cfg(any(windows, test))]
fn stepped_scalar(current: f32, delta: i8) -> f32 {
    (current + f32::from(delta) / 100.0).clamp(0.0, 1.0)
}

#[cfg(windows)]
pub fn apply_audio_action(target: &AudioTarget, op: &AudioOp) -> Result<String, ActionError> {
    if let AudioOp::SwitchDefaultOutput(name) = op {
        return crate::audio_endpoints::native::switch_default_output(name);
    }
    if matches!(
        target,
        AudioTarget::DefaultInput | AudioTarget::DefaultOutput | AudioTarget::NamedEndpoint(_)
    ) {
        return apply_endpoint_action(target, op);
    }
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };
    fn failure(context: &str, error: windows::core::Error) -> ActionError {
        ActionError::ExecutionFailed(format!("{context}: {error}"))
    }
    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            // SAFETY: Paired with this thread's successful CoInitializeEx.
            unsafe { CoUninitialize() };
        }
    }
    if matches!(op, AudioOp::SwitchDefaultOutput(_)) {
        return Err(ActionError::ExecutionFailed(
            "application sessions cannot switch default output".into(),
        ));
    }
    let foreground_pid = if matches!(target, AudioTarget::ForegroundApp) {
        Some(crate::foreground::foreground_process_id().ok_or_else(|| {
            ActionError::ExecutionFailed("foreground application is unavailable".into())
        })?)
    } else {
        None
    };
    // SAFETY: All COM interfaces stay on this initialized thread and drop before ComGuard.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|e| failure("initialize Core Audio", e))?;
        let _com = ComGuard;
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| failure("audio device enumerator", e))?;
        let devices = enumerator
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .map_err(|e| failure("enumerate output devices", e))?;
        let mut matched = 0;
        for device_index in 0..devices
            .GetCount()
            .map_err(|e| failure("count output devices", e))?
        {
            let device = devices
                .Item(device_index)
                .map_err(|e| failure("get output device", e))?;
            let manager: IAudioSessionManager2 = device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| failure("activate audio session manager", e))?;
            let sessions = manager
                .GetSessionEnumerator()
                .map_err(|e| failure("enumerate audio sessions", e))?;
            for index in 0..sessions
                .GetCount()
                .map_err(|e| failure("count audio sessions", e))?
            {
                // A session may disappear between enumeration and lookup.
                let Ok(session) = sessions.GetSession(index) else {
                    continue;
                };
                let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(pid) = control.GetProcessId() else {
                    continue;
                };
                if pid == 0 {
                    continue;
                }
                let selected = match target {
                    AudioTarget::ForegroundApp => foreground_pid == Some(pid),
                    AudioTarget::NamedApp(name) => crate::foreground::process_name_for_pid(pid)
                        .is_some_and(|actual| matches_process_name(&actual, name)),
                    _ => false,
                };
                if !selected {
                    continue;
                }
                let volume: ISimpleAudioVolume = session
                    .cast()
                    .map_err(|e| failure("get session volume", e))?;
                match op {
                    AudioOp::SetPercent(percent) => volume
                        .SetMasterVolume(percent_scalar(*percent), std::ptr::null())
                        .map_err(|e| failure("set session volume", e))?,
                    AudioOp::StepPercent(delta) => {
                        let current = volume
                            .GetMasterVolume()
                            .map_err(|e| failure("get session volume", e))?;
                        volume
                            .SetMasterVolume(stepped_scalar(current, *delta), std::ptr::null())
                            .map_err(|e| failure("step session volume", e))?;
                    }
                    AudioOp::ToggleMute => {
                        let muted = volume
                            .GetMute()
                            .map_err(|e| failure("get session mute", e))?
                            .as_bool();
                        volume
                            .SetMute(!muted, std::ptr::null())
                            .map_err(|e| failure("set session mute", e))?;
                    }
                    AudioOp::SwitchDefaultOutput(_) => {
                        return Err(ActionError::ExecutionFailed(
                            "application sessions cannot switch default output".into(),
                        ))
                    }
                }
                matched += 1;
            }
        }
        if matched == 0 {
            Err(ActionError::ExecutionFailed(
                "no matching application audio session found on active output devices".into(),
            ))
        } else {
            Ok(format!("updated {matched} application audio session(s)"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_matching_is_case_insensitive_and_accepts_optional_extension() {
        for (actual, requested) in [
            ("CHROME.EXE", "chrome.exe"),
            ("Spotify.exe", "spotify"),
            ("discord", "DISCORD.EXE"),
        ] {
            assert!(matches_process_name(actual, requested));
        }
        for requested in [
            "",
            "chrome.exe.exe",
            "other.exe",
            "C:/apps/chrome.exe",
            r"apps\chrome.exe",
            "chrome.exe:stream",
        ] {
            assert!(!matches_process_name("chrome.exe", requested));
        }
    }

    #[test]
    fn volume_clamps_and_steps_at_both_boundaries() {
        assert_eq!(percent_scalar(0), 0.0);
        assert_eq!(percent_scalar(50), 0.5);
        assert_eq!(percent_scalar(255), 1.0);
        assert_eq!(stepped_scalar(0.99, 127), 1.0);
        assert_eq!(stepped_scalar(0.01, -128), 0.0);
        assert_eq!(stepped_scalar(0.5, 25), 0.75);
        assert_eq!(stepped_scalar(0.5, -25), 0.25);
    }

    #[cfg(windows)]
    #[test]
    fn missing_session_returns_clear_error_without_echoing_target() {
        let target = AudioTarget::NamedApp("masterhub-nonexistent-test-process.exe".into());
        let error = apply_audio_action(&target, &AudioOp::SetPercent(50)).unwrap_err();
        assert!(matches!(error, ActionError::ExecutionFailed(_)));
        assert!(!error
            .to_string()
            .contains("masterhub-nonexistent-test-process"));
    }
}
