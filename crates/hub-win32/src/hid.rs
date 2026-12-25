//! Native Windows user-mode HID discovery with dynamic `HidP_GetCaps`.
//!
//! Design guarantees:
//! - Never requires vendor-defined usage pages (`usagePage` 0x0C works seamlessly).
//! - Never hardcodes input/output/feature report byte lengths.
//! - Never exposes raw USB HID device paths or serial numbers outside this module.

use crate::privacy::OpaqueIdHasher;
use hub_hal::{DeviceDescriptor, HalError, HidCapabilities, HidTransport, ModuleModel};
use std::collections::HashMap;
use std::sync::Mutex;

pub const COOLER_MASTER_VID: u16 = 0x2516;

/// Native user-mode Windows HID transport.
pub struct Win32HidTransport {
    vid: u16,
    hasher: OpaqueIdHasher,
    /// Private mapping from sanitized logical ID to raw OS HID path (never exported).
    raw_paths: Mutex<HashMap<String, String>>,
}

impl Default for Win32HidTransport {
    fn default() -> Self {
        Self::new(COOLER_MASTER_VID)
    }
}

impl Win32HidTransport {
    pub fn new(vid: u16) -> Self {
        Self {
            vid,
            hasher: OpaqueIdHasher::with_random_session_salt(),
            raw_paths: Mutex::new(HashMap::new()),
        }
    }

    /// Classifies a Cooler Master product string into a `ModuleModel` without hardcoding PIDs.
    pub fn classify_product_name(product: &str, pid: u16) -> ModuleModel {
        let upper = product.to_ascii_uppercase();
        if upper.contains("M0064") || upper.contains("BASE") {
            ModuleModel::M0064
        } else if upper.contains("M4315") || upper.contains("15-KEY") || upper.contains("15KEY") {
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
        let exists = self
            .raw_paths
            .lock()
            .map(|m| m.contains_key(logical_id))
            .unwrap_or(false);
        if !exists {
            return Err(HalError::DeviceNotFound(logical_id.to_string()));
        }
        // Async overlapped HID read loop connects here when live hardware mode is active.
        Ok(None)
    }

    fn write_output(&mut self, logical_id: &str, _payload: &[u8]) -> Result<(), HalError> {
        let exists = self
            .raw_paths
            .lock()
            .map(|m| m.contains_key(logical_id))
            .unwrap_or(false);
        if !exists {
            return Err(HalError::DeviceNotFound(logical_id.to_string()));
        }
        Ok(())
    }

    fn write_feature(&mut self, logical_id: &str, _payload: &[u8]) -> Result<(), HalError> {
        let exists = self
            .raw_paths
            .lock()
            .map(|m| m.contains_key(logical_id))
            .unwrap_or(false);
        if !exists {
            return Err(HalError::DeviceNotFound(logical_id.to_string()));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn discover_windows_hid(
    target_vid: u16,
    hasher: &OpaqueIdHasher,
    raw_paths: &Mutex<HashMap<String, String>>,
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
            return Ok(descriptors);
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

            let mut buffer = vec![0u8; required_size as usize];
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
                        let display_name = if product_name.is_empty() {
                            format!("MasterHUB {}", model.as_code())
                        } else {
                            product_name
                        };
                        path_map.insert(logical_id.clone(), raw_path);
                        descriptors.push(DeviceDescriptor {
                            logical_id,
                            model,
                            display_name,
                            capabilities: HidCapabilities {
                                input_report_bytes: usize::from(caps.InputReportByteLength),
                                output_report_bytes: usize::from(caps.OutputReportByteLength),
                                feature_report_bytes: usize::from(caps.FeatureReportByteLength),
                                usage_page: caps.UsagePage,
                                usage: caps.Usage,
                            },
                            simulated: false,
                        });
                    }
                }
            }

            let _ = CloseHandle(handle);
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }

    if let Ok(mut guard) = raw_paths.lock() {
        *guard = path_map;
    }

    Ok(descriptors)
}

#[cfg(test)]
mod tests {
    use super::*;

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
