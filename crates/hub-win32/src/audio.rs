//! Windows Core Audio endpoint volume & mute control.

use hub_actions::{ActionError, AudioOp, AudioTarget};

#[cfg(windows)]
pub fn apply_audio_action(target: &AudioTarget, op: &AudioOp) -> Result<String, ActionError> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    let flow = match target {
        AudioTarget::DefaultOutput => eRender,
        AudioTarget::DefaultInput => eCapture,
        other => {
            return Err(ActionError::ExecutionFailed(format!(
                "audio target {other:?} is queued for session-mixer expansion"
            )));
        }
    };

    // SAFETY: Standard COM initialization and Core Audio endpoint volume calls.
    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = init_hr.is_ok();

        let result = (|| -> Result<String, ActionError> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| ActionError::ExecutionFailed(format!("COM enumerator: {e}")))?;
            let device = enumerator
                .GetDefaultAudioEndpoint(flow, eMultimedia)
                .map_err(|e| {
                    ActionError::ExecutionFailed(format!("default audio endpoint: {e}"))
                })?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).map_err(|e| {
                ActionError::ExecutionFailed(format!("activate endpoint volume: {e}"))
            })?;

            match op {
                AudioOp::SetPercent(pct) => {
                    let scalar = (f32::from((*pct).min(100))) / 100.0;
                    volume
                        .SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                        .map_err(|e| ActionError::ExecutionFailed(format!("set volume: {e}")))?;
                    Ok(format!("set volume to {}%", (*pct).min(100)))
                }
                AudioOp::StepPercent(delta) => {
                    let current = volume
                        .GetMasterVolumeLevelScalar()
                        .map_err(|e| ActionError::ExecutionFailed(format!("get volume: {e}")))?;
                    let next = (current + f32::from(*delta) / 100.0).clamp(0.0, 1.0);
                    volume
                        .SetMasterVolumeLevelScalar(next, std::ptr::null())
                        .map_err(|e| ActionError::ExecutionFailed(format!("step volume: {e}")))?;
                    Ok(format!(
                        "stepped volume to {}%",
                        (next * 100.0).round() as u8
                    ))
                }
                AudioOp::ToggleMute => {
                    let muted = volume
                        .GetMute()
                        .map_err(|e| ActionError::ExecutionFailed(format!("get mute: {e}")))?
                        .as_bool();
                    volume
                        .SetMute(!muted, std::ptr::null())
                        .map_err(|e| ActionError::ExecutionFailed(format!("set mute: {e}")))?;
                    Ok(if !muted {
                        "muted audio endpoint".to_string()
                    } else {
                        "unmuted audio endpoint".to_string()
                    })
                }
                AudioOp::SwitchDefaultOutput(name) => Err(ActionError::ExecutionFailed(format!(
                    "switching default output to '{name}' is queued for audio-policy module"
                ))),
            }
        })();

        if should_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
pub fn apply_audio_action(_target: &AudioTarget, _op: &AudioOp) -> Result<String, ActionError> {
    Err(ActionError::ExecutionFailed(
        "Core Audio backend is only available on Windows".to_string(),
    ))
}
