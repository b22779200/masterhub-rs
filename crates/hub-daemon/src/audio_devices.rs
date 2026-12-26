//! Speakers, headphones and microphones that the console can offer in a list.
use hub_actions::ActionError;
use hub_win32::audio_endpoints::{list_audio_endpoints, AudioEndpoint, AudioFlow};
use serde_json::{json, Value};

/// Lists the active devices of one direction. Tests bring their own.
pub type AudioLister =
    Box<dyn Fn(AudioFlow) -> Result<Vec<AudioEndpoint>, ActionError> + Send + Sync>;

/// Volume in percent and mute of the default output, only for showing. Tests bring their own.
pub type VolumeReader = Box<dyn Fn() -> Option<(u8, bool)> + Send + Sync>;

pub(crate) fn volume_of_this_computer() -> VolumeReader {
    Box::new(|| {
        let look = std::thread::spawn(hub_win32::audio::computer_volume_now);
        look.join().ok().flatten()
    })
}

/// The devices of this computer. A fresh thread keeps COM out of the thread of the tray.
pub(crate) fn of_this_computer() -> AudioLister {
    Box::new(|flow| {
        std::thread::spawn(move || list_audio_endpoints(flow))
            .join()
            .unwrap_or_else(|_| Err(unavailable()))
    })
}

pub(crate) fn none() -> AudioLister {
    Box::new(|_| Err(unavailable()))
}

fn unavailable() -> ActionError {
    ActionError::ExecutionFailed("audio devices are not available".into())
}

/// Invented devices for virtual mode, which never looks at the real ones.
fn samples(flow: AudioFlow) -> Vec<AudioEndpoint> {
    let names: &[(&str, &'static str)] = match flow {
        AudioFlow::Output => &[
            ("virtual-speakers", "主喇叭（模擬）"),
            ("virtual-headphones", "耳機（模擬）"),
        ],
        AudioFlow::Input => &[("virtual-microphone", "麥克風（模擬）")],
    };
    names
        .iter()
        .map(|(id, name)| AudioEndpoint {
            id: (*id).into(),
            name: hub_lang::tr(name).into(),
            flow,
        })
        .collect()
}

/// `hub-win32` already hides the Windows ID. This keeps it from ever reaching the page if a
/// driver puts one into the name of its device.
fn holds_windows_id(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.contains("}.{") || text.contains("{0.0.")
}

/// `{simulated, outputs, inputs}`, each device with an opaque `id` and its `name`.
pub(crate) fn describe(native: bool, list: &AudioLister) -> Result<Value, ActionError> {
    let devices = |flow| -> Result<Vec<Value>, ActionError> {
        let found = if native { list(flow)? } else { samples(flow) };
        Ok(found
            .into_iter()
            .filter(|device| {
                device.flow == flow
                    && !device.name.trim().is_empty()
                    && !holds_windows_id(&device.name)
                    && !holds_windows_id(&device.id)
            })
            .map(|device| json!({"id": device.id, "name": device.name}))
            .collect())
    };
    Ok(json!({
        "simulated": !native,
        "outputs": devices(AudioFlow::Output)?,
        "inputs": devices(AudioFlow::Input)?,
    }))
}
