//! Native Windows user-mode HID discovery with dynamic `HidP_GetCaps`.
//!
//! Design guarantees:
//! - Never requires vendor-defined usage pages (`usagePage` 0x0C works seamlessly).
//! - Never hardcodes input/output/feature report byte lengths.
//! - Never exposes raw USB HID device paths or serial numbers outside this module.
//! - Never opens a device for reading or writing: reports travel through `hub-cmh` only.

#[cfg(windows)]
use crate::privacy::OpaqueIdHasher;
#[cfg(windows)]
use hub_hal::HidCapabilities;
use hub_hal::{DeviceDescriptor, HalError, ModuleModel};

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

    /// The product ID decides where it is known: a display module can report a garbled name for a
    /// while. The name covers revisions with another ID.
    pub fn classify_product_name(product: &str, pid: u16) -> ModuleModel {
        if let Some(model) = Self::model_of_product_id(pid) {
            return model;
        }
        let upper = product.to_ascii_uppercase();
        if upper.contains("M0064") || upper.contains("BASE") {
            ModuleModel::M0064
        } else if ["M4315", "15-KEY", "15KEY", "15XKEY"]
            .iter()
            .any(|name| upper.contains(name))
        {
            ModuleModel::M4315
        } else if ["M003K", "3-KNOB", "3XKNOB", "ENCODER"]
            .iter()
            .any(|name| upper.contains(name))
        {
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
            HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
            HidD_GetProductString, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
        };
        use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };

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
                if ok_attrs && attrs.VendorID == self.vid {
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
                            let model = Win32HidDiscovery::classify_product_name(
                                &product_name,
                                attrs.ProductID,
                            );
                            let logical_id = self.logical_id(&model, &raw_path);
                            // Export only a known model label, never arbitrary firmware strings.
                            let display_name = format!("MasterHUB {}", model.as_code());
                            let capabilities = HidCapabilities {
                                input_report_bytes: usize::from(caps.InputReportByteLength),
                                output_report_bytes: usize::from(caps.OutputReportByteLength),
                                feature_report_bytes: usize::from(caps.FeatureReportByteLength),
                                usage_page: caps.UsagePage,
                                usage: caps.Usage,
                            };
                            descriptors.push(DeviceDescriptor {
                                logical_id,
                                model,
                                display_name,
                                capabilities,
                                simulated: false,
                                placement: None,
                            });
                        }
                    }
                }

                let _ = CloseHandle(handle);
            }

            let _ = SetupDiDestroyDeviceInfoList(dev_info);
        }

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
    fn product_classifier_identifies_all_six_modules_and_unknown() {
        assert_eq!(
            Win32HidDiscovery::classify_product_name("Cooler Master M0064 Base", 0x0001),
            ModuleModel::M0064
        );
        assert_eq!(
            Win32HidDiscovery::classify_product_name("MasterHUB M4315", 0x0002),
            ModuleModel::M4315
        );
        assert_eq!(
            Win32HidDiscovery::classify_product_name("MasterHUB M003K", 0x0003),
            ModuleModel::M003K
        );
        assert_eq!(
            Win32HidDiscovery::classify_product_name("MasterHUB M032LE", 0x0004),
            ModuleModel::M032LE
        );
        assert_eq!(
            Win32HidDiscovery::classify_product_name("MasterHUB M131E", 0x0005),
            ModuleModel::M131E
        );
        assert_eq!(
            Win32HidDiscovery::classify_product_name("MasterHUB M005S", 0x0006),
            ModuleModel::M005S
        );
        assert_eq!(
            Win32HidDiscovery::classify_product_name("Future Module", 0x0ABC),
            ModuleModel::Unknown("PID_0ABC".to_string())
        );
    }

    /// Product names as connected modules reported them. The key panel has an IPS screen too.
    #[test]
    fn product_classifier_knows_the_names_that_real_modules_report() {
        for (product, model) in [
            ("Base, 4x6", ModuleModel::M0064),
            ("15xKey w/ IPS, 4x3", ModuleModel::M4315),
            ("3xKnob, 2x2", ModuleModel::M003K),
            ("2xRoller, 4x1", ModuleModel::M032LE),
            ("5xFader, 4x2", ModuleModel::M005S),
            ("1xDial w/ IPS, 2x2", ModuleModel::M131E),
        ] {
            assert_eq!(
                Win32HidDiscovery::classify_product_name(product, 0),
                model,
                "{product}"
            );
        }
    }

    #[test]
    fn a_garbled_name_does_not_hide_a_known_product() {
        for (pid, model) in [
            (0x01F6, ModuleModel::M0064),
            (0x01FE, ModuleModel::M4315),
            (0x0200, ModuleModel::M005S),
            (0x0202, ModuleModel::M003K),
            (0x0204, ModuleModel::M032LE),
            (0x0206, ModuleModel::M131E),
        ] {
            let garbled = "ial w/ IPS, 2x2 ROLLER";
            assert_eq!(
                Win32HidDiscovery::classify_product_name(garbled, pid),
                model
            );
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
