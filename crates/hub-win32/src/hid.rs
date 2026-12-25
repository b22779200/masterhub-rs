//! Native Windows user-mode HID discovery with dynamic `HidP_GetCaps`.
//!
//! Design guarantees:
//! - Never requires vendor-defined usage pages (`usagePage` 0x0C works seamlessly).
//! - Never hardcodes input/output/feature report byte lengths.
//! - Never exposes raw USB HID device paths or serial numbers outside this module.

#[cfg(windows)]
use crate::privacy::OpaqueIdHasher;
use hub_hal::{DeviceDescriptor, HalError, HidCapabilities, HidTransport, ModuleModel};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const COOLER_MASTER_VID: u16 = 0x2516;

/// Native user-mode Windows HID transport.
///
/// Logical IDs are salted per transport. Clones share the salt and the discovered devices, so
/// threads that have to agree on the ID of a device must use clones of one transport.
#[derive(Clone)]
pub struct Win32HidTransport {
    #[cfg(windows)]
    vid: u16,
    #[cfg(windows)]
    hasher: OpaqueIdHasher,
    /// Private mapping from sanitized logical ID to raw OS HID path (never exported).
    raw_paths: Arc<Mutex<HashMap<String, DiscoveredDevice>>>,
}

impl Default for Win32HidTransport {
    fn default() -> Self {
        Self::new(COOLER_MASTER_VID)
    }
}

impl Win32HidTransport {
    pub fn new(vid: u16) -> Self {
        #[cfg(not(windows))]
        let _ = vid;
        Self {
            #[cfg(windows)]
            vid,
            #[cfg(windows)]
            hasher: OpaqueIdHasher::with_random_session_salt(),
            raw_paths: Arc::default(),
        }
    }

    /// Classifies a Cooler Master product string into a `ModuleModel` without hardcoding PIDs.
    pub fn classify_product_name(product: &str, pid: u16) -> ModuleModel {
        let upper = product.to_ascii_uppercase();
        if upper.contains("M0064") || upper.contains("BASE") {
            ModuleModel::M0064
        } else if ["M4315", "15-KEY", "15KEY", "15XKEY"]
            .iter()
            .any(|name| upper.contains(name))
        {
            ModuleModel::M4315
        } else if upper.contains("M003K") || upper.contains("3-KNOB") || upper.contains("ENCODER") {
            ModuleModel::M003K
        } else if upper.contains("M032LE") || upper.contains("ROLLER") {
            ModuleModel::M032LE
        } else if upper.contains("M131E") || upper.contains("IPS") || upper.contains("DIAL") {
            ModuleModel::M131E
        } else if upper.contains("M005S") || upper.contains("FADER") || upper.contains("SLIDER") {
            ModuleModel::M005S
        } else {
            ModuleModel::Unknown(format!("PID_{pid:04X}"))
        }
    }
}

impl HidTransport for Win32HidTransport {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        #[cfg(windows)]
        {
            discover_windows_hid(self.vid, &self.hasher, &self.raw_paths)
        }
        #[cfg(not(windows))]
        {
            Ok(Vec::new())
        }
    }

    fn poll_input(&mut self, logical_id: &str) -> Result<Option<Vec<u8>>, HalError> {
        let device = self.device(logical_id)?;
        #[cfg(windows)]
        {
            native_io(&device, Operation::Read, &[])
        }
        #[cfg(not(windows))]
        {
            let _ = device;
            Ok(None)
        }
    }
    fn write_output(&mut self, logical_id: &str, payload: &[u8]) -> Result<(), HalError> {
        let device = self.device(logical_id)?;
        validate_length(payload, device.capabilities.output_report_bytes)?;
        #[cfg(windows)]
        {
            native_io(&device, Operation::Output, payload)?;
        }
        Ok(())
    }
    fn write_feature(&mut self, logical_id: &str, payload: &[u8]) -> Result<(), HalError> {
        let device = self.device(logical_id)?;
        validate_length(payload, device.capabilities.feature_report_bytes)?;
        #[cfg(windows)]
        {
            native_io(&device, Operation::Feature, payload)?;
        }
        Ok(())
    }
}

