//! Active Core Audio endpoints. Native identifiers never cross the public API.
use hub_actions::ActionError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFlow {
    Output,
    Input,
}

/// Friendly names are user-visible and can contain user-supplied text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEndpoint {
    pub id: String,
    pub name: String,
    pub flow: AudioFlow,
}

/// Exact names take precedence over substrings. Ambiguity always fails closed.
pub fn match_endpoint<'a>(
    endpoints: &'a [AudioEndpoint],
    name: &str,
) -> Result<&'a AudioEndpoint, ActionError> {
    let query = name.trim().to_lowercase();
    if query.is_empty() {
        return Err(failure("empty endpoint name"));
    }
    let exact: Vec<_> = endpoints
        .iter()
        .filter(|e| e.name.to_lowercase() == query)
        .collect();
    let matches = if exact.is_empty() {
        endpoints
            .iter()
            .filter(|e| e.name.to_lowercase().contains(&query))
            .collect()
    } else {
        exact
    };
    match matches.as_slice() {
        [endpoint] => Ok(endpoint),
        [] => Err(failure("no matching active audio endpoint")),
        _ => Err(failure("ambiguous active audio endpoint name")),
    }
}

/// Which of two outputs has its turn: the second if the first is in use. One that is not plugged in
/// is named, because nothing else would explain why nothing happens.
#[cfg(any(windows, test))]
fn other_output<'a>(
    outputs: &'a [AudioEndpoint],
    in_use: Option<&str>,
    first: &str,
    second: &str,
) -> Result<&'a AudioEndpoint, ActionError> {
    let first_in_use = match_endpoint(outputs, first).is_ok_and(|e| Some(e.id.as_str()) == in_use);
    let name = if first_in_use { second } else { first };
    match_endpoint(outputs, name)
        .map_err(|_| ActionError::Told(hub_lang::fill("找不到「{0}」，可能沒有接上", &[&name])))
}

