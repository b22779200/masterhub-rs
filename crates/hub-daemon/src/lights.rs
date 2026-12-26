//! Keeps the lights of the base, knobs and faders in the colours that the active page asks for.
//!
//! Supports static, breathing, cycling, rainbow, temperature-reactive, volume-reactive, and
//! timer-alert flashing modes. Uses ONLY closed `DeviceCommand` light instructions — never writes
//! permanent memory.
use crate::display::SharedDisplay;
use crate::pictures::{lock, WAITS};
use hub_flow::{Glow, Light};
use hub_hal::{
    light_zones, DeviceCommand, DeviceDescriptor, HidTransport, LightEffect, ModuleModel,
};
use std::collections::HashMap;
use std::time::Instant;

type Color = ([u8; 3], Glow);

/// Live desktop telemetry used by reactive lighting modes (`ByTemperature`, `ByVolume`) and
/// timer completion alerts.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct LightContext {
    pub temperature_c: Option<u8>,
    pub volume_percent: Option<u8>,
    pub muted: bool,
    pub alert_flash: Option<[u8; 3]>,
    /// What the base has to tell.
    pub notice: Option<Color>,
    /// All of them are off.
    pub dark: bool,
}

struct Lamp {
    model: ModuleModel,
    /// What was sent to each light, `None` while it does what the module does by itself.
    shown: Vec<Option<Color>>,
    failures: usize,
    next: Instant,
    resets: u64,
}

#[derive(Default)]
pub(crate) struct Lamps(HashMap<String, Lamp>);

impl Lamps {
    pub fn look(&mut self, devices: &[DeviceDescriptor], display: &SharedDisplay, now: Instant) {
        // One that comes back does what modules do after power-up.
        self.0
            .retain(|id, _| devices.iter().any(|d| d.logical_id == *id));
        for device in devices.iter().filter(|d| light_zones(&d.model) > 0) {
            self.0
                .entry(device.logical_id.clone())
                .or_insert_with(|| Lamp {
                    model: device.model.clone(),
                    shown: vec![None; usize::from(light_zones(&device.model))],
                    failures: 0,
                    next: now,
                    resets: lock(display).resets(&device.logical_id),
                });
        }
    }

    /// For when nobody knows what the lights do.
    pub fn forget(&mut self, now: Instant) {
        for lamp in self.0.values_mut() {
            lamp.shown.fill(None);
            (lamp.failures, lamp.next) = (0, now);
        }
    }

    pub fn round(
        &mut self,
        transport: &mut dyn HidTransport,
        display: &SharedDisplay,
        wanted: &[Light],
        context: LightContext,
        now: Instant,
    ) {
        for (id, lamp) in &mut self.0 {
            let resets = lock(display).resets(id);
            if resets != lamp.resets {
                lamp.resets = resets;
                lamp.shown.fill(None);
                (lamp.failures, lamp.next) = (0, now);
            }
            if now < lamp.next {
                continue;
            }
            for (zone, shown) in lamp.shown.iter_mut().enumerate() {
                let zone = zone as u8;
                let color = color_of(&lamp.model, zone, wanted, context);
                if color == *shown {
                    continue;
                }
                let sent = commands(zone, color)
                    .iter()
                    .try_for_each(|command| transport.send_command(id, command));
                if sent.is_err() {
                    // Waits longer each time, and goes on trying: the official software can have it.
                    let wait = WAITS[lamp.failures.min(WAITS.len() - 1)];
                    lamp.next = now + wait;
                    lamp.failures += 1;
                    break;
                }
                *shown = color;
                lamp.failures = 0;
            }
        }
    }
}

/// `None` leaves the light to the module.
fn color_of(
    model: &ModuleModel,
    zone: u8,
    wanted: &[Light],
    context: LightContext,
) -> Option<Color> {
    if context.dark {
        return Some(([0; 3], Glow::Steady));
    }
    if let Some(flash) = context.alert_flash {
        return Some((flash, Glow::Steady));
    }
    let own = wanted.iter().find(|l| l.model == *model && l.zone == zone);
    let own = own.map(|light| resolve_light(light, context));
    // Who has switched it off wants it to stay dark.
    let off = matches!(own, Some(([0, 0, 0], Glow::Steady | Glow::Breathing)));
    match context.notice {
        Some(notice) if *model == ModuleModel::M0064 && !off => Some(notice),
        _ => own,
    }
}

