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

        (|| -> Result<String, ActionError> {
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

            if *target == AudioTarget::DefaultOutput {
                return computer_volume(&enumerator, &device, volume, op);
            }
            let who = match target {
                AudioTarget::NamedEndpoint(name) => hub_lang::fill("「{0}」", &[name]),
                _ => hub_lang::tr("麥克風").into(),
            };
            match op {
                AudioOp::SetPercent(pct) => {
                    let scalar = percent_scalar(*pct);
                    volume
                        .SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                        .map_err(|_| ActionError::ExecutionFailed("set volume failed".into()))?;
                    Ok(hub_lang::fill("{0}音量 {1}%", &[&who, &((*pct).min(100))]))
                }
                AudioOp::StepPercent(delta) => {
                    let current = volume
                        .GetMasterVolumeLevelScalar()
                        .map_err(|_| ActionError::ExecutionFailed("get volume failed".into()))?;
                    let next = stepped_scalar(current, *delta);
                    volume
                        .SetMasterVolumeLevelScalar(next, std::ptr::null())
                        .map_err(|_| ActionError::ExecutionFailed("step volume failed".into()))?;
                    Ok(hub_lang::fill(
                        "{0}音量 {1}%",
                        &[&who, &((next * 100.0).round() as u8)],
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
                    let text = if muted {
                        "{0}恢復了"
                    } else {
                        "{0}靜音了"
                    };
                    Ok(hub_lang::fill(text, &[&who]))
                }
                AudioOp::SwitchDefaultOutput(_) | AudioOp::SwapDefaultOutput(..) => {
                    Err(ActionError::ExecutionFailed(
                        "unexpected output switch in endpoint volume handler".into(),
                    ))
                }
            }
        })()
    }
}

/// The volume of the computer, with the volume bar of Windows.
///
/// # Safety
/// COM has to be initialized on this thread.
#[cfg(windows)]
unsafe fn computer_volume(
    enumerator: &windows::Win32::Media::Audio::IMMDeviceEnumerator,
    device: &windows::Win32::Media::Audio::IMMDevice,
    volume: windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume,
    op: &AudioOp,
) -> Result<String, ActionError> {
    use crate::volume_bar::{change, Speaker, VolumeKey};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDevice};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    fn failed(what: &str) -> ActionError {
        ActionError::ExecutionFailed(format!("{what} failed"))
    }
    struct Computer(windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume);
    // SAFETY of all calls: the interface belongs to this thread, on which COM is initialized.
    impl Speaker for Computer {
        fn level(&mut self) -> Result<f32, ActionError> {
            unsafe { self.0.GetMasterVolumeLevelScalar() }.map_err(|_| failed("get volume"))
        }
        fn set_level(&mut self, level: f32) -> Result<(), ActionError> {
            unsafe { self.0.SetMasterVolumeLevelScalar(level, std::ptr::null()) }
                .map_err(|_| failed("set volume"))
        }
        fn muted(&mut self) -> Result<bool, ActionError> {
            let muted = unsafe { self.0.GetMute() }.map_err(|_| failed("get mute"))?;
            Ok(muted.as_bool())
        }
        fn set_muted(&mut self, muted: bool) -> Result<(), ActionError> {
            unsafe { self.0.SetMute(muted, std::ptr::null()) }.map_err(|_| failed("set mute"))
        }
        fn press(&mut self, key: VolumeKey) -> bool {
            // Together with a held Ctrl, Shift, Alt or Windows key it could be somebody's hotkey.
            let held = |vk| unsafe { GetAsyncKeyState(vk) } < 0;
            if [0x10, 0x11, 0x12, 0x5b, 0x5c].into_iter().any(held) {
                return false;
            }
            let vk = match key {
                VolumeKey::Mute => 0xad,
                VolumeKey::Down => 0xae,
                VolumeKey::Up => 0xaf,
            };
            crate::keys::send_single_vk(vk).is_ok()
        }
        fn wait(&mut self, time: Duration) {
            std::thread::sleep(time);
        }
    }

    // Nobody may be there to act on the keys, for example without the Windows desktop. Then it is
    // not worth waiting for them every time.
    static NO_KEYS_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
    let mut no_keys = NO_KEYS_UNTIL.lock().unwrap_or_else(|e| e.into_inner());
    let rested = no_keys.is_none_or(|until| Instant::now() >= until);
    // The keys change the device for the console role, which can be another one.
    let id = |device: &IMMDevice| -> Option<String> {
        let id = device.GetId().ok()?;
        let text = id.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
        text
    };
    let console = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok();
    let same = console.is_some_and(|console| id(&console).is_some() && id(&console) == id(device));
    let (text, answered) = change(&mut Computer(volume), op, same && rested)?;
    if let Some(answered) = answered {
        *no_keys = (!answered).then(|| Instant::now() + Duration::from_secs(30));
    }
    Ok(text)
}

/// Volume in percent and mute of the computer. Only looks. `None` if there is no output.
#[cfg(windows)]
pub fn computer_volume_now() -> Option<(u8, bool)> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    let _com = crate::audio_endpoints::native::ComGuard::new().ok()?;
    // SAFETY: COM is initialized, and the interfaces are dropped before the guard.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia);
        let volume: IAudioEndpointVolume = device.ok()?.Activate(CLSCTX_ALL, None).ok()?;
        let level = volume.GetMasterVolumeLevelScalar().ok()?;
        let muted = volume.GetMute().ok()?.as_bool();
        Some(((level * 100.0).round() as u8, muted))
    }
}