fn failure(message: &str) -> ActionError {
    ActionError::ExecutionFailed(message.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioRole {
    Console,
    Multimedia,
    Communications,
}

/// Injectable policy boundary. IDs are opaque; native resolution stays in the backend.
pub trait AudioPolicy {
    fn outputs(&mut self) -> Result<Vec<AudioEndpoint>, ActionError>;
    fn set_default(&mut self, id: &str, role: AudioRole) -> Result<(), ActionError>;
}

/// Switch all three roles, reporting partial success without exposing native errors/IDs.
pub fn switch_default_output_with(
    policy: &mut impl AudioPolicy,
    name: &str,
) -> Result<String, ActionError> {
    let endpoints = policy.outputs()?;
    let outputs: Vec<_> = endpoints
        .into_iter()
        .filter(|e| e.flow == AudioFlow::Output)
        .collect();
    let endpoint = match_endpoint(&outputs, name)?;
    if outputs.iter().filter(|e| e.id == endpoint.id).count() != 1 {
        return Err(failure("ambiguous opaque audio endpoint ID"));
    }
    for role in [
        AudioRole::Console,
        AudioRole::Multimedia,
        AudioRole::Communications,
    ] {
        policy.set_default(&endpoint.id, role).map_err(|_| {
            failure(&format!(
                "default output switch failed at {role:?}; earlier roles may have changed"
            ))
        })?;
    }
    Ok("switched default output for all audio roles".into())
}

#[cfg(not(windows))]
pub fn list_audio_endpoints(_flow: AudioFlow) -> Result<Vec<AudioEndpoint>, ActionError> {
    Err(failure(
        "Core Audio endpoint enumeration is only available on Windows",
    ))
}

#[cfg(windows)]
pub use native::list_audio_endpoints;

#[cfg(windows)]
pub(crate) mod native {
    use super::*;
    use crate::OpaqueIdHasher;
    use std::sync::OnceLock;
    use windows::core::{IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, PCWSTR, PWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        eCapture, eMultimedia, eRender, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
        DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
    };

    pub(crate) struct ComGuard;
    impl ComGuard {
        pub(crate) fn new() -> Result<Self, ActionError> {
            // SAFETY: COM is initialized for this thread; only successful calls are balanced.
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }
                .map_err(|_| failure("initialize Core Audio COM"))?;
            Ok(Self)
        }
    }
    impl Drop for ComGuard {
        fn drop(&mut self) {
            // SAFETY: Balances this guard's successful initialization.
            unsafe { CoUninitialize() };
        }
    }

    struct TaskString(PWSTR);
    impl Drop for TaskString {
        fn drop(&mut self) {
            // SAFETY: Both GetId and PropVariantToStringAlloc allocate with CoTaskMemAlloc.
            unsafe { CoTaskMemFree(Some(self.0 .0.cast())) };
        }
    }

    struct NativeEndpoint {
        public: AudioEndpoint,
        device: IMMDevice,
    }

    fn hasher() -> &'static OpaqueIdHasher {
        static HASHER: OnceLock<OpaqueIdHasher> = OnceLock::new();
        HASHER.get_or_init(OpaqueIdHasher::with_random_session_salt)
    }

    fn enumerate(flow: AudioFlow) -> Result<Vec<NativeEndpoint>, ActionError> {
        let hasher = hasher();
        // SAFETY: Caller holds ComGuard; interfaces and allocated strings remain local.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|_| failure("create endpoint enumerator"))?;
            let devices = enumerator
                .EnumAudioEndpoints(
                    match flow {
                        AudioFlow::Output => eRender,
                        AudioFlow::Input => eCapture,
                    },
                    DEVICE_STATE_ACTIVE,
                )
                .map_err(|_| failure("enumerate active audio endpoints"))?;
            let count = devices
                .GetCount()
                .map_err(|_| failure("count audio endpoints"))?;
            let mut result = Vec::new();
            for index in 0..count {
                let device = devices
                    .Item(index)
                    .map_err(|_| failure("get audio endpoint"))?;
                let raw = TaskString(
                    device
                        .GetId()
                        .map_err(|_| failure("read audio endpoint ID"))?,
                );
                let raw = raw
                    .0
                    .to_string()
                    .map_err(|_| failure("decode audio endpoint ID"))?;
                let store = device
                    .OpenPropertyStore(STGM_READ)
                    .map_err(|_| failure("open endpoint properties"))?;
                let value = store
                    .GetValue(&PKEY_Device_FriendlyName)
                    .map_err(|_| failure("read endpoint friendly name"))?;
                let name = TaskString(
                    PropVariantToStringAlloc(&value)
                        .map_err(|_| failure("convert endpoint friendly name"))?,
                );
                let name = name
                    .0
                    .to_string()
                    .map_err(|_| failure("decode endpoint friendly name"))?;
                result.push(NativeEndpoint {
                    public: AudioEndpoint {
                        id: hasher.namespaced_id("audio", &raw),
                        name,
                        flow,
                    },
                    device,
                });
            }
            Ok(result)
        }
    }

    pub fn list_audio_endpoints(flow: AudioFlow) -> Result<Vec<AudioEndpoint>, ActionError> {
        let _com = ComGuard::new()?;
        Ok(enumerate(flow)?.into_iter().map(|e| e.public).collect())
    }

    pub(crate) fn named_device(name: &str) -> Result<IMMDevice, ActionError> {
        let mut devices = enumerate(AudioFlow::Output)?;
        devices.extend(enumerate(AudioFlow::Input)?);
        let endpoints: Vec<_> = devices.iter().map(|e| e.public.clone()).collect();
        let selected = match_endpoint(&endpoints, name)?;
        let index = endpoints
            .iter()
            .position(|e| std::ptr::eq(e, selected))
            .ok_or_else(|| failure("audio endpoint disappeared"))?;
        Ok(devices.swap_remove(index).device)
    }

    // IPolicyConfig (Windows 7+): IUnknown, ten preceding methods, SetDefaultEndpoint.
    // The undocumented ABI is intentionally isolated; no other methods are invoked.
    #[repr(C)]
    struct PolicyVtable {
        base: IUnknown_Vtbl,
        preceding: [usize; 10],
        set_default: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, i32) -> HRESULT,
    }
    #[repr(transparent)]
    #[derive(Clone)]
    struct PolicyConfig(IUnknown);
    // SAFETY: IPolicyConfig is an IUnknown COM interface with the ABI above.
    unsafe impl Interface for PolicyConfig {
        type Vtable = PolicyVtable;
        const IID: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    }

    struct NativePolicy {
        devices: Vec<NativeEndpoint>,
        policy: PolicyConfig,
    }
    impl AudioPolicy for NativePolicy {
        fn outputs(&mut self) -> Result<Vec<AudioEndpoint>, ActionError> {
            Ok(self.devices.iter().map(|e| e.public.clone()).collect())
        }
        fn set_default(&mut self, id: &str, role: AudioRole) -> Result<(), ActionError> {
            let endpoint = self
                .devices
                .iter()
                .find(|e| e.public.id == id)
                .ok_or_else(|| failure("audio endpoint disappeared"))?;
            // SAFETY: Valid COM instance and live, NUL-terminated native device ID; no pointers escape.
            unsafe {
                let raw = TaskString(
                    endpoint
                        .device
                        .GetId()
                        .map_err(|_| failure("read switch endpoint ID"))?,
                );
                (self.policy.vtable().set_default)(
                    self.policy.as_raw(),
                    PCWSTR(raw.0 .0),
                    match role {
                        AudioRole::Console => 0,
                        AudioRole::Multimedia => 1,
                        AudioRole::Communications => 2,
                    },
                )
                .ok()
                .map_err(|_| failure("PolicyConfig SetDefaultEndpoint failed"))
            }
        }
    }

    /// The one that Windows uses now, as an opaque ID.
    fn default_output() -> Option<String> {
        // SAFETY: Caller holds ComGuard; the string is freed after it was copied.
        let raw = unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .ok()?;
            TaskString(device.GetId().ok()?).0.to_string().ok()?
        };
        Some(hasher().namespaced_id("audio", &raw))
    }

    pub(crate) fn swap_default_output(first: &str, second: &str) -> Result<String, ActionError> {
        let _com = ComGuard::new()?;
        let outputs: Vec<_> = enumerate(AudioFlow::Output)?
            .into_iter()
            .map(|e| e.public)
            .collect();
        let name = &other_output(&outputs, default_output().as_deref(), first, second)?.name;
        switch_default_output(name)?;
        Ok(hub_lang::fill("聲音改從「{0}」出來", &[&name]))
    }

    pub(crate) fn switch_default_output(name: &str) -> Result<String, ActionError> {
        let _com = ComGuard::new()?;
        let devices = enumerate(AudioFlow::Output)?;
        // Validate before creating the undocumented policy object.
        match_endpoint(
            &devices.iter().map(|e| e.public.clone()).collect::<Vec<_>>(),
            name,
        )?;
        // SAFETY: The class exposes the IPolicyConfig IID and stays on this COM thread.
        let policy = unsafe {
            CoCreateInstance(
                &GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9),
                None,
                CLSCTX_ALL,
            )
        }
        .map_err(|_| failure("Core Audio PolicyConfig is unavailable"))?;
        switch_default_output_with(&mut NativePolicy { devices, policy }, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn endpoint(id: &str, name: &str) -> AudioEndpoint {
        AudioEndpoint {
            id: id.into(),
            name: name.into(),
            flow: AudioFlow::Output,
        }
    }
    #[test]
    fn matching_is_exact_first_case_insensitive_and_unambiguous() {
        let endpoints = [endpoint("a", "Speakers"), endpoint("b", "USB Speakers")];
        assert_eq!(match_endpoint(&endpoints, "  SPEAKERS ").unwrap().id, "a");
        assert_eq!(match_endpoint(&endpoints, "usb").unwrap().id, "b");
        for query in ["", "  ", "missing", "speaker"] {
            assert!(matches!(
                match_endpoint(&endpoints, query),
                Err(ActionError::ExecutionFailed(_))
            ));
        }
        assert!(match_endpoint(&[endpoint("a", "Same"), endpoint("b", "SAME")], "same").is_err());
    }
    #[derive(Default)]
    struct FakePolicy {
        endpoints: Vec<AudioEndpoint>,
        calls: Vec<(String, AudioRole)>,
        fail: Option<AudioRole>,
        fail_list: bool,
    }
    impl AudioPolicy for FakePolicy {
        fn outputs(&mut self) -> Result<Vec<AudioEndpoint>, ActionError> {
            if self.fail_list {
                return Err(failure("enumeration unavailable"));
            }
            Ok(self.endpoints.clone())
        }
        fn set_default(&mut self, id: &str, role: AudioRole) -> Result<(), ActionError> {
            self.calls.push((id.into(), role));
            if self.fail == Some(role) {
                Err(failure("private native detail"))
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn policy_switches_three_roles_and_reports_partial_failure_without_native_details() {
        let mut policy = FakePolicy {
            endpoints: vec![endpoint("opaque", "Headset")],
            ..Default::default()
        };
        switch_default_output_with(&mut policy, "HEAD").unwrap();
        assert_eq!(
            policy.calls,
            vec![
                ("opaque".into(), AudioRole::Console),
                ("opaque".into(), AudioRole::Multimedia),
                ("opaque".into(), AudioRole::Communications)
            ]
        );
        for role in [
            AudioRole::Console,
            AudioRole::Multimedia,
            AudioRole::Communications,
        ] {
            policy.calls.clear();
            policy.fail = Some(role);
            let error = switch_default_output_with(&mut policy, "headset")
                .unwrap_err()
                .to_string();
            assert!(error.contains(&format!("{role:?}")));
            assert!(!error.contains("private native detail"));
            assert_eq!(policy.calls.last().unwrap().1, role);
        }
    }
    #[test]
    fn two_outputs_take_turns() {
        let outputs = [endpoint("a", "喇叭"), endpoint("b", "耳機")];
        let next = |in_use, second| other_output(&outputs, in_use, "喇叭", second);
        assert_eq!(next(Some("a"), "耳機").unwrap().id, "b");
        assert_eq!(next(Some("b"), "耳機").unwrap().id, "a");
        // From a third one, or from none, it begins with the first.
        assert_eq!(next(Some("c"), "耳機").unwrap().id, "a");
        assert_eq!(next(None, "耳機").unwrap().id, "a");
        let missing = next(Some("a"), "藍牙").unwrap_err().to_string();
        assert!(missing.contains("找不到「藍牙」"));
    }

    #[test]
    fn invalid_selection_never_calls_policy() {
        let mut policy = FakePolicy::default();
        assert!(switch_default_output_with(&mut policy, "missing").is_err());
        policy.endpoints = vec![endpoint("a", "same"), endpoint("b", "same")];
        assert!(switch_default_output_with(&mut policy, "same").is_err());
        policy.endpoints = vec![endpoint("a", "first"), endpoint("a", "second")];
        assert!(switch_default_output_with(&mut policy, "first").is_err());
        policy.endpoints = vec![endpoint("a", "same"), endpoint("b", "same")];
        policy.endpoints[0].flow = AudioFlow::Input;
        policy.endpoints.pop();
        assert!(switch_default_output_with(&mut policy, "same").is_err());
        policy.fail_list = true;
        assert!(switch_default_output_with(&mut policy, "same").is_err());
        assert!(policy.calls.is_empty());
    }
    #[cfg(not(windows))]
    #[test]
    fn unsupported_platform_returns_structured_error() {
        assert!(matches!(
            list_audio_endpoints(AudioFlow::Output),
            Err(ActionError::ExecutionFailed(_))
        ));
    }
    #[test]
    fn opaque_ids_are_session_salted_and_hide_native_paths() {
        let first = crate::OpaqueIdHasher::with_salt(1);
        let second = crate::OpaqueIdHasher::with_salt(2);
        let native = "synthetic-native-endpoint";
        let id = first.namespaced_id("audio", native);
        assert_eq!(id, first.namespaced_id("audio", native));
        assert_ne!(id, second.namespaced_id("audio", native));
        assert!(id.starts_with("audio-"));
        assert!(!id.contains(native));
    }
}
