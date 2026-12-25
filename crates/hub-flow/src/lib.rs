//! Lightweight flow dispatcher, atomic dual-backup profile store, and anti-stuck-key guard.
//!
//! Strictly decoupled from USB HID details: routes semantic `ControlEvent`s to `ActionKind`s.

use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome};
use hub_macros::{RunStatus, SequenceRunner, SequenceStep};
mod playback;
use hub_hal::ModuleModel;
use hub_modules::{ControlEvent, ControlId};
pub use playback::{BindingAction, PlaybackControl, StepReport};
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
    pub action: BindingAction,
    /// True only for imported untrusted community actions that need one-time user consent.
    #[serde(default)]
    pub awaiting_import_consent: bool,
    /// The user's own picture for a key with a screen: the name of a file that the engine keeps.
    /// Without one the screen shows the usual picture of the action. Never shared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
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
        let mut copy = self.clone();
        copy.mark_imported();
        // Traverse the complete JSON tree, including object keys and future fields.
        let mut value = serde_json::to_value(copy).expect("config serializes");
        fn scrub(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::String(s) => *s = hub_macros::scrub_user_paths(s),
                serde_json::Value::Array(items) => items.iter_mut().for_each(scrub),
                serde_json::Value::Object(map) => {
                    for (key, mut item) in std::mem::take(map) {
                        scrub(&mut item);
                        map.insert(hub_macros::scrub_user_paths(&key), item);
                    }
                }
                _ => (),
            }
        }
        scrub(&mut value);
        serde_json::from_value(value).expect("scrubbing preserves config structure")
    }

    /// Use at a community-file boundary, never for the user's own trusted store.
    pub fn import_json(raw: &str) -> Result<Self, FlowError> {
        let mut config: Self = serde_json::from_str(raw)?;
        config.mark_imported();
        Ok(config)
    }

    fn has_pictures(&self) -> bool {
        let mut bindings = self.profiles.iter().flat_map(|p| &p.bindings);
        bindings.any(|b| b.picture.is_some())
    }

    pub fn mark_imported(&mut self) {
        for profile in &mut self.profiles {
            for binding in &mut profile.bindings {
                // The file with the picture stays on the computer it belongs to.
                binding.picture = None;
                binding.awaiting_import_consent |=
                    binding.action.requires_consent() || binding.action.awaiting_import_consent();
                if let BindingAction::Sequence(sequence) = &mut binding.action {
                    if sequence.safety_class()
                        == hub_actions::ActionSafetyClass::RequiresImportConsent
                    {
                        *sequence = hub_macros::ActionSequence::import_json(
                            &sequence.to_json().expect("sequence serializes"),
                        )
                        .expect("existing sequence is valid");
                    }
                }
            }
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
                if let Ok(old) = serde_json::from_str::<AppConfig>(&existing) {
                    // Older versions read the new file too, but lose the pictures when they save.
                    // So the last file without any is kept once.
                    let kept = self.primary.with_extension("before-pictures.json");
                    if config.has_pictures() && !old.has_pictures() && !kept.exists() {
                        let tmp = self.temp_path(&kept);
                        fs::write(&tmp, &existing)?;
                        fs::rename(&tmp, &kept)?;
                    }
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
    control: PlaybackControl,
    fallback: String,
    automatic: bool,
    last_steps: Vec<StepReport>,
    backend: B,
    held_hotkeys: HashMap<ControlId, Vec<String>>,
}

impl<B: ActionBackend> FlowDispatcher<B> {
    pub fn new(config: AppConfig, backend: B) -> Self {
        let fallback = config.active_profile_id.clone();
        Self {
            config,
            control: PlaybackControl::default(),
            fallback,
            automatic: false,
            last_steps: Vec::new(),
            backend,
            held_hotkeys: HashMap::new(),
        }
    }

    pub fn set_mode(&mut self, mode: DispatchMode) {
        if mode != DispatchMode::Active {
            self.release_all_held();
        }
        self.control.set_mode(mode);
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn active_profile_id(&self) -> &str {
        &self.config.active_profile_id
    }

    /// The page of keys that is in use now.
    pub fn active_profile(&self) -> Option<&Profile> {
        let id = &self.config.active_profile_id;
        self.config.profiles.iter().find(|p| p.id == *id)
    }

    /// Apply edits without turning an automatically selected page into the manual fallback.
    /// A UI can explicitly mark a manual selection, even when it selects the same page.
    pub fn replace_config(&mut self, config: AppConfig, manual_selection: bool) {
        self.release_all_held();
        if manual_selection
            || config.active_profile_id != self.config.active_profile_id
            || !config.profiles.iter().any(|p| p.id == self.fallback)
        {
            self.fallback.clone_from(&config.active_profile_id);
            self.automatic = false;
        }
        self.config = config;
    }

    /// A handle for input/UI watchers; usable while a sequence blocks this thread.
    pub fn playback_control(&self) -> PlaybackControl {
        self.control.clone()
    }

    pub fn last_steps(&self) -> &[StepReport] {
        &self.last_steps
    }

    pub fn switch_profile(&mut self, id: &str) -> bool {
        if !self.config.profiles.iter().any(|p| p.id == id) {
            return false;
        }
        self.release_all_held();
        self.config.active_profile_id = id.into();
        self.fallback = id.into();
        self.automatic = false;
        true
    }

    pub fn on_foreground_process_changed(&mut self, process_name: Option<&str>) -> Option<String> {
        let filename = |name: &str| {
            name.rsplit(['/', '\\'])
                .next()
                .unwrap_or(name)
                .to_ascii_lowercase()
        };
        let matched = process_name
            .filter(|s| !s.trim().is_empty())
            .and_then(|name| {
                self.config
                    .profiles
                    .iter()
                    .find(|p| {
                        p.match_process.as_deref().is_some_and(|rule| {
                            !rule.trim().is_empty() && filename(rule) == filename(name)
                        })
                    })
                    .map(|p| p.id.clone())
            });
        let target = if let Some(id) = matched {
            // A match to the current manual page must not change its ownership.
            if id == self.config.active_profile_id {
                return None;
            }
            self.automatic = true;
            id
        } else if self.automatic {
            self.automatic = false;
            self.fallback.clone()
        } else {
            return None;
        };
        if target == self.config.active_profile_id {
            return None;
        }
        self.release_all_held();
        self.config.active_profile_id.clone_from(&target);
        Some(target)
    }

    pub fn handle_event(
        &mut self,
        event: &ControlEvent,
    ) -> Result<Option<ActionOutcome>, FlowError> {
        self.last_steps.clear();
        let (control, hold) = match event {
            ControlEvent::DeviceDisconnected { device_id } => {
                self.control.on_device_disconnected(device_id);
                self.release_held_for_device(device_id);
                return Ok(None);
            }
            ControlEvent::KeyRelease(cid) | ControlEvent::EncoderRelease(cid) => {
                if let Some(keys) = self.held_hotkeys.remove(cid) {
                    self.backend.release_held_keys(&keys);
                }
                return Ok(None);
            }
            ControlEvent::KeyPress(cid) | ControlEvent::EncoderPress(cid) => (cid, true),
            ControlEvent::EncoderRotate { control, .. }
            | ControlEvent::RollerMove { control, .. }
            | ControlEvent::FaderMove { control, .. } => (control, false),
        };
        let Some(cancel) = self.control.begin(&control.device_id) else {
            return Ok(None);
        };
        let result = self.execute_binding(control, hold, &cancel);
        self.control.finish();
        result
    }

    fn execute_binding(
        &mut self,
        control: &ControlId,
        hold: bool,
        cancel: &hub_macros::CancelToken,
    ) -> Result<Option<ActionOutcome>, FlowError> {
        let Some(binding) = self.find_binding(&control.model, control.index).cloned() else {
            return Ok(None);
        };
        if binding.awaiting_import_consent || binding.action.awaiting_import_consent() {
            return Err(ActionError::ConsentRequired(binding.label).into());
        }
        match binding.action {
            BindingAction::Single(action) => {
                if matches!(action, ActionKind::SwitchProfile { .. }) {
                    self.release_all_held();
                }
                let mut backend = playback::ProfileBackend {
                    backend: &mut self.backend,
                    config: &mut self.config,
                    fallback: &mut self.fallback,
                    automatic: &mut self.automatic,
                    reports: &mut self.last_steps,
                    steps: &[],
                    cursor: 0,
                };
                let outcome = backend.execute(&action);
                if let ActionKind::Hotkey { keys } = action {
                    if hold && outcome.is_ok() {
                        self.held_hotkeys.insert(control.clone(), keys);
                    } else {
                        self.backend.release_held_keys(&keys);
                    }
                }
                Ok(Some(outcome?))
            }
            BindingAction::Sequence(sequence) => {
                self.release_all_held();
                let mut backend = playback::ProfileBackend {
                    backend: &mut self.backend,
                    config: &mut self.config,
                    fallback: &mut self.fallback,
                    automatic: &mut self.automatic,
                    reports: &mut self.last_steps,
                    steps: sequence.steps(),
                    cursor: 0,
                };
                let summary = SequenceRunner::new()
                    .run(&sequence, &mut backend, cancel)
                    .map_err(|e| ActionError::ExecutionFailed(e.to_string()))?;
                for (index, step) in sequence
                    .steps()
                    .iter()
                    .enumerate()
                    .take(summary.completed_steps)
                {
                    if let SequenceStep::DelayMs(ms) = step {
                        self.last_steps.push(StepReport {
                            index,
                            executed: true,
                            summary: format!("已等待 {ms} 毫秒"),
                        });
                    }
                }
                for index in 0..summary.total_steps {
                    if !self.last_steps.iter().any(|step| step.index == index) {
                        self.last_steps.push(StepReport {
                            index,
                            executed: false,
                            summary: "未執行（已中止）".into(),
                        });
                    }
                }
                self.last_steps.sort_by_key(|s| s.index);
                let status = match summary.status {
                    RunStatus::Completed => "全部完成",
                    RunStatus::Cancelled(_) => "已停止",
                    RunStatus::Failed { .. } => "動作未完成，已停止",
                };
                Ok(Some(ActionOutcome {
                    executed: summary.status == RunStatus::Completed,
                    summary: format!(
                        "已完成 {} / {} 個步驟（{}）",
                        summary.completed_steps, summary.total_steps, status
                    ),
                }))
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
        self.active_profile()?
            .bindings
            .iter()
            .find(|b| b.model == *model && b.control_index == index)
    }
}

#[cfg(test)]
mod flow_tests;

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
            }
            .into(),
            awaiting_import_consent: false,
            picture: None,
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

    #[test]
    fn older_files_work_as_they_are_and_are_kept_before_the_first_picture() {
        let dir = std::env::temp_dir().join(format!("masterhub-upgrade-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // As version 0.1.0 wrote it.
        let old = r#"{"schema_version":1,"revision":7,"active_profile_id":"default","profiles":[{"id":"default","name":"Default","match_process":null,"bindings":[{"model":"M4315","control_index":0,"label":"Play","action":{"type":"media","command":"PlayPause"},"awaiting_import_consent":false}]}]}"#;
        fs::write(dir.join("profiles.json"), old).unwrap();
        let store = AtomicProfileStore::new(dir.join("profiles.json"));
        let kept = dir.join("profiles.before-pictures.json");
        let mut config = store.load_or_recover().unwrap();
        assert_eq!((config.revision, config.profiles[0].bindings.len()), (7, 1));

        store.save(&config).unwrap();
        let same = fs::read_to_string(dir.join("profiles.json")).unwrap();
        assert!(!same.contains("picture") && !kept.exists());

        let name = "ab".repeat(16);
        config.profiles[0].bindings[0].picture = Some(name.clone());
        store.save(&config).unwrap();
        assert_eq!(store.load_or_recover().unwrap(), config);
        assert_eq!(fs::read_to_string(&kept).unwrap(), same);
        config.profiles[0].bindings[0].picture = None;
        store.save(&config).unwrap();
        config.revision = 9;
        config.profiles[0].bindings[0].picture = Some(name.clone());
        store.save(&config).unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), same, "kept only once");

        // Pictures are not part of a file for others, and one from others cannot name any.
        let shared = serde_json::to_string(&config.export_sanitized()).unwrap();
        assert!(!shared.contains(&name) && !shared.contains("picture"));
        let raw = serde_json::to_string(&config).unwrap();
        assert!(!AppConfig::import_json(&raw).unwrap().has_pictures());
        let _ = fs::remove_dir_all(&dir);
    }
}