#[derive(Clone)]
struct DiscoveredDevice {
    #[cfg(windows)]
    path: String,
    capabilities: HidCapabilities,
}
impl Win32HidTransport {
    fn device(&self, logical_id: &str) -> Result<DiscoveredDevice, HalError> {
        self.raw_paths
            .lock()
            .map_err(|_| io_error("HID device state unavailable", std::io::ErrorKind::Other))?
            .get(logical_id)
            .cloned()
            .ok_or_else(|| HalError::DeviceNotFound("unknown logical device".into()))
    }
}
fn io_error(message: &str, kind: std::io::ErrorKind) -> HalError {
    HalError::Io(std::io::Error::new(kind, message))
}
fn validate_length(payload: &[u8], max: usize) -> Result<(), HalError> {
    if payload.len() > max {
        return Err(HalError::ReportTooLarge {
            actual: payload.len(),
            max,
        });
    }
    if payload.is_empty() || max == 0 {
        return Err(io_error(
            "HID report requires a report ID and supported capability",
            std::io::ErrorKind::InvalidInput,
        ));
    }
    Ok(())
}

#[cfg(windows)]
enum Operation {
    Read,
    Output,
    Feature,
}

/// Each call owns its handle, event, OVERLAPPED and buffers until completion.
/// A bounded read returns None after cancellation has been drained, so no OS operation
/// can outlive Rust storage. No native path/error text crosses this boundary.
#[cfg(windows)]
fn native_io(
    device: &DiscoveredDevice,
    operation: Operation,
    payload: &[u8],
) -> Result<Option<Vec<u8>>, HalError> {
    use windows::core::PCWSTR;
    use windows::Win32::Devices::HumanInterfaceDevice::HidD_SetFeature;
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED,
        ERROR_SHARING_VIOLATION, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_EXISTING,
    };
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
    let path: Vec<u16> = device.path.encode_utf16().chain(Some(0)).collect();
    let access = match operation {
        Operation::Read => GENERIC_READ.0,
        _ => GENERIC_WRITE.0,
    };
    // SAFETY: Valid terminated path; handles have RAII cleanup; buffers and OVERLAPPED
    // remain live until completion, including the cancellation path.
    unsafe {
        let handle = Handle(CreateFileW(PCWSTR(path.as_ptr()), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).map_err(|error| {
            let code = error.code();
            if code == ERROR_ACCESS_DENIED.to_hresult() || code == ERROR_SHARING_VIOLATION.to_hresult() {
                io_error("HID access denied or device busy; close competing hardware software and retry", std::io::ErrorKind::PermissionDenied)
            } else { io_error("HID device could not be opened; reconnect and rediscover", std::io::ErrorKind::NotConnected) }
        })?);
        let limit = match operation {
            Operation::Read => device.capabilities.input_report_bytes,
            Operation::Output => device.capabilities.output_report_bytes,
            Operation::Feature => device.capabilities.feature_report_bytes,
        };
        if limit == 0 || limit > u32::MAX as usize {
            return Err(io_error(
                "unsupported HID report capability",
                std::io::ErrorKind::InvalidInput,
            ));
        }
        let mut buffer = vec![0u8; limit];
        if !matches!(operation, Operation::Read) {
            buffer[..payload.len()].copy_from_slice(payload);
        }
        if matches!(operation, Operation::Feature) {
            if !HidD_SetFeature(handle.0, buffer.as_ptr().cast(), buffer.len() as u32) {
                return Err(io_error(
                    "HID feature write failed",
                    std::io::ErrorKind::Other,
                ));
            }
            return Ok(None);
        }
        let event = Handle(
            CreateEventW(None, true, false, PCWSTR::null()).map_err(|_| {
                io_error(
                    "HID completion event unavailable",
                    std::io::ErrorKind::Other,
                )
            })?,
        );
        let mut overlapped = OVERLAPPED {
            hEvent: event.0,
            ..Default::default()
        };
        let read = matches!(operation, Operation::Read);
        let started = if read {
            ReadFile(handle.0, Some(&mut buffer), None, Some(&mut overlapped))
        } else {
            WriteFile(handle.0, Some(&buffer), None, Some(&mut overlapped))
        };
        if let Err(error) = started {
            if error.code() != ERROR_IO_PENDING.to_hresult() {
                return Err(io_error(
                    "HID report operation failed",
                    std::io::ErrorKind::Other,
                ));
            }
        }
        let wait = WaitForSingleObject(event.0, if read { 5 } else { 1000 });
        if wait != WAIT_OBJECT_0 {
            let _ = CancelIoEx(handle.0, Some(&overlapped));
            let mut transferred = 0;
            let completed = GetOverlappedResult(handle.0, &overlapped, &mut transferred, true);
            // Completion may race cancellation; preserve a report that did complete.
            if completed.is_ok() {
                if read {
                    buffer.truncate(transferred as usize);
                    return Ok(Some(buffer));
                }
                if transferred as usize == limit {
                    return Ok(None);
                }
            }
            if wait != WAIT_TIMEOUT
                || completed.is_err_and(|e| e.code() != ERROR_OPERATION_ABORTED.to_hresult())
            {
                return Err(io_error(
                    "HID report wait or completion failed",
                    std::io::ErrorKind::Other,
                ));
            }
            return if read {
                Ok(None)
            } else {
                Err(io_error(
                    "HID output timed out or was incomplete",
                    std::io::ErrorKind::TimedOut,
                ))
            };
        }
        let mut transferred = 0;
        GetOverlappedResult(handle.0, &overlapped, &mut transferred, false)
            .map_err(|_| io_error("HID report completion failed", std::io::ErrorKind::Other))?;
        if read {
            buffer.truncate(transferred as usize);
            Ok(Some(buffer))
        } else if transferred as usize != limit {
            Err(io_error(
                "HID output was incomplete",
                std::io::ErrorKind::WriteZero,
            ))
        } else {
            Ok(None)
        }
    }
}

