//! Native Windows user-mode HID discovery with dynamic `HidP_GetCaps`.
//!
//! Design guarantees:
//! - Never requires vendor-defined usage pages (`usagePage` 0x0C works seamlessly).
//! - Never hardcodes input/output/feature report byte lengths.
//! - Never exposes raw USB HID device paths or serial numbers outside this module.
//! - Never opens a device for reading or writing: reports travel through `hub-cmh` only.
//! - Never asks a device for its USB strings (product, manufacturer, serial number). The key panel
//!   answers with the memory it sends its key reports from: while it was asked for its name, presses
//!   and releases went missing, and pieces of the name turned up inside key reports.

#[cfg(windows)]
use crate::privacy::OpaqueIdHasher;
#[cfg(windows)]
use hub_hal::HidCapabilities;
use hub_hal::{DeviceDescriptor, HalError, ModuleModel};
#[cfg(windows)]
use std::collections::HashMap;
#[cfg(windows)]
use std::sync::{Arc, Mutex, PoisonError};

pub const COOLER_MASTER_VID: u16 = 0x2516;

/// Lists the modules that Windows knows, without touching them.
///
/// Logical IDs are salted per instance. Clones share the salt, so everything that has to agree on
/// the ID of a device must use clones of one instance.
#[derive(Clone)]
pub struct Win32HidDiscovery {
    #[cfg(windows)]
    vid: u16,
    #[cfg(windows)]
    hasher: OpaqueIdHasher,
    /// What Windows said about each device path, so that a device is looked up only once.
    #[cfg(windows)]
    known: Arc<Mutex<HashMap<String, HidCapabilities>>>,
}

impl Default for Win32HidDiscovery {
    fn default() -> Self {
        Self::new(COOLER_MASTER_VID)
    }
}

impl Win32HidDiscovery {
    pub fn new(vid: u16) -> Self {
        #[cfg(not(windows))]
        let _ = vid;
        Self {
            #[cfg(windows)]
            vid,
            #[cfg(windows)]
            hasher: OpaqueIdHasher::with_random_session_salt(),
            #[cfg(windows)]
            known: Arc::default(),
        }
    }

    /// The same ID that [`discover`](Self::discover) gives the device at this path.
    #[cfg(windows)]
    pub fn logical_id(&self, model: &ModuleModel, raw_path: &str) -> String {
        // Windows ignores the case, and not every way to list devices spells it the same.
        self.hasher
            .logical_id(model, &raw_path.to_ascii_lowercase())
    }

    /// The model behind a USB product ID (source: `cmh-sdk`, all six observed on real modules).
    pub fn model_of_product_id(pid: u16) -> Option<ModuleModel> {
        Some(match pid {
            0x01F6 => ModuleModel::M0064,
            0x01FE => ModuleModel::M4315,
            0x0200 => ModuleModel::M005S,
            0x0202 => ModuleModel::M003K,
            0x0204 => ModuleModel::M032LE,
            0x0206 => ModuleModel::M131E,
            _ => return None,
        })
    }

    pub fn classify_product_id(pid: u16) -> ModuleModel {
        Self::model_of_product_id(pid)
            .unwrap_or_else(|| ModuleModel::Unknown(format!("PID_{pid:04X}")))
    }
}

/// Vendor and product ID in a device path. Windows writes them there itself, so nothing has to be
/// asked of the device.
#[cfg(windows)]
fn usb_ids(path: &str) -> Option<(u16, u16)> {
    let path = path.to_ascii_lowercase();
    let after = |key: &str| {
        let start = path.find(key)? + key.len();
        u16::from_str_radix(path.get(start..start + 4)?, 16).ok()
    };
    Some((after("vid_")?, after("pid_")?))
}

impl Win32HidDiscovery {
    pub fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        #[cfg(windows)]
        {
            self.discover_windows_hid()
        }
        #[cfg(not(windows))]
        {
            Ok(Vec::new())
        }
    }
}

#[cfg(windows)]
fn io_error(message: &str, kind: std::io::ErrorKind) -> HalError {
    HalError::Io(std::io::Error::new(kind, message))
}
#[cfg(windows)]
impl Win32HidDiscovery {
    fn discover_windows_hid(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use windows::core::PCWSTR;
        use windows::Win32::Devices::DeviceAndDriverInstallation::{
            SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
            SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
            SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
        };
        use windows::Win32::Devices::HumanInterfaceDevice::{
            HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps,
            HIDP_CAPS, PHIDP_PREPARSED_DATA,
        };
        use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };

        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let mut present = HashMap::new();
        let mut descriptors = Vec::new();