fn resolve_light(light: &Light, ctx: LightContext) -> Color {
    match light.effect {
        Glow::ByTemperature => (color_for_temperature(ctx.temperature_c), Glow::Steady),
        Glow::ByVolume => (
            color_for_volume(ctx.volume_percent, ctx.muted),
            Glow::Steady,
        ),
        other => (light.color, other),
    }
}

/// Smoothly maps CPU/GPU temperature (°C) to an intuitive colour:
/// cool blue (<50) -> green (50-65) -> amber (65-80) -> alert red (>=80).
pub(crate) fn color_for_temperature(temp_c: Option<u8>) -> [u8; 3] {
    let Some(t) = temp_c else {
        return [60, 120, 220];
    };
    if t < 50 {
        [32, 160, 255]
    } else if t < 65 {
        [48, 220, 110]
    } else if t < 80 {
        [255, 165, 24]
    } else {
        [255, 42, 32]
    }
}

/// Maps system volume (0..=100) and mute state to an intuitive colour:
/// muted -> bright red; low -> cool cyan; medium -> green; high -> warm orange-red.
pub(crate) fn color_for_volume(percent: Option<u8>, muted: bool) -> [u8; 3] {
    if muted {
        return [255, 36, 36];
    }
    let level = percent.unwrap_or(50).min(100);
    if level <= 25 {
        [32, 190, 240]
    } else if level <= 65 {
        [52, 224, 128]
    } else if level <= 85 {
        [255, 175, 28]
    } else {
        [255, 68, 36]
    }
}

/// A colour shows only with an effect that takes one. Without a colour the light goes back to what
/// it does after power-up.
fn commands(zone: u8, color: Option<Color>) -> Vec<DeviceCommand> {
    let effect = |effect| DeviceCommand::SetLightEffect { zone, effect };
    match color {
        None => vec![effect(LightEffect::Rainbow)],
        Some((_, Glow::Rainbow)) => vec![effect(LightEffect::Rainbow)],
        Some((_, Glow::Cycling)) => vec![effect(LightEffect::Cycling)],
        Some(([0, 0, 0], _)) => vec![effect(LightEffect::Off)],
        Some(([r, g, b], how)) => vec![
            DeviceCommand::SetLightColor { zone, r, g, b },
            effect(if how == Glow::Breathing {
                LightEffect::Breathing
            } else {
                LightEffect::Static
            }),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactive_temperature_and_volume_colors_follow_thresholds() {
        assert_eq!(color_for_temperature(Some(42)), [32, 160, 255]);
        assert_eq!(color_for_temperature(Some(58)), [48, 220, 110]);
        assert_eq!(color_for_temperature(Some(74)), [255, 165, 24]);
        assert_eq!(color_for_temperature(Some(88)), [255, 42, 32]);

        assert_eq!(color_for_volume(Some(50), true), [255, 36, 36]);
        assert_eq!(color_for_volume(Some(15), false), [32, 190, 240]);
        assert_eq!(color_for_volume(Some(50), false), [52, 224, 128]);
        assert_eq!(color_for_volume(Some(95), false), [255, 68, 36]);
    }

    #[test]
    fn only_the_base_tells_and_time_that_is_up_comes_first() {
        let notice = ([120, 80, 255], Glow::Breathing);
        let own = [Light {
            model: ModuleModel::M0064,
            zone: 0,
            color: [1, 2, 3],
            effect: Glow::Steady,
        }];
        let mut context = LightContext::default();
        let base = |context| color_of(&ModuleModel::M0064, 0, &own, context);
        assert_eq!(base(context), Some(([1, 2, 3], Glow::Steady)));
        context.notice = Some(notice);
        assert_eq!(base(context), Some(notice));
        assert_eq!(color_of(&ModuleModel::M003K, 0, &own, context), None);
        let off = [Light {
            color: [0; 3],
            ..own[0].clone()
        }];
        let dark = Some(([0; 3], Glow::Steady));
        assert_eq!(color_of(&ModuleModel::M0064, 0, &off, context), dark);
        context.alert_flash = Some([255, 0, 0]);
        assert_eq!(base(context), Some(([255, 0, 0], Glow::Steady)));
        context.dark = true;
        assert_eq!(base(context), Some(([0; 3], Glow::Steady)), "off is off");
    }
}
