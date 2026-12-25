//! Independent hardware module codecs (M0064, M4315, M003K, M032LE, M131E, M005S).
//!
//! Each physical module translates raw HID bytes into semantic `ControlEvent`s and
//! draws through the closed list of `hub_hal::DeviceCommand` — completely decoupled from flow
//! routing and UI.

use hub_hal::ModuleModel;
use serde::{Deserialize, Serialize};
use thiserror::Error;

mod wire;
pub use wire::*;
pub mod display_sync;
pub use display_sync::{DisplaySyncOutcome, DisplaySyncPipeline};

#[derive(Debug, Error)]
pub enum ModuleError {
    #[error("display slot {slot_index} is invalid for {model:?}")]
    InvalidDisplaySlot { model: ModuleModel, slot_index: u8 },
    #[error("no icon bound to display slot {slot_index}")]
    DisplayIconNotBound { slot_index: u8 },
    #[error("display binding model {bound:?} differs from requested model {requested:?}")]
    DisplayModelMismatch {
        bound: ModuleModel,
        requested: ModuleModel,
    },
    #[error("this screen needs a picture of {side} by {side} pixels")]
    DisplaySize { side: u32 },
    #[error("display frame cannot be encoded")]
    DisplayEncoding(#[from] hub_display::DisplayError),
    #[error("display write failed for slot {slot_index}")]
    DisplayWrite {
        slot_index: u8,
        #[source]
        source: hub_hal::HalError,
    },
    #[error("unsupported module model: {0}")]
    UnsupportedModel(String),
    #[error("malformed report: {0}")]
    MalformedReport(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ControlId {
    pub device_id: String,
    pub model: ModuleModel,
    pub index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlEvent {
    KeyPress(ControlId),
    KeyRelease(ControlId),
    EncoderRotate { control: ControlId, delta: i8 },
    EncoderPress(ControlId),
    EncoderRelease(ControlId),
    RollerMove { control: ControlId, delta: i8 },
    FaderMove { control: ControlId, percent: u8 },
    DeviceDisconnected { device_id: String },
}

/// Smooth soft-takeover filter for physical faders (`M005S`).
/// Prevents sudden audio jumps when switching targets; zero user configuration required.
#[derive(Debug, Clone)]
pub struct FaderPickupFilter {
    engaged: bool,
    target_percent: u8,
    last_emitted: Option<u8>,
    pickup_band: u8,
    step_hysteresis: u8,
}

impl FaderPickupFilter {
    pub fn new(initial_target_percent: u8) -> Self {
        Self {
            engaged: false,
            target_percent: initial_target_percent.min(100),
            last_emitted: None,
            pickup_band: 2,
            step_hysteresis: 1,
        }
    }

    pub fn reset_target(&mut self, new_target_percent: u8) {
        self.engaged = false;
        self.target_percent = new_target_percent.min(100);
        self.last_emitted = None;
    }

    /// Feeds a physical fader position (0..=100). Returns `Some(percent)` only once
    /// picked up smoothly and moved past hysteresis.
    pub fn update(&mut self, physical_percent: u8) -> Option<u8> {
        let pos = physical_percent.min(100);
        if !self.engaged {
            if pos.abs_diff(self.target_percent) <= self.pickup_band {
                self.engaged = true;
                self.last_emitted = Some(pos);
                return Some(pos);
            }
            return None;
        }
        match self.last_emitted {
            Some(prev) if pos.abs_diff(prev) >= self.step_hysteresis => {
                self.last_emitted = Some(pos);
                Some(pos)
            }
            None => {
                self.last_emitted = Some(pos);
                Some(pos)
            }
            _ => None,
        }
    }

    pub fn is_engaged(&self) -> bool {
        self.engaged
    }
}

/// Decodes the normalized frames of [`HidTransport`](hub_hal::HidTransport). The transport of the
/// real hardware translates the wire format into them.
pub trait ModuleCodec: Send + Sync {
    fn model(&self) -> ModuleModel;
    fn decode_input(
        &self,
        device_id: &str,
        report: &[u8],
    ) -> Result<Vec<ControlEvent>, ModuleError>;
}

/// Standard codec of the normalized frames.
pub struct StandardModuleCodec {
    model: ModuleModel,
    max_controls: u8,
}

impl StandardModuleCodec {
    pub fn for_model(model: ModuleModel) -> Result<Self, ModuleError> {
        let max_controls = match &model {
            ModuleModel::M0064 => 0,
            ModuleModel::M4315 => 15,
            ModuleModel::M003K => 3,
            ModuleModel::M032LE => 2,
            ModuleModel::M131E => 1,
            ModuleModel::M005S => 5,
            ModuleModel::Unknown(code) => return Err(ModuleError::UnsupportedModel(code.clone())),
        };
        Ok(Self {
            model,
            max_controls,
        })
    }
}

impl ModuleCodec for StandardModuleCodec {
    fn model(&self) -> ModuleModel {
        self.model.clone()
    }

    fn decode_input(
        &self,
        device_id: &str,
        report: &[u8],
    ) -> Result<Vec<ControlEvent>, ModuleError> {
        if report.len() < 3 {
            return Err(ModuleError::MalformedReport(
                "expected at least 3 bytes [opcode, index, value]".to_string(),
            ));
        }
        let (opcode, index, value) = (report[0], report[1], report[2]);
        if self.max_controls > 0 && index >= self.max_controls {
            return Err(ModuleError::MalformedReport(format!(
                "control index {index} out of range for {}",
                self.model.as_code()
            )));
        }
        let cid = ControlId {
            device_id: device_id.to_string(),
            model: self.model.clone(),
            index,
        };
        let evt = match opcode {
            0x01 => {
                if value > 0 {
                    ControlEvent::KeyPress(cid)
                } else {
                    ControlEvent::KeyRelease(cid)
                }
            }
            0x02 => ControlEvent::EncoderRotate {
                control: cid,
                delta: value as i8,
            },
            0x03 => {
                if value > 0 {
                    ControlEvent::EncoderPress(cid)
                } else {
                    ControlEvent::EncoderRelease(cid)
                }
            }
            0x04 => ControlEvent::RollerMove {
                control: cid,
                delta: value as i8,
            },
            0x05 => ControlEvent::FaderMove {
                control: cid,
                percent: value.min(100),
            },
            other => {
                return Err(ModuleError::MalformedReport(format!(
                    "unknown opcode 0x{other:02X}"
                )));
            }
        };
        Ok(vec![evt])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fader_pickup_prevents_sudden_jump() {
        let mut filter = FaderPickupFilter::new(50);
        assert_eq!(filter.update(10), None);
        assert_eq!(filter.update(47), None);
        assert!(!filter.is_engaged());

        assert_eq!(filter.update(49), Some(49));
        assert!(filter.is_engaged());
        assert_eq!(filter.update(49), None);
        assert_eq!(filter.update(55), Some(55));
    }

    #[test]
    fn key_and_encoder_codecs_decode_cleanly() {
        let keys = StandardModuleCodec::for_model(ModuleModel::M4315).unwrap();
        let evts = keys.decode_input("sim-m4315-0", &[0x01, 4, 1]).unwrap();
        assert_eq!(
            evts,
            vec![ControlEvent::KeyPress(ControlId {
                device_id: "sim-m4315-0".to_string(),
                model: ModuleModel::M4315,
                index: 4,
            })]
        );

        let knobs = StandardModuleCodec::for_model(ModuleModel::M003K).unwrap();
        let rot = knobs
            .decode_input("sim-m003k-0", &[0x02, 1, (-1i8) as u8])
            .unwrap();
        assert_eq!(
            rot,
            vec![ControlEvent::EncoderRotate {
                control: ControlId {
                    device_id: "sim-m003k-0".to_string(),
                    model: ModuleModel::M003K,
                    index: 1,
                },
                delta: -1,
            }]
        );
    }
}
