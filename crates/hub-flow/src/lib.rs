//! Lightweight flow dispatcher, atomic dual-backup profile store, and anti-stuck-key guard.
//!
//! Strictly decoupled from USB HID details: routes semantic `ControlEvent`s to `ActionKind`s.

use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome, ActionSafetyClass};
use hub_hal::ModuleModel;
use hub_modules::{ControlEvent, ControlId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FlowError {
    #[error("profile store io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("profile json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("action error: {0}")]
    Action(#[from] ActionError),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub model: ModuleModel,
    pub control_index: u8,
    pub label: String,
    pub action: ActionKind,
    /// True only for imported untrusted community actions that need one-time user consent.
    #[serde(default)]
    pub awaiting_import_consent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub match_process: Option<String>,
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub schema_version: u32,
    pub revision: u64,
    pub active_profile_id: String,
    pub profiles: Vec<Profile>,
}

impl AppConfig {
    pub fn default_starter() -> Self {
        Self {
            schema_version: 1,
            revision: 1,
            active_profile_id: "default".to_string(),
            profiles: vec![Profile {
                id: "default".to_string(),
                name: "Default".to_string(),
                match_process: None,
                bindings: Vec::new(),
            }],
        }
    }

    /// Exports a privacy-scrubbed copy with personal paths stripped.
    pub fn export_sanitized(&self) -> Self {
        let profiles = self
            .profiles
            .iter()
            .map(|p| Profile {
                id: p.id.clone(),
                name: p.name.clone(),
                match_process: p.match_process.clone(),
                bindings: p
                    .bindings
                    .iter()
                    .map(|b| Binding {
                        model: b.model.clone(),
                        control_index: b.control_index,
                        label: b.label.clone(),
                        action: b.action.sanitized_for_export(),
                        awaiting_import_consent: b.action.safety_class()
                            == ActionSafetyClass::RequiresImportConsent,
                    })
                    .collect(),
            })
            .collect();

        Self {
            schema_version: self.schema_version,
            revision: self.revision,
            active_profile_id: self.active_profile_id.clone(),
            profiles,
        }
    }
}

/// Atomic dual-backup JSON store: never overwrites a good backup with corrupted data.
pub struct AtomicProfileStore {
    primary: PathBuf,
    backup: PathBuf,
}

impl AtomicProfileStore {
    pub fn new(primary: impl Into<PathBuf>) -> Self {
        let primary = primary.into();
        let mut backup = primary.clone();
        backup.set_extension("prev.json");
        Self { primary, backup }
    }

    pub fn save(&self, config: &AppConfig) -> Result<(), FlowError> {
        if let Some(parent) = self.primary.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = serde_json::to_string_pretty(config)?;

        // Preserve existing valid primary into backup before replacing.
        if self.primary.is_file() {
            if let Ok(existing) = fs::read_to_string(&self.primary) {
                if serde_json::from_str::<AppConfig>(&existing).is_ok() {
                    let tmp_bak = self.temp_path(&self.backup);
                    fs::write(&tmp_bak, existing)?;
                    fs::rename(&tmp_bak, &self.backup)?;
                }
            }
        }

        let tmp = self.temp_path(&self.primary);
        fs::write(&tmp, serialized)?;
        fs::rename(&tmp, &self.primary)?;
        Ok(())
    }

    pub fn load_or_recover(&self) -> Result<AppConfig, FlowError> {
        if self.primary.is_file() {
            if let Ok(raw) = fs::read_to_string(&self.primary) {
                if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                    return Ok(cfg);
                }
            }
        }
        if self.backup.is_file() {
            if let Ok(raw) = fs::read_to_string(&self.backup) {
                if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                    return Ok(cfg);
                }
            }
        }
        Ok(AppConfig::default_starter())
    }

    fn temp_path(&self, target: &Path) -> PathBuf {
        let mut p = target.to_path_buf();
        let fname = target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("config");
        p.set_file_name(format!(".{fname}.tmp"));
        p
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchMode {
    /// Normal everyday operation — actions run immediately out of the box.
    Active,
    /// While the user is editing a key in the UI — highlights without firing macros.
    EditingPreview,
}

/// Decoupled event-to-action dispatcher with automatic anti-stuck-key protection.
pub struct FlowDispatcher<B: ActionBackend> {
    config: AppConfig,
    mode: DispatchMode,
    backend: B,
    held_hotkeys: HashMap<ControlId, Vec<String>>,
}

impl<B: ActionBackend> FlowDispatcher<B> {
    pub fn new(config: AppConfig, backend: B) -> Self {
        Self {
            config,
            mode: DispatchMode::Active,
            backend,
            held_hotkeys: HashMap::new(),
        }
    }

    pub fn set_mode(&mut self, mode: DispatchMode) {
        if mode != DispatchMode::Active {
            self.release_all_held();
        }
        self.mode = mode;
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn active_profile_id(&self) -> &str {
        &self.config.active_profile_id
    }

    pub fn handle_event(
        &mut self,
        event: &ControlEvent,
    ) -> Result<Option<ActionOutcome>, FlowError> {
        match event {
            ControlEvent::DeviceDisconnected { device_id } => {
                self.release_held_for_device(device_id);
                Ok(None)
            }
            ControlEvent::KeyRelease(cid) | ControlEvent::EncoderRelease(cid) => {
                if let Some(keys) = self.held_hotkeys.remove(cid) {
                    self.backend.release_held_keys(&keys);
                }
                Ok(None)
            }
            ControlEvent::KeyPress(cid) | ControlEvent::EncoderPress(cid) => {
                if self.mode == DispatchMode::EditingPreview {
                    return Ok(None);
                }
                let Some(binding) = self.find_binding(&cid.model, cid.index).cloned() else {
                    return Ok(None);
                };
                if binding.awaiting_import_consent {
                    return Err(FlowError::Action(ActionError::ConsentRequired(
                        binding.label,
                    )));
                }
                if let ActionKind::SwitchProfile { profile_id } = &binding.action {
                    if self.config.profiles.iter().any(|p| p.id == *profile_id) {
                        self.config.active_profile_id = profile_id.clone();
                        return Ok(Some(ActionOutcome {
                            executed: true,
                            summary: format!("switched profile to {profile_id}"),
                        }));
                    }
                }
                if let ActionKind::Hotkey { keys } = &binding.action {
                    self.held_hotkeys.insert(cid.clone(), keys.clone());
                }
                let outcome = self.backend.execute(&binding.action)?;
                Ok(Some(outcome))
            }
            ControlEvent::EncoderRotate { control, .. }
            | ControlEvent::RollerMove { control, .. }
            | ControlEvent::FaderMove { control, .. } => {
                if self.mode == DispatchMode::EditingPreview {
                    return Ok(None);
                }
                let Some(binding) = self.find_binding(&control.model, control.index).cloned()
                else {
                    return Ok(None);
                };
                if binding.awaiting_import_consent {
                    return Err(FlowError::Action(ActionError::ConsentRequired(
                        binding.label,
                    )));
                }
                let outcome = self.backend.execute(&binding.action)?;
                Ok(Some(outcome))
            }
        }
    }

    pub fn release_all_held(&mut self) {
        for (_, keys) in self.held_hotkeys.drain() {
            self.backend.release_held_keys(&keys);
        }
    }

    fn release_held_for_device(&mut self, device_id: &str) {
        let to_release: Vec<ControlId> = self
            .held_hotkeys
            .keys()
            .filter(|cid| cid.device_id == device_id)
            .cloned()
            .collect();
        for cid in to_release {
            if let Some(keys) = self.held_hotkeys.remove(&cid) {
                self.backend.release_held_keys(&keys);
            }
        }
    }

    fn find_binding(&self, model: &ModuleModel, index: u8) -> Option<&Binding> {
        let profile = self
            .config
            .profiles
            .iter()
            .find(|p| p.id == self.config.active_profile_id)?;
        profile
            .bindings
            .iter()
            .find(|b| b.model == *model && b.control_index == index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_actions::RecordingBackend;

    #[test]
    fn disconnect_releases_held_hotkeys_automatically() {
        let mut cfg = AppConfig::default_starter();
        cfg.profiles[0].bindings.push(Binding {
            model: ModuleModel::M4315,
            control_index: 0,
            label: "Mute Mic".to_string(),
            action: ActionKind::Hotkey {
                keys: vec!["Ctrl".to_string(), "Shift".to_string(), "M".to_string()],
            },
            awaiting_import_consent: false,
        });

        let mut dispatcher = FlowDispatcher::new(cfg, RecordingBackend::default());
        let cid = ControlId {
            device_id: "sim-m4315-0".to_string(),
            model: ModuleModel::M4315,
            index: 0,
        };
        dispatcher
            .handle_event(&ControlEvent::KeyPress(cid))
            .unwrap();
        assert_eq!(dispatcher.backend().executed.len(), 1);

        dispatcher
            .handle_event(&ControlEvent::DeviceDisconnected {
                device_id: "sim-m4315-0".to_string(),
            })
            .unwrap();
        assert_eq!(
            dispatcher.backend().released_keys,
            vec![vec![
                "Ctrl".to_string(),
                "Shift".to_string(),
                "M".to_string()
            ]]
        );
    }

    #[test]
    fn atomic_store_recovers_from_corrupt_primary_using_backup() {
        let dir = std::env::temp_dir().join(format!("masterhub-rs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = AtomicProfileStore::new(dir.join("profiles.json"));

        let mut v1 = AppConfig::default_starter();
        v1.revision = 1;
        store.save(&v1).unwrap();

        let mut v2 = v1.clone();
        v2.revision = 2;
        store.save(&v2).unwrap();

        // Corrupt primary file; backup must recover v1 cleanly.
        fs::write(dir.join("profiles.json"), "{corrupt json").unwrap();
        let recovered = store.load_or_recover().unwrap();
        assert_eq!(recovered.revision, 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
