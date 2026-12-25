//! Synchronous, caller-clocked display dispatch: one JPEG per changed picture.
//! That a module took a picture does not say that it shows it; the modules never answer.

use crate::ModuleError;
use hub_display::{encode_jpeg, AnimatedIcon, FrameCache, FrameKey, FrameTick};
use hub_hal::{
    display_size, DeviceCommand, HidTransport, ModuleModel, IMAGE_BYTES_PER_REPORT, MAX_IMAGE_BYTES,
};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplaySyncOutcome {
    SkippedUnchanged,
    Sent {
        frame_key: FrameKey,
        tick: FrameTick,
        reports_written: usize,
    },
}

#[derive(Debug)]
struct DeviceDisplay {
    model: ModuleModel,
    icons: HashMap<u8, AnimatedIcon>,
    cache: FrameCache,
}

/// Owns bindings and one success-only frame cache per opaque logical device ID.
/// Calls are synchronous: one picture is sent completely before the next.
#[derive(Debug, Default)]
pub struct DisplaySyncPipeline {
    devices: HashMap<String, DeviceDisplay>,
    /// Quarter turns clockwise that make a picture upright, for modules that are not mounted upright.
    turns: HashMap<String, u8>,
    /// How often each device was forgotten, whether or not it has a screen.
    resets: HashMap<String, u64>,
}

impl DisplaySyncPipeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind a prepared static/GIF icon. Rebinding invalidates this slot only.
    /// The caller supplies elapsed time relative to this binding's animation start.
    pub fn bind_icon(
        &mut self,
        logical_id: &str,
        model: &ModuleModel,
        slot_index: u8,
        icon: AnimatedIcon,
    ) -> Result<(), ModuleError> {
        validate_slot(model, slot_index)?;
        let device = self
            .devices
            .entry(logical_id.to_owned())
            .or_insert_with(|| DeviceDisplay {
                model: model.clone(),
                icons: HashMap::new(),
                cache: FrameCache::new(),
            });
        validate_model(&device.model, model)?;
        device.cache.invalidate(slot_index);
        device.icons.insert(slot_index, icon);
        Ok(())
    }

    /// Says how a module is mounted, as the quarter turns clockwise that its pictures need. The
    /// pictures themselves are right as they are on both models.
    pub fn turn_pictures(&mut self, logical_id: &str, quarter_turns: u8) {
        self.turns.insert(logical_id.to_owned(), quarter_turns % 4);
    }

    /// The icon bound to a slot. Compare before rebinding, which always forces a redraw.
    pub fn bound_icon(&self, logical_id: &str, slot_index: u8) -> Option<&AnimatedIcon> {
        self.devices.get(logical_id)?.icons.get(&slot_index)
    }

    /// Remove an icon and its cache entry, without writing a blank frame.
    pub fn unbind_icon(&mut self, logical_id: &str, slot_index: u8) {
        if let Some(device) = self.devices.get_mut(logical_id) {
            device.icons.remove(&slot_index);
            device.cache.invalidate(slot_index);
        }
    }

    /// Select a frame, skip confirmed duplicates, or send all of it before committing.
    /// The frame needs the exact size of the screen, see [`display_size`].
    pub fn sync_frame(
        &mut self,
        transport: &mut dyn HidTransport,
        logical_id: &str,
        model: &ModuleModel,
        slot_index: u8,
        elapsed_ms: u64,
    ) -> Result<DisplaySyncOutcome, ModuleError> {
        validate_slot(model, slot_index)?;
        let device = self
            .devices
            .get_mut(logical_id)
            .ok_or(ModuleError::DisplayIconNotBound { slot_index })?;
        validate_model(&device.model, model)?;
        let icon = device
            .icons
            .get(&slot_index)
            .ok_or(ModuleError::DisplayIconNotBound { slot_index })?;
        let tick = icon.frame_at(elapsed_ms);
        let frame = &icon.frames()[tick.index].frame;
        let side = display_size(model).map_or(0, |(_, side)| side);
        let turns = self.turns.get(logical_id).copied().unwrap_or(0);
        if (frame.target().width(), frame.target().height()) != (side, side) {
            return Err(ModuleError::DisplaySize { side });
        }
        // After fitting and before the comparison and the JPEG, so that "unchanged" means what the
        // screen really got.
        let frame = &*frame.turned(turns);
        let key = frame.key();
        if !device.cache.needs_send(slot_index, key) {
            return Ok(DisplaySyncOutcome::SkippedUnchanged);
        }
        let jpeg = encode_jpeg(frame, MAX_IMAGE_BYTES)?;
        let reports_written = jpeg.len().div_ceil(IMAGE_BYTES_PER_REPORT);
        device.cache.invalidate(slot_index);
        let command = DeviceCommand::ShowImage {
            slot: slot_index,
            jpeg,
        };
        transport
            .send_command(logical_id, &command)
            .map_err(|source| ModuleError::DisplayWrite { slot_index, source })?;
        device.cache.mark_sent(slot_index, key);
        Ok(DisplaySyncOutcome::Sent {
            frame_key: key,
            tick,
            reports_written,
        })
    }

    /// Retain bindings, but forget every confirmed screen on disconnect/reset.
    /// The next sync redraws each bound slot even when its frame key is unchanged.
    pub fn on_device_disconnected(&mut self, logical_id: &str) {
        if let Some(device) = self.devices.get_mut(logical_id) {
            device.cache.clear();
        }
        *self.resets.entry(logical_id.to_owned()).or_default() += 1;
    }

    /// Changes whenever everything on the device has to be drawn again.
    pub fn resets(&self, logical_id: &str) -> u64 {
        self.resets.get(logical_id).copied().unwrap_or(0)
    }
}

fn validate_slot(model: &ModuleModel, slot_index: u8) -> Result<(), ModuleError> {
    let Some((slots, _)) = display_size(model) else {
        return Err(ModuleError::UnsupportedModel(model.as_code().to_owned()));
    };
    if slot_index >= slots {
        return Err(ModuleError::InvalidDisplaySlot {
            model: model.clone(),
            slot_index,
        });
    }
    Ok(())
}

fn validate_model(bound: &ModuleModel, requested: &ModuleModel) -> Result<(), ModuleError> {
    if bound != requested {
        return Err(ModuleError::DisplayModelMismatch {
            bound: bound.clone(),
            requested: requested.clone(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_all_display_slot_boundaries() {
        for slot in 0..15 {
            assert!(validate_slot(&ModuleModel::M4315, slot).is_ok());
        }
        assert!(validate_slot(&ModuleModel::M131E, 0).is_ok());
        for (model, slot) in [(ModuleModel::M4315, 15), (ModuleModel::M131E, 1)] {
            assert!(matches!(
                validate_slot(&model, slot),
                Err(ModuleError::InvalidDisplaySlot { .. })
            ));
        }
        assert!(matches!(
            validate_slot(&ModuleModel::M003K, 0),
            Err(ModuleError::UnsupportedModel(_))
        ));
    }
}
