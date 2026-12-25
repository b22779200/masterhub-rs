use crate::PluginError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const PLUGIN_API_VERSION: u32 = 1;
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_PLUGIN_ACTIONS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginPermission {
    Network,
    LaunchProcess,
    ReadFiles,
    WriteFiles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SafetyLevel {
    Low,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginAction {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    /// Exactly three unsigned decimal components, for example `1.0.0`.
    pub version: String,
    pub api_version: u32,
    pub permissions: Vec<PluginPermission>,
    pub actions: Vec<PluginAction>,
    pub safety_level: SafetyLevel,
}

/// Immutable validated snapshot; approval is never accepted from a manifest field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedPlugin {
    manifest: PluginManifest,
    high_risk: bool,
}

impl ValidatedPlugin {
    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    pub fn is_high_risk(&self) -> bool {
        self.high_risk
    }

    pub fn requires_user_approval(&self) -> bool {
        true
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PluginManifestValidator;

impl PluginManifestValidator {
    /// Check byte length before parsing. The host must also bound its file read.
    pub fn from_json(&self, bytes: &[u8]) -> Result<ValidatedPlugin, PluginError> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(PluginError::TooLarge);
        }
        let manifest = serde_json::from_slice(bytes).map_err(|_| PluginError::InvalidJson)?;
        self.validate(manifest)
    }

    pub fn validate(&self, manifest: PluginManifest) -> Result<ValidatedPlugin, PluginError> {
        // Bound constructed manifests as well as deserialized ones.
        let encoded = serde_json::to_vec(&manifest).map_err(|_| PluginError::InvalidManifest)?;
        if encoded.len() > MAX_MANIFEST_BYTES {
            return Err(PluginError::TooLarge);
        }
        valid_id(&manifest.id)?;
        if manifest.api_version != PLUGIN_API_VERSION {
            return Err(PluginError::UnsupportedApi);
        }
        let version: Vec<_> = manifest.version.split('.').collect();
        if !valid_name(&manifest.name)
            || version.len() != 3
            || version.iter().any(|v| {
                v.is_empty()
                    || (v.len() > 1 && v.starts_with('0'))
                    || !v.bytes().all(|b| b.is_ascii_digit())
                    || v.parse::<u32>().is_err()
            })
            || manifest.actions.is_empty()
        {
            return Err(PluginError::InvalidManifest);
        }
        if manifest.actions.len() > MAX_PLUGIN_ACTIONS {
            return Err(PluginError::TooManyActions);
        }
        let mut ids = BTreeSet::new();
        for action in &manifest.actions {
            valid_id(&action.id)?;
            if !valid_name(&action.name) {
                return Err(PluginError::InvalidManifest);
            }
            if !ids.insert(&action.id) {
                return Err(PluginError::DuplicateId);
            }
        }
        if manifest.permissions.iter().collect::<BTreeSet<_>>().len() != manifest.permissions.len()
        {
            return Err(PluginError::InvalidManifest);
        }
        let high_risk =
            !manifest.permissions.is_empty() || manifest.safety_level == SafetyLevel::High;
        if high_risk && manifest.safety_level != SafetyLevel::High {
            return Err(PluginError::SafetyMismatch);
        }
        Ok(ValidatedPlugin {
            manifest,
            high_risk,
        })
    }
}

fn valid_name(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
}

fn valid_id(value: &str) -> Result<(), PluginError> {
    if value.is_empty()
        || value.len() > 128
        || !value.as_bytes()[0].is_ascii_lowercase()
        || !value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
        || value.contains("..")
        || !value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        Err(PluginError::InvalidId)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn example() -> PluginManifest {
        PluginManifest {
            id: "org.example.demo".into(),
            name: "Demo".into(),
            version: "1.0.0".into(),
            api_version: 1,
            permissions: vec![],
            actions: vec![PluginAction {
                id: "demo.run".into(),
                name: "Run".into(),
            }],
            safety_level: SafetyLevel::Low,
        }
    }

    #[test]
    fn round_trip_and_mandatory_consent() {
        let m = example();
        let p = PluginManifestValidator
            .from_json(&serde_json::to_vec(&m).unwrap())
            .unwrap();
        assert_eq!(p.manifest(), &m);
        assert!(p.requires_user_approval());
        assert!(!p.is_high_risk());
    }

    #[test]
    fn traversal_and_ambiguous_ids_are_rejected() {
        for id in [
            "..", "a..b", "a/b", "a\\b", "a%2fb", "a:b", ".a", "a.", "A", "", "é",
        ] {
            let mut m = example();
            m.id = id.into();
            assert_eq!(
                PluginManifestValidator.validate(m),
                Err(PluginError::InvalidId)
            );
        }
    }

    #[test]
    fn permissions_cannot_understate_risk() {
        for permission in [
            PluginPermission::Network,
            PluginPermission::LaunchProcess,
            PluginPermission::ReadFiles,
            PluginPermission::WriteFiles,
        ] {
            let mut m = example();
            m.permissions.push(permission);
            assert_eq!(
                PluginManifestValidator.validate(m.clone()),
                Err(PluginError::SafetyMismatch)
            );
            m.safety_level = SafetyLevel::High;
            let p = PluginManifestValidator.validate(m).unwrap();
            assert!(p.is_high_risk() && p.requires_user_approval());
        }
    }

    #[test]
    fn limits_duplicates_and_unknown_fields_fail_closed() {
        let mut m = example();
        m.actions = vec![m.actions[0].clone(); MAX_PLUGIN_ACTIONS + 1];
        assert_eq!(
            PluginManifestValidator.validate(m),
            Err(PluginError::TooManyActions)
        );
        let mut m = example();
        m.actions.push(m.actions[0].clone());
        assert_eq!(
            PluginManifestValidator.validate(m),
            Err(PluginError::DuplicateId)
        );
        assert_eq!(
            PluginManifestValidator.from_json(&vec![b' '; MAX_MANIFEST_BYTES + 1]),
            Err(PluginError::TooLarge)
        );
        let mut json = serde_json::to_value(example()).unwrap();
        json["approved"] = true.into();
        assert_eq!(
            PluginManifestValidator.from_json(&serde_json::to_vec(&json).unwrap()),
            Err(PluginError::InvalidJson)
        );
        for version in ["1", "1.0", "01.0.0", "1.0.x", "1.0.0-beta"] {
            let mut m = example();
            m.version = version.into();
            assert_eq!(
                PluginManifestValidator.validate(m),
                Err(PluginError::InvalidManifest)
            );
        }
    }

    #[test]
    fn exact_boundaries_and_invalid_declarations() {
        let mut m = example();
        m.actions = (0..MAX_PLUGIN_ACTIONS)
            .map(|i| PluginAction {
                id: format!("action{i}"),
                name: "Run".into(),
            })
            .collect();
        assert!(PluginManifestValidator.validate(m).is_ok());
        let mut bytes = serde_json::to_vec(&example()).unwrap();
        bytes.resize(MAX_MANIFEST_BYTES, b' ');
        assert!(PluginManifestValidator.from_json(&bytes).is_ok());
        bytes.push(b' ');
        assert_eq!(
            PluginManifestValidator.from_json(&bytes),
            Err(PluginError::TooLarge)
        );
        let mut m = example();
        m.api_version = 2;
        assert_eq!(
            PluginManifestValidator.validate(m),
            Err(PluginError::UnsupportedApi)
        );
        let mut m = example();
        m.name = "bad\nname".into();
        assert_eq!(
            PluginManifestValidator.validate(m),
            Err(PluginError::InvalidManifest)
        );
        let mut json = serde_json::to_value(example()).unwrap();
        json["permissions"] = serde_json::json!(["unknown_permission"]);
        assert_eq!(
            PluginManifestValidator.from_json(&serde_json::to_vec(&json).unwrap()),
            Err(PluginError::InvalidJson)
        );
        let mut m = example();
        m.permissions = vec![PluginPermission::Network; 2];
        m.safety_level = SafetyLevel::High;
        assert_eq!(
            PluginManifestValidator.validate(m),
            Err(PluginError::InvalidManifest)
        );
    }
}