#[cfg(not(windows))]
pub fn computer_volume_now() -> Option<(u8, bool)> {
    None
}

#[cfg(not(windows))]
pub fn apply_audio_action(_target: &AudioTarget, _op: &AudioOp) -> Result<String, ActionError> {
    Err(ActionError::ExecutionFailed(
        "Core Audio backend is only available on Windows".to_string(),
    ))
}

/// The names of the programs that Windows has a volume for right now, sorted. Only looks.
#[cfg(windows)]
pub fn programs_with_sound() -> Vec<String> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    let mut names = std::collections::BTreeSet::new();
    let mut look = || -> Option<()> {
        let _com = crate::audio_endpoints::native::ComGuard::new().ok()?;
        // SAFETY: COM is initialized, and the interfaces are dropped before the guard.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE);
            let devices = devices.ok()?;
            for index in 0..devices.GetCount().ok()? {
                let manager = devices.Item(index).ok()?;
                let manager: IAudioSessionManager2 = manager.Activate(CLSCTX_ALL, None).ok()?;
                let sessions = manager.GetSessionEnumerator().ok()?;
                for index in 0..sessions.GetCount().ok()? {
                    // One can end between counting and looking.
                    let session = sessions.GetSession(index).ok();
                    let session = session.and_then(|s| s.cast::<IAudioSessionControl2>().ok());
                    let id = session.and_then(|s| s.GetProcessId().ok());
                    let id = id.filter(|id| *id != 0);
                    names.extend(id.and_then(crate::foreground::process_name_for_pid));
                }
            }
        }
        Some(())
    };
    look();
    names.into_iter().collect()
}
#[cfg(not(windows))]
pub fn programs_with_sound() -> Vec<String> {
    Vec::new()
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
    if let AudioOp::SwapDefaultOutput(first, second) = op {
        return crate::audio_endpoints::native::swap_default_output(first, second);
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
    if matches!(
        op,
        AudioOp::SwitchDefaultOutput(_) | AudioOp::SwapDefaultOutput(..)
    ) {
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
        let mut result = String::new();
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
                    AudioOp::SetPercent(percent) => {
                        volume
                            .SetMasterVolume(percent_scalar(*percent), std::ptr::null())
                            .map_err(|e| failure("set session volume", e))?;
                        result = hub_lang::fill("程式音量 {0}%", &[&(percent.min(&100))]);
                    }
                    AudioOp::StepPercent(delta) => {
                        let current = volume
                            .GetMasterVolume()
                            .map_err(|e| failure("get session volume", e))?;
                        let next = stepped_scalar(current, *delta);
                        volume
                            .SetMasterVolume(next, std::ptr::null())
                            .map_err(|e| failure("step session volume", e))?;
                        result = hub_lang::fill("程式音量 {0}%", &[&((next * 100.0).round())]);
                    }
                    AudioOp::ToggleMute => {
                        let muted = volume
                            .GetMute()
                            .map_err(|e| failure("get session mute", e))?
                            .as_bool();
                        volume
                            .SetMute(!muted, std::ptr::null())
                            .map_err(|e| failure("set session mute", e))?;
                        let text = if muted {
                            "程式恢復聲音了"
                        } else {
                            "程式靜音了"
                        };
                        result = hub_lang::tr(text).into();
                    }
                    AudioOp::SwitchDefaultOutput(_) | AudioOp::SwapDefaultOutput(..) => {
                        return Err(ActionError::ExecutionFailed(
                            "application sessions cannot switch default output".into(),
                        ))
                    }
                }
                matched += 1;
            }
        }
        if matched == 0 {
            Err(ActionError::Told(
                hub_lang::tr("那個程式現在沒有在播放聲音，所以沒有調整").into(),
            ))
        } else {
            Ok(result)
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

    /// Changes the real volume by two points for a moment, so it only runs when it is asked for.
    #[cfg(windows)]
    #[test]
    #[ignore = "changes the volume of this computer"]
    fn one_light_press_on_this_computer() {
        let (before, muted) = computer_volume_now().expect("an output");
        assert!(!muted && before > 10, "not a good moment");
        let started = std::time::Instant::now();
        let text = apply_audio_action(&AudioTarget::DefaultOutput, &AudioOp::StepPercent(-2));
        let took = started.elapsed();
        let after = computer_volume_now();
        // Without a key, so this really is one press.
        let restored = unsafe {
            use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
            use windows::Win32::Media::Audio::{
                eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
            };
            use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
            let _com = crate::audio_endpoints::native::ComGuard::new().unwrap();
            let all: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let device = all.GetDefaultAudioEndpoint(eRender, eMultimedia).unwrap();
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).unwrap();
            volume.SetMasterVolumeLevelScalar(percent_scalar(before), std::ptr::null())
        };
        println!(
            "{before} -> {after:?} -> {:?}, {text:?}, {took:?}",
            computer_volume_now()
        );
        restored.unwrap();
        assert_eq!(after, Some((before - 2, false)));
        // It would take a quarter of a second had Windows not acted on the key.
        assert!(took < std::time::Duration::from_millis(200), "{took:?}");
    }

    #[cfg(windows)]
    #[test]
    fn missing_session_returns_clear_error_without_echoing_target() {
        let target = AudioTarget::NamedApp("masterhub-nonexistent-test-process.exe".into());
        let error = apply_audio_action(&target, &AudioOp::SetPercent(50)).unwrap_err();
        assert!(matches!(error, ActionError::Told(_)));
        assert!(!error
            .to_string()
            .contains("masterhub-nonexistent-test-process"));
    }
}
