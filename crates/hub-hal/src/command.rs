//! Everything this project may tell a module, and nothing else.
//!
//! The list is closed on purpose. Commands that write permanent memory, update the firmware or
//! change factory data exist on the wire, but have no name here, so no caller can ask for them.

use crate::{HalError, ModuleModel};

/// Largest picture the display modules are known to take (source: `cmh-sdk`).
pub const MAX_IMAGE_BYTES: usize = 18 * 1024;
/// Picture bytes in one report to a display module (source: `cmh-sdk`).
pub const IMAGE_BYTES_PER_REPORT: usize = 312;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightEffect {
    Off,
    Static,
    Breathing,
    Strobe,
    Cycling,
    Random,
    Wave,
    Water,
    Rainbow,
}

/// One instruction for one module. Nothing of it survives a power cycle.
///
/// Entering and leaving software control and reading the firmware version and the backlight are
/// not here: the hardware transport does that by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceCommand {
    /// A baseline JPEG in the exact size of [`display_size`].
    ShowImage {
        slot: u8,
        jpeg: Vec<u8>,
    },
    /// 1 to 100. Zero would look like a broken screen, so it is refused.
    SetBacklight {
        percent: u8,
    },
    SetLightEffect {
        zone: u8,
        effect: LightEffect,
    },
    /// For the effects that take a colour. Never stored in the module.
    SetLightColor {
        zone: u8,
        r: u8,
        g: u8,
        b: u8,
    },
    SetLightBrightness {
        zone: u8,
        percent: u8,
    },
}

/// Pictures of a module and the side of one in pixels; `None` without a screen.
pub fn display_size(model: &ModuleModel) -> Option<(u8, u32)> {
    match model {
        ModuleModel::M4315 => Some((15, 72)),
        ModuleModel::M131E => Some((1, 240)),
        _ => None,
    }
}

/// Lights that can be set one by one. The key panel, the dial and the rollers have none.
pub fn light_zones(model: &ModuleModel) -> u8 {
    match model {
        ModuleModel::M0064 => 1,
        ModuleModel::M003K => 3,
        ModuleModel::M005S => 5,
        _ => 0,
    }
}

impl DeviceCommand {
    /// Refuses what `model` does not have and every value out of range.
    pub fn check(&self, model: &ModuleModel) -> Result<(), HalError> {
        let refuse = |why| Err(HalError::CommandRefused(why));
        let zone = |zone: u8| match light_zones(model) {
            0 => refuse("this module has no lights"),
            zones if zone >= zones => refuse("this module has no such light"),
            _ => Ok(()),
        };
        match self {
            Self::ShowImage { slot, jpeg } => match display_size(model) {
                None => refuse("this module has no screen"),
                Some((slots, _)) if *slot >= slots => refuse("this module has no such screen"),
                _ if jpeg.len() > MAX_IMAGE_BYTES => refuse("picture too large"),
                _ if !jpeg.starts_with(&[0xff, 0xd8]) || !jpeg.ends_with(&[0xff, 0xd9]) => {
                    refuse("picture is not a complete JPEG")
                }
                _ => Ok(()),
            },
            Self::SetBacklight { .. } if display_size(model).is_none() => {
                refuse("this module has no screen")
            }
            Self::SetBacklight { percent } if !(1..=100).contains(percent) => {
                refuse("backlight must be 1 to 100")
            }
            Self::SetBacklight { .. } => Ok(()),
            Self::SetLightEffect { zone: z, .. } | Self::SetLightColor { zone: z, .. } => zone(*z),
            Self::SetLightBrightness { percent, .. } if *percent > 100 => {
                refuse("light brightness must be 0 to 100")
            }
            Self::SetLightBrightness { zone: z, .. } => zone(*z),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JPEG: [u8; 4] = [0xff, 0xd8, 0xff, 0xd9];

    #[test]
    fn each_module_takes_only_what_it_has_and_only_in_range() {
        use ModuleModel::*;
        for (model, screens, lights) in [
            (M0064, 0, 1),
            (M4315, 15, 0),
            (M003K, 0, 3),
            (M032LE, 0, 0),
            (M131E, 1, 0),
            (M005S, 0, 5),
            (Unknown("PID_0ABC".into()), 0, 0),
        ] {
            for n in 0..=u8::MAX {
                let ok = |command: DeviceCommand| command.check(&model).is_ok();
                let jpeg = JPEG.to_vec();
                assert_eq!(ok(DeviceCommand::ShowImage { slot: n, jpeg }), n < screens);
                assert_eq!(
                    ok(DeviceCommand::SetBacklight { percent: n }),
                    screens > 0 && (1..=100).contains(&n)
                );
                let effect = LightEffect::Static;
                assert_eq!(
                    ok(DeviceCommand::SetLightEffect { zone: n, effect }),
                    n < lights
                );
                let (r, g, b) = (1, 2, 3);
                assert_eq!(
                    ok(DeviceCommand::SetLightColor { zone: n, r, g, b }),
                    n < lights
                );
                assert_eq!(
                    ok(DeviceCommand::SetLightBrightness {
                        zone: 0,
                        percent: n
                    }),
                    lights > 0 && n <= 100
                );
            }
        }
        for jpeg in [vec![], b"\x89PNG".to_vec(), JPEG[..3].to_vec(), {
            let mut large = vec![0xff, 0xd8];
            large.resize(MAX_IMAGE_BYTES, 0);
            large.extend([0xff, 0xd9]);
            large
        }] {
            assert!(DeviceCommand::ShowImage { slot: 0, jpeg }
                .check(&M4315)
                .is_err());
        }
    }
}
