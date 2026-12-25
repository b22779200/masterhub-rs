//! Synchronous, caller-clocked display dispatch over the normalized HID protocol.
//! Firmware compatibility of this envelope and `ReportChunker` is not yet verified.

use crate::{ModuleError, ReportChunker};
use hub_display::{AnimatedIcon, ByteOrder, ColorFormat, FrameCache, FrameKey, FrameTick};
use hub_hal::{HidCapabilities, HidTransport, ModuleModel};
use std::collections::HashMap;

/// Normalized display report ID; not a verified firmware command.
pub const DISPLAY_REPORT_ID: u8 = 0x20;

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
/// Calls are synchronous: a frame's reports are written in order without interleaving.
#[derive(Debug, Default)]
pub struct DisplaySyncPipeline {
    devices: HashMap<String, DeviceDisplay>,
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

    /// Select a frame, skip confirmed duplicates, or send every chunk before committing.
    /// `output_report_bytes` comes from the current transport's probed capabilities.
    #[allow(clippy::too_many_arguments)] // Keep the public dispatch inputs explicit.
    pub fn sync_frame(
        &mut self,
        transport: &mut dyn HidTransport,
        logical_id: &str,
        model: &ModuleModel,
        slot_index: u8,
        elapsed_ms: u64,
        output_report_bytes: usize,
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
        let key = frame.key();
        if !device.cache.needs_send(slot_index, key) {
            return Ok(DisplaySyncOutcome::SkippedUnchanged);
        }
        let chunker = ReportChunker::new(
            &HidCapabilities {
                output_report_bytes,
                input_report_bytes: 0,
                feature_report_bytes: 0,
                usage_page: 0,
                usage: 0,
            },
            DISPLAY_REPORT_ID,
        )?;
        // Version, slot, dimensions, format, byte order, then device-ready pixels.
        let target = frame.target();
        let mut payload = vec![1, slot_index];
        payload.extend_from_slice(&target.width().to_le_bytes());
        payload.extend_from_slice(&target.height().to_le_bytes());
        payload.push(match target.format() {
            ColorFormat::Rgb565 => 0,
            ColorFormat::Rgba8 => 1,
        });
        payload.push(match target.byte_order() {
            ByteOrder::LittleEndian => 0,
            ByteOrder::BigEndian => 1,
        });
        payload.extend_from_slice(frame.bytes());
        let chunks = chunker.chunk(&payload)?;
        device.cache.invalidate(slot_index);
        for (chunk_index, chunk) in chunks.iter().enumerate() {
            transport
                .write_output(logical_id, chunk)
                .map_err(|source| ModuleError::DisplayWrite {
                    slot_index,
                    chunk_index,
                    total_chunks: chunks.len(),
                    source,
                })?;
        }
        device.cache.mark_sent(slot_index, key);
        Ok(DisplaySyncOutcome::Sent {
            frame_key: key,
            tick,
            reports_written: chunks.len(),
        })
    }

    /// Retain bindings, but forget every confirmed screen on disconnect/reset.
    /// The next sync redraws each bound slot even when its frame key is unchanged.
    pub fn on_device_disconnected(&mut self, logical_id: &str) {
        if let Some(device) = self.devices.get_mut(logical_id) {
            device.cache.clear();
        }
    }
}

fn validate_slot(model: &ModuleModel, slot_index: u8) -> Result<(), ModuleError> {
    let slots = match model {
        ModuleModel::M4315 => 15,
        ModuleModel::M131E => 1,
        _ => return Err(ModuleError::UnsupportedModel(model.as_code().to_owned())),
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
