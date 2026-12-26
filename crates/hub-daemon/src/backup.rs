//! Complete backup & restore of profiles, key pictures, animated icons, and puzzle walls.
//!
//! Self-contained JSON bundle with SHA-256 integrity check and strict path-traversal guards.
//! Uses zero extra crates beyond the already-audited `sha2` and `serde_json`.

use crate::preview::{decode_base64, encode_base64};
use crate::server::ApiResult;
use hub_flow::{AppConfig, AtomicProfileStore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const BACKUP_SCHEMA_VERSION: u32 = 1;
const MAX_PICTURE_FILES: usize = 512;
const MAX_WALL_FILES: usize = 16;
const MAX_SINGLE_ASSET_BYTES: usize = 16 * 1024 * 1024;
const MAX_TOTAL_RESTORE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFileEntry {
    pub name: String,
    pub base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPayload {
    pub config: AppConfig,
    #[serde(default)]
    pub pictures: Vec<BackupFileEntry>,
    #[serde(default)]
    pub walls: Vec<BackupFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub schema_version: u32,
    pub sha256: String,
    pub payload: BackupPayload,
}

fn is_safe_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn collect_dir(dir: &Path, max_files: usize) -> Vec<BackupFileEntry> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        if out.len() >= max_files {
            break;
        }
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_safe_asset_name(name) {
            continue;
        }
        if let Ok(bytes) = fs::read(&path) {
            if bytes.len() <= MAX_SINGLE_ASSET_BYTES {
                out.push(BackupFileEntry {
                    name: name.to_string(),
                    base64: encode_base64(&bytes),
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn payload_hash(payload: &BackupPayload) -> Result<String, (u16, &'static str)> {
    let raw = serde_json::to_vec(payload).map_err(|_| (500, "備份打包失敗"))?;
    let digest = Sha256::digest(&raw);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    Ok(hex)
}

/// Exports the full configuration, key pictures, and puzzle walls into a verified JSON bundle.
pub fn export_bundle(config: &AppConfig, config_dir: &Path) -> ApiResult {
    let pictures = collect_dir(&config_dir.join("pictures"), MAX_PICTURE_FILES);
    let walls = collect_dir(&config_dir.join("walls"), MAX_WALL_FILES);
    let payload = BackupPayload {
        config: config.clone(),
        pictures,
        walls,
    };
    let sha256 = payload_hash(&payload)?;
    let picture_count = payload.pictures.len();
    let wall_count = payload.walls.len();
    let bundle = BackupBundle {
        schema_version: BACKUP_SCHEMA_VERSION,
        sha256,
        payload,
    };
    Ok(json!({
        "bundle": bundle,
        "summary": {
            "profiles": config.profiles.len(),
            "pictures": picture_count,
            "walls": wall_count,
        }
    }))
}

/// Validates integrity & safety limits, then atomically restores config, pictures, and walls.
pub fn restore_bundle(
    body: &[u8],
    config_dir: &Path,
    store: &AtomicProfileStore,
) -> Result<(AppConfig, Value), (u16, &'static str)> {
    let bundle: BackupBundle =
        serde_json::from_slice(body).map_err(|_| (400, "備份檔格式不正確"))?;
    if bundle.schema_version != BACKUP_SCHEMA_VERSION {
        return Err((400, "不支援的備份檔版本"));
    }
    let expected = payload_hash(&bundle.payload)?;
    if bundle.sha256 != expected {
        return Err((400, "備份檔完整性驗證失敗，檔案可能已損毀"));
    }
    if bundle.payload.pictures.len() > MAX_PICTURE_FILES
        || bundle.payload.walls.len() > MAX_WALL_FILES
    {
        return Err((413, "備份檔內的圖片或拼圖牆數量超過上限"));
    }

    let mut total_bytes = 0usize;
    let mut decoded_pics = Vec::with_capacity(bundle.payload.pictures.len());
    for entry in &bundle.payload.pictures {
        if !is_safe_asset_name(&entry.name) {
            return Err((400, "備份檔包含不合法的圖片檔名"));
        }
        let bytes = decode_base64(&entry.base64).ok_or((400, "備份檔內的圖片資料已損毀"))?;
        if bytes.len() > MAX_SINGLE_ASSET_BYTES {
            return Err((413, "單張圖片超過大小上限"));
        }
        total_bytes = total_bytes.saturating_add(bytes.len());
        if total_bytes > MAX_TOTAL_RESTORE_BYTES {
            return Err((413, "備份檔總大小超過 32 MiB 上限"));
        }
        decoded_pics.push((entry.name.clone(), bytes));
    }

    let mut decoded_walls = Vec::with_capacity(bundle.payload.walls.len());
    for entry in &bundle.payload.walls {
        if !is_safe_asset_name(&entry.name) {
            return Err((400, "備份檔包含不合法的拼圖牆檔名"));
        }
        let bytes = decode_base64(&entry.base64).ok_or((400, "備份檔內的拼圖牆資料已損毀"))?;
        if bytes.len() > MAX_SINGLE_ASSET_BYTES {
            return Err((413, "單面拼圖牆超過大小上限"));
        }
        total_bytes = total_bytes.saturating_add(bytes.len());
        if total_bytes > MAX_TOTAL_RESTORE_BYTES {
            return Err((413, "備份檔總大小超過 32 MiB 上限"));
        }
        decoded_walls.push((entry.name.clone(), bytes));
    }

    let mut config = bundle.payload.config;
    if config.profiles.is_empty() {
        return Err((400, "備份檔沒有任何設定組"));
    }
    if !config
        .profiles
        .iter()
        .any(|p| p.id == config.active_profile_id)
    {
        config.active_profile_id = config.profiles[0].id.clone();
    }

    // Write pictures & walls first, then atomically save profiles.json (which preserves .prev.json).
    let pics_dir = config_dir.join("pictures");
    let walls_dir = config_dir.join("walls");
    fs::create_dir_all(&pics_dir).map_err(|_| (500, "無法建立圖片資料夾"))?;
    fs::create_dir_all(&walls_dir).map_err(|_| (500, "無法建立拼圖牆資料夾"))?;
    for (name, bytes) in &decoded_pics {
        fs::write(pics_dir.join(name), bytes).map_err(|_| (500, "還原圖片時寫入失敗"))?;
    }
    for (name, bytes) in &decoded_walls {
        fs::write(walls_dir.join(name), bytes).map_err(|_| (500, "還原拼圖牆時寫入失敗"))?;
    }
    store.save(&config).map_err(|_| (500, "還原設定檔失敗"))?;

    let summary = json!({
        "restored": true,
        "profiles": config.profiles.len(),
        "pictures": decoded_pics.len(),
        "walls": decoded_walls.len(),
    });
    Ok((config, summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_backup_round_trip_restores_config_pictures_and_walls() {
        let dir = std::env::temp_dir().join(format!("mh-backup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("pictures")).unwrap();
        fs::create_dir_all(dir.join("walls")).unwrap();
        fs::write(dir.join("pictures").join("k1.jpg"), b"\xff\xd8demo\xff\xd9").unwrap();
        fs::write(dir.join("walls").join("w1.wall"), b"walldata").unwrap();

        let cfg = AppConfig::default_starter();
        let exported = export_bundle(&cfg, &dir).unwrap();
        assert_eq!(exported["summary"]["pictures"], 1);
        assert_eq!(exported["summary"]["walls"], 1);

        let dest = dir.join("restored");
        let store = AtomicProfileStore::new(dest.join("profiles.json"));
        let raw = serde_json::to_vec(&exported["bundle"]).unwrap();
        let (restored_cfg, summary) = restore_bundle(&raw, &dest, &store).unwrap();
        assert_eq!(restored_cfg.active_profile_id, cfg.active_profile_id);
        assert_eq!(summary["pictures"], 1);
        assert_eq!(summary["walls"], 1);
        assert_eq!(
            fs::read(dest.join("pictures").join("k1.jpg")).unwrap(),
            b"\xff\xd8demo\xff\xd9"
        );
        assert_eq!(
            fs::read(dest.join("walls").join("w1.wall")).unwrap(),
            b"walldata"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tampered_bundle_or_path_traversal_is_rejected() {
        let dir = std::env::temp_dir().join(format!("mh-backup-bad-{}", std::process::id()));
        let store = AtomicProfileStore::new(dir.join("profiles.json"));
        let cfg = AppConfig::default_starter();
        let mut bundle = export_bundle(&cfg, &dir).unwrap()["bundle"].clone();
        bundle["sha256"] = json!("0".repeat(64));
        let raw = serde_json::to_vec(&bundle).unwrap();
        assert!(restore_bundle(&raw, &dir, &store).is_err());

        let bad_payload = BackupPayload {
            config: cfg,
            pictures: vec![BackupFileEntry {
                name: "../evil.exe".into(),
                base64: encode_base64(b"hi"),
            }],
            walls: vec![],
        };
        let bad = BackupBundle {
            schema_version: BACKUP_SCHEMA_VERSION,
            sha256: payload_hash(&bad_payload).unwrap(),
            payload: bad_payload,
        };
        let raw = serde_json::to_vec(&bad).unwrap();
        assert!(restore_bundle(&raw, &dir, &store).is_err());
    }
}
