//! A file for the community, checked after all sanitisers have run.

use crate::refs::{follow_ids, map_actions};
use crate::scan::{clean_text, clean_value, ScanCounts};
use hub_actions::ActionKind;
use hub_flow::{AppConfig, BindingAction};
use hub_integrations::IntegrationAction;
use hub_macros::MacroError;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use thiserror::Error;

/// Holds no text from the profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ExportError {
    #[error("the profile could not be prepared for sharing")]
    Unprepared,
    /// Masking did not settle, so no file is produced.
    #[error("private data was still found after cleaning")]
    StillPrivate,
}

impl From<MacroError> for ExportError {
    fn from(_: MacroError) -> Self {
        Self::Unprepared
    }
}

impl From<serde_json::Error> for ExportError {
    fn from(_: serde_json::Error) -> Self {
        Self::Unprepared
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct CleanupReport {
    /// Texts that the sanitisers of `hub-integrations`, `hub-macros` and `hub-flow` changed or
    /// removed, and page ids that had to be replaced.
    pub by_sanitizers: usize,
    /// What the last scan still found and masked.
    pub by_final_scan: ScanCounts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedExport {
    /// Same format as the user's own configuration, so every import accepts it.
    pub json: String,
    pub cleanup: CleanupReport,
}

const MAX_PASSES: usize = 4;

/// Produces the JSON to share. `config` is unchanged.
///
/// The result passed a full scan that found nothing. The scan knows patterns only: a private
/// name in a label, a file name or an unmarked short password is not recognised, so let the
/// user look at the file before it is published.
pub fn export_verified_clean(config: &AppConfig) -> Result<VerifiedExport, ExportError> {
    let mut copy = config.clone();
    copy.put_parts_in();
    replace_private_ids(&mut copy)?;
    for binding in copy.profiles.iter_mut().flat_map(|p| &mut p.bindings) {
        map_actions(&mut binding.action, sanitize_integration)?;
        if let BindingAction::Sequence(sequence) = &mut binding.action {
            *sequence = sequence.sanitized_for_export()?;
        }
    }
    let mut value = serde_json::to_value(copy.export_sanitized())?;
    let by_sanitizers = changed_texts(&serde_json::to_value(config)?, &value);

    let mut by_final_scan = ScanCounts::default();
    for _ in 0..MAX_PASSES {
        let mut found = ScanCounts::default();
        clean_value(&mut value, &mut found);
        if found.total() == 0 {
            // Back through the types, so that the file is certain to load again.
            let clean: AppConfig = serde_json::from_value(value)?;
            return Ok(VerifiedExport {
                json: serde_json::to_string_pretty(&clean)?,
                cleanup: CleanupReport {
                    by_sanitizers,
                    by_final_scan,
                },
            });
        }
        by_final_scan.add(found);
    }
    Err(ExportError::StillPrivate)
}

fn sanitize_integration(action: &ActionKind) -> Result<ActionKind, ExportError> {
    Ok(match IntegrationAction::from_action_kind(action) {
        Ok(known) => known.sanitized_for_export().to_action_kind()?,
        Err(_) => action.clone(),
    })
}

/// A masked id could be the same for two pages, so private ids get a number instead.
fn replace_private_ids(config: &mut AppConfig) -> Result<(), ExportError> {
    let mut new_ids = HashMap::new();
    for index in 0..config.profiles.len() {
        let id = config.profiles[index].id.clone();
        let mut found = ScanCounts::default();
        clean_text(&id, &mut found);
        if found.total() == 0 {
            continue;
        }
        let new_id = (index + 1..)
            .map(|number| format!("profile-{number}"))
            .find(|new| config.profiles.iter().all(|page| page.id != *new))
            .expect("there are more numbers than profiles");
        config.profiles[index].id.clone_from(&new_id);
        if config.active_profile_id == id {
            config.active_profile_id.clone_from(&new_id);
        }
        new_ids.insert(id, new_id);
    }
    for page in &mut config.profiles {
        follow_ids(page, &new_ids)?;
    }
    Ok(())
}

/// Texts in `before` that `after` does not have in the same place.
fn changed_texts(before: &Value, after: &Value) -> usize {
    match (before, after) {
        (Value::Array(before), Value::Array(after)) => (before.iter())
            .enumerate()
            .map(|(index, item)| changed_texts(item, after.get(index).unwrap_or(&Value::Null)))
            .sum(),
        (Value::Object(before), Value::Object(after)) => (before.iter())
            .map(|(key, item)| match after.get(key) {
                Some(other) => changed_texts(item, other),
                None => 1,
            })
            .sum(),
        (Value::String(before), after) => usize::from(after.as_str() != Some(before)),
        _ => 0,
    }
}
