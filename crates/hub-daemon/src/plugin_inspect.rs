//! Read-only review of a plugin manifest. Nothing is downloaded, stored, approved or run.
use crate::server::ApiResult;
use hub_plugins::{PluginError, PluginManifestValidator};
use serde_json::json;

pub(crate) fn inspect(raw: &[u8]) -> ApiResult {
    let plugin = PluginManifestValidator.from_json(raw).map_err(describe)?;
    let manifest = plugin.manifest();
    Ok(json!({
        "name": clean_name(&manifest.name),
        "version": manifest.version,
        "action_count": manifest.actions.len(),
        "permissions": manifest.permissions,
        "high_risk": plugin.is_high_risk(),
        "requires_user_approval": plugin.requires_user_approval(),
    }))
}

/// Removes home folder names, and the invisible marks that can make a name read as another one.
fn clean_name(name: &str) -> String {
    let visible: String = name
        .chars()
        .filter(|c| {
            !matches!(c, '\u{ad}' | '\u{61c}' | '\u{feff}' | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
        })
        .collect();
    hub_macros::scrub_user_paths(&visible)
}

fn describe(error: PluginError) -> (u16, &'static str) {
    match error {
        PluginError::TooLarge => (413, "外掛清單太大，上限為 64 KB"),
        PluginError::InvalidJson => (
            400,
            "看不懂這份外掛清單：格式不正確、缺少欄位，或含有不認得的欄位或權限",
        ),
        PluginError::UnsupportedApi => (400, "這個外掛使用不支援的介面版本"),
        PluginError::InvalidId => (
            400,
            "已攔截：外掛或動作的識別碼含有不允許的字元，可能想存取其他資料夾",
        ),
        PluginError::TooManyActions => (400, "外掛宣告的動作太多，上限為 128 個"),
        PluginError::DuplicateId => (400, "外掛宣告了重複的動作"),
        PluginError::SafetyMismatch => {
            (400, "已攔截：外掛要求了高風險權限，卻沒有宣告自己是高風險")
        }
        _ => (400, "外掛清單的名稱、版本、動作或權限不正確"),
    }
}