        // SAFETY: Standard SetupAPI + HidD read-only device enumeration with explicit cleanup.
        unsafe {
            let hid_guid = HidD_GetHidGuid();
            let Ok(dev_info) = SetupDiGetClassDevsW(
                Some(&hid_guid),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            ) else {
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

                let Some((vid, pid)) = usb_ids(&raw_path) else {
                    continue;
                };
                if vid != self.vid {
                    continue;
                }

                let capabilities = if let Some(capabilities) = known.get(&raw_path) {
                    capabilities.clone()
                } else {
                    // Open with 0 desired access (capability query only — works even if another
                    // process holds read/write access, and requires zero elevation). Windows
                    // answers it from what it read when the device was plugged in.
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
                    let mut preparsed = PHIDP_PREPARSED_DATA::default();
                    let mut caps = HIDP_CAPS::default();
                    let mut caps_ok = false;
                    if HidD_GetPreparsedData(handle, &mut preparsed) {
                        caps_ok = HidP_GetCaps(preparsed, &mut caps).is_ok();
                        let _ = HidD_FreePreparsedData(preparsed);
                    }
                    let _ = CloseHandle(handle);
                    if !caps_ok {
                        continue;
                    }
                    HidCapabilities {
                        input_report_bytes: usize::from(caps.InputReportByteLength),
                        output_report_bytes: usize::from(caps.OutputReportByteLength),
                        feature_report_bytes: usize::from(caps.FeatureReportByteLength),
                        usage_page: caps.UsagePage,
                        usage: caps.Usage,
                    }
                };

                let model = Self::classify_product_id(pid);
                descriptors.push(DeviceDescriptor {
                    logical_id: self.logical_id(&model, &raw_path),
                    // Only a known model label.
                    display_name: format!("MasterHUB {}", model.as_code()),
                    model,
                    capabilities: capabilities.clone(),
                    simulated: false,
                    placement: None,
                });
                present.insert(raw_path, capabilities);
            }

            let _ = SetupDiDestroyDeviceInfoList(dev_info);
        }

        *known = present;
        Ok(descriptors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn clones_give_a_device_the_same_id_however_its_path_is_spelled() {
        let list = Win32HidDiscovery::default();
        let id = |list: &Win32HidDiscovery, path| list.logical_id(&ModuleModel::M4315, path);
        assert_eq!(id(&list, "Some#Path"), id(&list.clone(), "some#path"));
        assert_ne!(id(&list, "some#path"), id(&list, "some#other"));
    }

    #[test]
    fn the_product_id_tells_the_model() {
        for (pid, model) in [
            (0x01F6, ModuleModel::M0064),
            (0x01FE, ModuleModel::M4315),
            (0x0200, ModuleModel::M005S),
            (0x0202, ModuleModel::M003K),
            (0x0204, ModuleModel::M032LE),
            (0x0206, ModuleModel::M131E),
            (0x0ABC, ModuleModel::Unknown("PID_0ABC".into())),
        ] {
            assert_eq!(Win32HidDiscovery::classify_product_id(pid), model);
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_ids_come_from_the_path_and_not_from_the_device() {
        let path = r"\\?\HID#VID_2516&PID_01FE&MI_00#example#{class}";
        assert_eq!(usb_ids(path), Some((0x2516, 0x01FE)));
        for other in [
            "",
            "vid_",
            "vid_2516",
            "vid_25&pid_01fe",
            "vid_2516&pid_é1fe",
        ] {
            assert_eq!(usb_ids(other), None, "{other}");
        }
    }

    #[test]
    fn native_hid_discover_is_safe_without_physical_hardware() {
        let list = Win32HidDiscovery::default();
        let devices = list.discover().unwrap();
        // On machines with or without hardware, discovery must succeed and never leak raw paths.
        for dev in &devices {
            assert!(dev.logical_id.starts_with("hid-"));
            assert!(!dev.logical_id.contains("\\\\?\\"));
        }
    }
}