#[cfg(windows)]
fn discover_windows_hid(
    target_vid: u16,
    hasher: &OpaqueIdHasher,
    raw_paths: &Mutex<HashMap<String, DiscoveredDevice>>,
) -> Result<Vec<DeviceDescriptor>, HalError> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::core::PCWSTR;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
        SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
        SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
        HidD_GetProductString, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
    };
    use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    let mut descriptors = Vec::new();
    let mut path_map = HashMap::new();

    // SAFETY: Standard SetupAPI + HidD read-only device enumeration with explicit cleanup.
    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let Ok(dev_info) = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            raw_paths
                .lock()
                .map_err(|_| io_error("HID device state unavailable", std::io::ErrorKind::Other))?
                .clear();
            return Err(io_error(
                "HID enumeration could not be started",
                std::io::ErrorKind::Other,
            ));
        };

        let mut index = 0u32;
        loop {
            let mut iface_data = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(dev_info, None, &hid_guid, index, &mut iface_data)
                .is_err()
            {
                break;
            }
            index += 1;

            let mut required_size = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                None,
                0,
                Some(&mut required_size),
                None,
            );
            if required_size == 0 {
                continue;
            }

            // Allocate suitably aligned storage for the SetupAPI detail structure.
            let mut buffer =
                vec![0usize; (required_size as usize).div_ceil(std::mem::size_of::<usize>())];
            let detail = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;

            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                Some(detail),
                required_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = (*detail).DevicePath.as_ptr();
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 {
                len += 1;
            }
            let wide = std::slice::from_raw_parts(path_ptr, len);
            let raw_path = OsString::from_wide(wide).to_string_lossy().into_owned();

            // Open with 0 desired access (metadata/capability query only — works even if another
            // process holds read/write access, and requires zero elevation).
            let handle = CreateFileW(
                PCWSTR(path_ptr),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            );
            let Ok(handle) = handle else {
                continue;
            };
            if handle == INVALID_HANDLE_VALUE {
                continue;
            }

            let mut attrs = HIDD_ATTRIBUTES {
                Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
                ..Default::default()
            };
            let ok_attrs = HidD_GetAttributes(handle, &mut attrs);
            if ok_attrs && attrs.VendorID == target_vid {
                let mut product_buf = [0u16; 128];
                let product_name = if HidD_GetProductString(
                    handle,
                    product_buf.as_mut_ptr() as *mut _,
                    (product_buf.len() * 2) as u32,
                ) {
                    let plen = product_buf
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(product_buf.len());
                    String::from_utf16_lossy(&product_buf[..plen])
                        .trim()
                        .to_string()
                } else {
                    String::new()
                };

                let mut preparsed = PHIDP_PREPARSED_DATA::default();
                if HidD_GetPreparsedData(handle, &mut preparsed) {
                    let mut caps = HIDP_CAPS::default();
                    let caps_ok = HidP_GetCaps(preparsed, &mut caps).is_ok();
                    let _ = HidD_FreePreparsedData(preparsed);

                    if caps_ok {
                        let model = Win32HidTransport::classify_product_name(
                            &product_name,
                            attrs.ProductID,
                        );
                        let logical_id = hasher.logical_id(&model, &raw_path);
                        // Export only a known model label, never arbitrary firmware strings.
                        let display_name = format!("MasterHUB {}", model.as_code());
                        let capabilities = HidCapabilities {
                            input_report_bytes: usize::from(caps.InputReportByteLength),
                            output_report_bytes: usize::from(caps.OutputReportByteLength),
                            feature_report_bytes: usize::from(caps.FeatureReportByteLength),
                            usage_page: caps.UsagePage,
                            usage: caps.Usage,
                        };
                        path_map.insert(
                            logical_id.clone(),
                            DiscoveredDevice {
                                path: raw_path,
                                capabilities: capabilities.clone(),
                            },
                        );
                        descriptors.push(DeviceDescriptor {
                            logical_id,
                            model,
                            display_name,
                            capabilities,
                            simulated: false,
                        });
                    }
                }
            }

            let _ = CloseHandle(handle);
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }

    *raw_paths
        .lock()
        .map_err(|_| io_error("HID device state unavailable", std::io::ErrorKind::Other))? =
        path_map;

    Ok(descriptors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_device(limit: usize) -> DiscoveredDevice {
        DiscoveredDevice {
            #[cfg(windows)]
            path: "nonexistent-test-device".into(),
            capabilities: HidCapabilities {
                input_report_bytes: limit,
                output_report_bytes: limit,
                feature_report_bytes: limit,
                usage_page: 0,
                usage: 0,
            },
        }
    }
    #[test]
    fn oversized_reports_are_blocked_before_opening_device() {
        let mut transport = Win32HidTransport::default();
        for limit in [1, 64, 320] {
            transport
                .raw_paths
                .lock()
                .unwrap()
                .insert("sim".into(), fake_device(limit));
            for error in [
                transport
                    .write_output("sim", &vec![0; limit + 1])
                    .unwrap_err(),
                transport
                    .write_feature("sim", &vec![0; limit + 1])
                    .unwrap_err(),
            ] {
                assert!(
                    matches!(error, HalError::ReportTooLarge {actual, max} if actual == limit+1 && max == limit)
                );
            }
            assert!(validate_length(&vec![0; limit], limit).is_ok());
        }
        assert!(validate_length(&[], 0).is_err());
    }
    #[test]
    fn clones_name_and_find_the_same_devices() {
        let transport = Win32HidTransport::default();
        let mut clone = transport.clone();
        #[cfg(windows)]
        assert_eq!(
            transport.hasher.logical_id(&ModuleModel::M4315, "path"),
            clone.hasher.logical_id(&ModuleModel::M4315, "path")
        );
        transport
            .raw_paths
            .lock()
            .unwrap()
            .insert("sim".into(), fake_device(64));
        assert!(matches!(
            clone.write_output("sim", &[0; 65]),
            Err(HalError::ReportTooLarge { .. })
        ));
    }
    #[test]
    fn unknown_device_is_safe_and_does_not_echo_untrusted_ids() {
        let mut transport = Win32HidTransport::default();
        let untrusted = "untrusted-device-identifier";
        for error in [
            transport.poll_input(untrusted).unwrap_err(),
            transport.write_output(untrusted, &[0]).unwrap_err(),
            transport.write_feature(untrusted, &[0]).unwrap_err(),
        ] {
            assert!(matches!(error, HalError::DeviceNotFound(_)));
            assert!(!error.to_string().contains(untrusted));
        }
    }
    #[cfg(windows)]
    #[test]
    fn open_failure_is_structured_and_sanitized() {
        let mut transport = Win32HidTransport::default();
        transport
            .raw_paths
            .lock()
            .unwrap()
            .insert("sim".into(), fake_device(64));
        for error in [
            transport.poll_input("sim").unwrap_err(),
            transport.write_output("sim", &[0]).unwrap_err(),
            transport.write_feature("sim", &[0]).unwrap_err(),
        ] {
            assert!(matches!(error, HalError::Io(_)));
            assert!(!error.to_string().contains("nonexistent-test-device"));
        }
    }

    #[test]
    fn product_classifier_identifies_all_six_modules_and_unknown() {
        assert_eq!(
            Win32HidTransport::classify_product_name("Cooler Master M0064 Base", 0x0001),
            ModuleModel::M0064
        );
        assert_eq!(
            Win32HidTransport::classify_product_name("MasterHUB M4315", 0x0002),
            ModuleModel::M4315
        );
        assert_eq!(
            Win32HidTransport::classify_product_name("MasterHUB M003K", 0x0003),
            ModuleModel::M003K
        );
        assert_eq!(
            Win32HidTransport::classify_product_name("MasterHUB M032LE", 0x0004),
            ModuleModel::M032LE
        );
        assert_eq!(
            Win32HidTransport::classify_product_name("MasterHUB M131E", 0x0005),
            ModuleModel::M131E
        );
        assert_eq!(
            Win32HidTransport::classify_product_name("MasterHUB M005S", 0x0006),
            ModuleModel::M005S
        );
        assert_eq!(
            Win32HidTransport::classify_product_name("Future Module", 0x0ABC),
            ModuleModel::Unknown("PID_0ABC".to_string())
        );
    }

    /// Product names as connected modules reported them. The key panel has an IPS screen too.
    #[test]
    fn product_classifier_knows_the_names_that_real_modules_report() {
        for (product, model) in [
            ("Base, 4x6", ModuleModel::M0064),
            ("15xKey w/ IPS, 4x3", ModuleModel::M4315),
            ("2xRoller, 4x1", ModuleModel::M032LE),
            ("1xDial w/ IPS, 2x2", ModuleModel::M131E),
        ] {
            assert_eq!(
                Win32HidTransport::classify_product_name(product, 0),
                model,
                "{product}"
            );
        }
    }

    #[test]
    fn native_hid_discover_is_safe_without_physical_hardware() {
        let transport = Win32HidTransport::default();
        let devices = transport.discover().unwrap();
        // On machines with or without hardware, discovery must succeed and never leak raw paths.
        for dev in &devices {
            assert!(dev.logical_id.starts_with("hid-"));
            assert!(!dev.logical_id.contains("\\\\?\\"));
        }
    }
}
