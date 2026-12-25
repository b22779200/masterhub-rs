//! Hardware Abstraction Layer (HAL) for MasterHUB modular devices.
//!
//! Design rules:
//! - Never hardcode HID report lengths or require a vendor-defined usage page;
//!   always probe dynamic capabilities at runtime and layer `quirks.toml` defaults.
//! - Never expose raw USB device instance paths or raw hardware serial numbers;
//!   identify devices using opaque, non-identifying logical IDs.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use thiserror::Error;

mod command;
pub use command::{
    display_size, light_zones, DeviceCommand, LightEffect, IMAGE_BYTES_PER_REPORT, MAX_IMAGE_BYTES,
};

#[derive(Debug, Error)]
pub enum HalError {
    #[error("device not found: {0}")]
    DeviceNotFound(String),
    #[error("quirks configuration error: {0}")]
    QuirksError(String),
    #[error("report length {actual} exceeds device capability {max}")]
    ReportTooLarge { actual: usize, max: usize },
    /// The command is not on the list of what a module may be told, or not for this module.
    #[error("command refused: {0}")]
    CommandRefused(&'static str),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModuleModel {
    M0064,
    M4315,
    M003K,
    M032LE,
    M131E,
    M005S,
    Unknown(String),
}

impl ModuleModel {
    pub fn as_code(&self) -> &str {
        match self {
            Self::M0064 => "M0064",
            Self::M4315 => "M4315",
            Self::M003K => "M003K",
            Self::M032LE => "M032LE",
            Self::M131E => "M131E",
            Self::M005S => "M005S",
            Self::Unknown(code) => code.as_str(),
        }
    }
}

/// Dynamically probed HID report capabilities (never assumed constant across firmware).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HidCapabilities {
    pub input_report_bytes: usize,
    pub output_report_bytes: usize,
    pub feature_report_bytes: usize,
    pub usage_page: u16,
    pub usage: u16,
}

/// Sanitized logical device descriptor safe to display in UI and diagnostic exports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceDescriptor {
    /// Non-identifying logical ID (e.g. `sim-m4315-0` or salted hash in native HAL).
    pub logical_id: String,
    pub model: ModuleModel,
    pub display_name: String,
    pub capabilities: HidCapabilities,
    pub simulated: bool,
    /// Where it sits on the base, if that is known.
    #[serde(default)]
    pub placement: Option<ModulePlacement>,
}

