//! Privacy-preserving opaque device IDs and safe URL validation.
//!
//! Raw Windows USB HID instance paths (`\\?\hid#vid_...`) and hardware serial numbers
//! must never leak into public UI state, diagnostic exports, or logs.

use hub_hal::ModuleModel;
use std::time::{SystemTime, UNIX_EPOCH};

/// Per-session salted FNV-1a hasher turning raw OS device paths into opaque logical IDs.
#[derive(Debug, Clone)]
pub struct OpaqueIdHasher {
    salt: u64,
}

impl OpaqueIdHasher {
    pub fn with_random_session_salt() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        let pid = u64::from(std::process::id());
        let salt = nanos ^ pid.rotate_left(17) ^ 0xA076_1D64_78BD_642F;
        Self { salt }
    }

    pub fn with_salt(salt: u64) -> Self {
        Self { salt }
    }

    /// Produces a stable-within-session, non-identifying ID like `hid-m4315-3a9f0c12`.
    pub fn logical_id(&self, model: &ModuleModel, raw_os_path: &str) -> String {
        self.namespaced_id(
            &format!("hid-{}", model.as_code().to_ascii_lowercase()),
            raw_os_path,
        )
    }

    /// Session-local ID for an OS resource; never returns the original path.
    pub fn namespaced_id(&self, namespace: &str, raw_os_path: &str) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325 ^ self.salt;
        for byte in raw_os_path.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
        let short = (hash ^ (hash >> 32)) as u32;
        format!("{namespace}-{short:08x}")
    }
}

/// Validates that a URL uses an allowed web scheme (`http://` or `https://`).
pub fn is_safe_web_url(url: &str) -> bool {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && trimmed.len() > 8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_id_hides_raw_usb_path_and_serial() {
        let hasher = OpaqueIdHasher::with_salt(0x1234_5678);
        let fake_path = concat!("\\\\?\\device#", "vid_2516&pid_0199#8&deadbeef&0&0000");
        let id = hasher.logical_id(&ModuleModel::M4315, fake_path);

        assert!(id.starts_with("hid-m4315-"));
        assert!(!id.contains("2516"));
        assert!(!id.contains("deadbeef"));
        assert!(!id.contains("device#"));
    }

    #[test]
    fn url_validator_blocks_unsafe_schemes() {
        assert!(is_safe_web_url("https://github.com/b22779200/masterhub-rs"));
        assert!(is_safe_web_url("http://127.0.0.1:8080"));
        assert!(!is_safe_web_url("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_safe_web_url("javascript:alert(1)"));
        assert!(!is_safe_web_url("ms-msdt:/id"));
    }
}
