//! Puts one uploaded picture on a module screen, upright however the module is mounted.
//! See `docs/display-sync.md`.
use crate::preview::{parse_upload, render_upload};
use crate::server::ApiResult;
use hub_display::{AnimatedIcon, LoopMode};
use hub_hal::{display_size, HidTransport, ModuleModel};
use hub_modules::{DisplaySyncOutcome, DisplaySyncPipeline, ModuleError};
use serde_json::json;
use std::sync::{Arc, Mutex};

/// Shared with the HID polling thread, which reports removed devices.
pub(crate) type SharedDisplay = Arc<Mutex<DisplaySyncPipeline>>;

pub(crate) fn apply(
    raw: &[u8],
    display: &SharedDisplay,
    transport: &mut dyn HidTransport,
) -> ApiResult {
    let upload = parse_upload(raw)?;
    let body = &upload.body;
    let id = body["logical_id"].as_str().ok_or((400, "請指定裝置"))?;
    let model = match body["model"].as_str() {
        Some("M4315") => ModuleModel::M4315,
        Some("M131E") => ModuleModel::M131E,
        _ => return Err((400, "只有 M4315 與 M131E 有螢幕")),
    };
    let slot = body["slot_index"]
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .ok_or((400, "這個機型沒有這個螢幕位置"))?;
    // The picture has to fill the screen, whatever size the preview had.
    let side = display_size(&model).map_or(0, |(_, side)| side);
    let icon = render_upload(&upload.file, side, side)?;
    // Nothing plays animations yet, so keep one frame and not up to 120 per key.
    let icon = AnimatedIcon::new(icon.frames()[..1].to_vec(), LoopMode::Forever)
        .map_err(|_| (400, "invalid or unsupported image"))?;
    let key = icon.frames()[0].frame.key();

    let devices = transport
        .discover()
        .map_err(|_| (503, "暫時無法確認已連接的裝置，請稍後再試"))?;
    let mut display = display.lock().unwrap_or_else(|e| e.into_inner());
    let Some(device) = devices.iter().find(|device| device.logical_id == id) else {
        display.on_device_disconnected(id);
        return Err((404, "找不到這個裝置，請確認已接上後再試"));
    };
    if device.model != model {
        return Err((400, "裝置與指定的機型不符"));
    }
    if let Some(placement) = device.placement {
        display.turn_pictures(id, placement.turns_to_upright());
    }
    // Binding forgets what is on the screen, so an unchanged picture has to keep its binding.
    if display.bound_icon(id, slot) != Some(&icon) {
        display
            .bind_icon(id, &model, slot, icon)
            .map_err(|error| describe(&error))?;
    }
    let outcome = display
        .sync_frame(transport, id, &model, slot, 0)
        .map_err(|error| describe(&error))?;
    let (status, frames, chunks) = match outcome {
        DisplaySyncOutcome::Sent {
            reports_written, ..
        } => ("synced", 1, reports_written),
        DisplaySyncOutcome::SkippedUnchanged => ("skipped_unchanged", 0, 0),
    };
    Ok(
        json!({"status":status, "frames":frames, "chunks_sent":chunks,
        "cache_key_hex":format!("{:032x}", key.as_u128())}),
    )
}

/// Fixed texts only: errors of the system can name a device.
fn describe(error: &ModuleError) -> (u16, &'static str) {
    match error {
        ModuleError::InvalidDisplaySlot { .. } => (400, "這個機型沒有這個螢幕位置"),
        ModuleError::DisplayWrite { .. } => (
            503,
            "圖片沒有送完，請確認裝置已接好、原廠軟體已關閉，再試一次",
        ),
        ModuleError::DisplayEncoding(_) => (422, "這張圖片太複雜，無法轉成積木螢幕能用的大小"),
        _ => (500, "無法同步螢幕"),
    }
}