/// The cells a module covers on the 6 x 4 grid of the base, counted from 1 at the top left, seen
/// with the USB cable at the top left. A module can hang over the edge, so a cell can be 0 or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModulePlacement {
    pub column: i8,
    pub row: i8,
    pub columns: u8,
    pub rows: u8,
    /// Clockwise.
    pub rotation_degrees: u16,
    /// Whether the base stands on its short side, once the base has said so.
    #[serde(default)]
    pub standing: Option<bool>,
}
impl ModulePlacement {
    /// Quarter turns clockwise that make a picture on this module upright for the user. A base that
    /// stands is taken to be turned a quarter counterclockwise, like in the console.
    pub fn turns_to_upright(&self) -> u8 {
        let base = if self.standing == Some(true) { 3 } else { 0 };
        let turned = (self.rotation_degrees / 90) % 4 + base;
        ((8 - turned) % 4) as u8
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QuirksConfig {
    pub schema_version: u32,
    pub vendor: VendorQuirks,
    pub modules: Vec<ModuleQuirk>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VendorQuirks {
    pub cooler_master_vid: u16,
    pub require_vendor_usage_page: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ModuleQuirk {
    pub model: String,
    pub display_name: String,
    pub kind: String,
    pub default_input_report_bytes: usize,
    pub default_output_report_bytes: usize,
    pub default_feature_report_bytes: usize,
    pub controls: usize,
    pub has_display: bool,
    pub has_rgb: bool,
}

impl QuirksConfig {
    pub fn from_toml_str(input: &str) -> Result<Self, HalError> {
        toml::from_str(input).map_err(|e| HalError::QuirksError(e.to_string()))
    }

    pub fn from_file(path: &Path) -> Result<Self, HalError> {
        let content = std::fs::read_to_string(path)?;
        Self::from_toml_str(&content)
    }

    pub fn find_module(&self, model: &ModuleModel) -> Option<&ModuleQuirk> {
        self.modules.iter().find(|m| m.model == model.as_code())
    }
}

/// Access to the modules, implemented for real hardware and by `VirtualHubTransport`.
///
/// `poll_input` returns normalized frames `[event, control, value]`, whatever the wire format of
/// the module is. There is no way to send an arbitrary report: [`DeviceCommand`] is all there is.
pub trait HidTransport: Send {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError>;
    fn poll_input(&mut self, logical_id: &str) -> Result<Option<Vec<u8>>, HalError>;
    fn send_command(&mut self, logical_id: &str, command: &DeviceCommand) -> Result<(), HalError>;
    /// How bright the screen of a module is now, in percent, if it can tell.
    fn backlight(&mut self, _logical_id: &str) -> Option<u8> {
        None
    }
    /// Gives every module back and waits until that is done. Nothing can be opened afterwards.
    fn release(&mut self) {}
}

impl<T: HidTransport + ?Sized> HidTransport for Box<T> {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        (**self).discover()
    }
    fn poll_input(&mut self, logical_id: &str) -> Result<Option<Vec<u8>>, HalError> {
        (**self).poll_input(logical_id)
    }
    fn send_command(&mut self, logical_id: &str, command: &DeviceCommand) -> Result<(), HalError> {
        (**self).send_command(logical_id, command)
    }
    fn backlight(&mut self, logical_id: &str) -> Option<u8> {
        (**self).backlight(logical_id)
    }
    fn release(&mut self) {
        (**self).release();
    }
}

/// A computer without modules. Stands in where real devices must not be touched.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHardware;

impl HidTransport for NoHardware {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        Ok(Vec::new())
    }
    fn poll_input(&mut self, _: &str) -> Result<Option<Vec<u8>>, HalError> {
        Err(HalError::DeviceNotFound("unknown logical device".into()))
    }
    fn send_command(&mut self, _: &str, _: &DeviceCommand) -> Result<(), HalError> {
        Err(HalError::DeviceNotFound("unknown logical device".into()))
    }
}

/// Built-in Virtual MasterHUB simulator allowing full UI, module, and flow testing
/// without physical hardware connected (including all 6 official modules).
#[derive(Debug, Default)]
pub struct VirtualHubTransport {
    devices: Vec<DeviceDescriptor>,
    inbox: HashMap<String, VecDeque<Vec<u8>>>,
    sent: HashMap<String, Vec<DeviceCommand>>,
}

impl VirtualHubTransport {
    /// Creates a virtual MasterHUB populated with all 6 official modules.
    pub fn full_six_module_kit() -> Self {
        let specs = [
            (
                "sim-m0064-0",
                ModuleModel::M0064,
                "MasterHUB Base",
                64,
                64,
                32,
            ),
            (
                "sim-m4315-0",
                ModuleModel::M4315,
                "15-Key LCD Module",
                64,
                320,
                32,
            ),
            (
                "sim-m003k-0",
                ModuleModel::M003K,
                "3-Knob Encoder Module",
                64,
                64,
                32,
            ),
            (
                "sim-m032le-0",
                ModuleModel::M032LE,
                "Dual Roller Module",
                64,
                64,
                32,
            ),
            (
                "sim-m131e-0",
                ModuleModel::M131E,
                "IPS Display Dial Module",
                64,
                320,
                32,
            ),
            (
                "sim-m005s-0",
                ModuleModel::M005S,
                "5-Fader Slider Module",
                64,
                64,
                32,
            ),
        ];

        let devices = specs
            .into_iter()
            .map(|(id, model, name, inp, out, feat)| DeviceDescriptor {
                logical_id: id.to_string(),
                model,
                display_name: name.to_string(),
                capabilities: HidCapabilities {
                    input_report_bytes: inp,
                    output_report_bytes: out,
                    feature_report_bytes: feat,
                    usage_page: 0x0C,
                    usage: 0x01,
                },
                simulated: true,
                placement: None,
            })
            .collect();

        Self {
            devices,
            inbox: HashMap::new(),
            sent: HashMap::new(),
        }
    }

    pub fn inject_input(&mut self, logical_id: &str, report: Vec<u8>) -> Result<(), HalError> {
        let dev = self.find_device(logical_id)?;
        if report.len() > dev.capabilities.input_report_bytes {
            return Err(HalError::ReportTooLarge {
                actual: report.len(),
                max: dev.capabilities.input_report_bytes,
            });
        }
        self.inbox
            .entry(logical_id.to_string())
            .or_default()
            .push_back(report);
        Ok(())
    }

    /// Every command the module accepted, oldest first.
    pub fn sent_commands(&self, logical_id: &str) -> &[DeviceCommand] {
        self.sent.get(logical_id).map(Vec::as_slice).unwrap_or(&[])
    }

    fn find_device(&self, logical_id: &str) -> Result<&DeviceDescriptor, HalError> {
        self.devices
            .iter()
            .find(|d| d.logical_id == logical_id)
            .ok_or_else(|| HalError::DeviceNotFound(logical_id.to_string()))
    }
}

impl HidTransport for VirtualHubTransport {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        Ok(self.devices.clone())
    }

    fn poll_input(&mut self, logical_id: &str) -> Result<Option<Vec<u8>>, HalError> {
        let _ = self.find_device(logical_id)?;
        Ok(self.inbox.get_mut(logical_id).and_then(VecDeque::pop_front))
    }

    fn send_command(&mut self, logical_id: &str, command: &DeviceCommand) -> Result<(), HalError> {
        command.check(&self.find_device(logical_id)?.model)?;
        self.sent
            .entry(logical_id.to_string())
            .or_default()
            .push(command.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_turned_against_the_way_its_module_is_mounted() {
        let turns = |rotation_degrees, standing| {
            let place = ModulePlacement {
                column: 1,
                row: 1,
                columns: 2,
                rows: 2,
                rotation_degrees,
                standing,
            };
            place.turns_to_upright()
        };
        assert_eq!([0, 90, 180, 270].map(|d| turns(d, None)), [0, 3, 2, 1]);
        assert_eq!(
            [0, 90, 180, 270].map(|d| turns(d, Some(false))),
            [0, 3, 2, 1]
        );
        assert_eq!(
            [0, 90, 180, 270].map(|d| turns(d, Some(true))),
            [1, 0, 3, 2]
        );
    }

    #[test]
    fn virtual_hub_exposes_all_six_modules_and_enforces_dynamic_caps() {
        let mut hub = VirtualHubTransport::full_six_module_kit();
        let found = hub.discover().unwrap();
        assert_eq!(found.len(), 6);

        hub.inject_input("sim-m4315-0", vec![0x01, 0x02, 0x01])
            .unwrap();
        assert_eq!(
            hub.poll_input("sim-m4315-0").unwrap(),
            Some(vec![0x01, 0x02, 0x01])
        );

        let too_big = vec![0u8; 65];
        assert!(matches!(
            hub.inject_input("sim-m003k-0", too_big),
            Err(HalError::ReportTooLarge {
                actual: 65,
                max: 64
            })
        ));
    }

    #[test]
    fn quirks_toml_parses_cleanly() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("config")
            .join("quirks.toml");
        let cfg = QuirksConfig::from_file(&path).unwrap();
        assert_eq!(cfg.schema_version, 1);
        assert!(!cfg.vendor.require_vendor_usage_page);
        assert_eq!(cfg.modules.len(), 6);
        assert!(cfg.find_module(&ModuleModel::M005S).is_some());
    }
}
