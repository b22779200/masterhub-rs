//! Review of a file from someone else, and the user's answer to it.

use crate::describe::{control_exists, position};
use crate::refs::map_actions;
use crate::risk::{assess, RiskyAction};
use crate::schema::read_profiles;
use crate::text::{plain, LocalizedText};
use crate::ImportError;
use hub_actions::ActionKind;
use hub_flow::{Binding, BindingAction, Light, Profile};
use hub_integrations::IntegrationAction;
use hub_macros::MacroError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

/// 256 KiB, the same as the daemon accepts in one request.
pub const DEFAULT_MAX_IMPORT_BYTES: usize = 256 * 1024;

/// Reads files from other people.
#[derive(Debug, Clone, Copy)]
pub struct ProfileImportInspector {
    max_bytes: usize,
}

impl Default for ProfileImportInspector {
    fn default() -> Self {
        Self::with_max_bytes(DEFAULT_MAX_IMPORT_BYTES)
    }
}

impl ProfileImportInspector {
    pub fn with_max_bytes(max_bytes: usize) -> Self {
        Self { max_bytes }
    }

    /// Nothing is imported yet: the result only offers the report until the user has decided.
    pub fn inspect(&self, raw: &str) -> Result<PendingImport, ImportError> {
        let mut profiles = read_profiles(raw, self.max_bytes)?;
        let mut report = ImportReviewReport {
            profile_names: profiles.iter().map(|p| plain(&p.name)).collect(),
            safe_everyday_count: 0,
            requires_consent_items: Vec::new(),
            ignored_items: Vec::new(),
        };
        let mut risky = HashSet::new();
        for (page, profile) in profiles.iter_mut().enumerate() {
            if !Light::all_exist(&profile.lights) {
                profile.lights.clear();
            }
            let mut used = HashSet::new();
            for mut binding in std::mem::take(&mut profile.bindings) {
                // It names a file of the computer that the profile comes from.
                binding.picture = None;
                binding.moved_picture = None;
                let place = Place {
                    profile_name: report.profile_names[page].clone(),
                    position: position(&binding),
                    label: plain(&binding.label),
                };
                let reason = if !control_exists(&binding) {
                    Some(IgnoredReason::UnknownControl)
                } else if !used.insert((
                    binding.model.clone(),
                    binding.control_index,
                    binding.gesture,
                )) {
                    Some(IgnoredReason::DuplicateControl)
                } else {
                    None
                };
                if let Some(reason) = reason {
                    report.ignored_items.push(IgnoredItem { place, reason });
                    continue;
                }
                let binding = normalized(binding)?;
                let risks = assess(&binding.action);
                if risks.is_empty() {
                    report.safe_everyday_count += 1;
                } else {
                    let id = report.requires_consent_items.len();
                    risky.insert((page, profile.bindings.len()));
                    report
                        .requires_consent_items
                        .push(ConsentItem { id, place, risks });
                }
                profile.bindings.push(binding);
            }
        }
        Ok(PendingImport {
            profiles,
            risky,
            report,
        })
    }
}

/// Clears both consent flags, because the risk is worked out from the actions, and keeps only
/// the fields of a known plugin action that the review shows.
fn normalized(mut binding: Binding) -> Result<Binding, ImportError> {
    binding.awaiting_import_consent = false;
    map_actions(&mut binding.action, |action| {
        let known = IntegrationAction::from_action_kind(action);
        let known = known.ok().and_then(|known| known.to_action_kind().ok());
        Ok::<ActionKind, MacroError>(known.unwrap_or_else(|| action.clone()))
    })
    .map_err(|_| ImportError::InvalidStructure)?;
    if let BindingAction::Sequence(sequence) = &mut binding.action {
        sequence.grant_import_consent();
    }
    Ok(binding)
}

/// Where a key is. All text is made safe for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Place {
    pub profile_name: String,
    pub position: LocalizedText,
    pub label: String,
}

/// One key that does something outside everyday control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConsentItem {
    /// For [`ConsentDecision::ApproveItems`]. Valid for this review only.
    pub id: usize,
    #[serde(flatten)]
    pub place: Place,
    /// At least one. A sequence lists each risky step.
    pub risks: Vec<RiskyAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IgnoredReason {
    /// No supported module has this control.
    UnknownControl,
    /// The page has another action for the same control. The first one counts.
    DuplicateControl,
}

/// One key that cannot be used here and is left out whatever the user decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IgnoredItem {
    #[serde(flatten)]
    pub place: Place,
    pub reason: IgnoredReason,
}

/// What to show the user, once, before an import. Can be sent to the interface as JSON.
///
/// Holds text from the file, so show it, but do not log it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportReviewReport {
    pub profile_names: Vec<String>,
    /// Keys that only do everyday things: media, volume, hotkeys, pages, brightness, web.
    pub safe_everyday_count: usize,
    pub requires_consent_items: Vec<ConsentItem>,
    pub ignored_items: Vec<IgnoredItem>,
}

impl ImportReviewReport {
    /// False when there is nothing to ask. [`ConsentDecision::SafeOnly`] then keeps every key.
    pub fn needs_decision(&self) -> bool {
        !self.requires_consent_items.is_empty()
    }

    /// The whole review as plain text, one line for each key or risky step.
    pub fn summary(&self) -> LocalizedText {
        let safe = self.safe_everyday_count;
        let risky = self.requires_consent_items.len();
        let mut zh_tw = vec![format!("{safe} 個按鍵：安全、可直接使用。")];
        let mut en = vec![format!("{safe} keys: safe, ready to use.")];
        if risky > 0 {
            zh_tw.push(format!(
                "{risky} 個按鍵需要您同意，因為會啟動程式或操作其他軟體："
            ));
            en.push(format!(
                "{risky} keys need your consent, because they start programs or control other \
                 software:"
            ));
        }
        for item in &self.requires_consent_items {
            for risk in &item.risks {
                let (step_zh, step_en) = risk.step.map_or_else(Default::default, |step| {
                    (format!("（第 {step} 步）"), format!(" (step {step})"))
                });
                let (mut target_zh, mut target_en) = (String::new(), String::new());
                if !risk.target.is_empty() {
                    target_zh = format!("：{}", risk.target);
                    target_en = format!(": {}", risk.target);
                }
                zh_tw.push(format!(
                    "- {}{step_zh}：{}{target_zh}",
                    item.place.line().zh_tw,
                    risk.action.zh_tw
                ));
                en.push(format!(
                    "- {}{step_en}: {}{target_en}",
                    item.place.line().en,
                    risk.action.en
                ));
            }
        }
        if !self.ignored_items.is_empty() {
            let ignored = self.ignored_items.len();
            zh_tw.push(format!("{ignored} 個按鍵無法使用，不會匯入："));
            en.push(format!("{ignored} keys cannot be used and are left out:"));
        }
        for item in &self.ignored_items {
            let (reason_zh, reason_en) = match item.reason {
                IgnoredReason::UnknownControl => ("沒有這個按鍵", "there is no such control"),
                IgnoredReason::DuplicateControl => ("同一個按鍵重複設定", "set more than once"),
            };
            zh_tw.push(format!("- {}：{reason_zh}", item.place.line().zh_tw));
            en.push(format!("- {}: {reason_en}", item.place.line().en));
        }
        LocalizedText::new(zh_tw.join("\n"), en.join("\n"))
    }
}

impl Place {
    fn line(&self) -> LocalizedText {
        let Self {
            profile_name,
            position,
            label,
        } = self;
        let (mut label_zh, mut label_en) = (String::new(), String::new());
        if !label.is_empty() {
            label_zh = format!("「{label}」");
            label_en = format!(" \"{label}\"");
        }
        LocalizedText::new(
            format!("設定頁「{profile_name}」{}{label_zh}", position.zh_tw),
            format!("Page \"{profile_name}\", {}{label_en}", position.en),
        )
    }
}

/// The user's answer. There is no default, so that nothing is approved by accident.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConsentDecision {
    ApproveAll,
    /// Leaves out every key in `requires_consent_items`.
    SafeOnly,
    /// Leaves out the keys whose [`ConsentItem::id`] is not listed. A key with several risky
    /// steps comes in whole or not at all.
    ApproveItems {
        ids: BTreeSet<usize>,
    },
}

/// A file that was read but not decided on.
///
/// Keep this value between asking and [`Self::finish`]. Reading the file again and applying
/// an earlier answer could approve something that the user has not seen.
#[derive(Debug)]
pub struct PendingImport {
    profiles: Vec<Profile>,
    /// Page and key of each consent item.
    risky: HashSet<(usize, usize)>,
    report: ImportReviewReport,
}

impl PendingImport {
    pub fn report(&self) -> &ImportReviewReport {
        &self.report
    }

    pub fn finish(self, decision: &ConsentDecision) -> Result<ApprovedImport, ImportError> {
        let count = self.report.requires_consent_items.len();
        let approves = |id: usize| match decision {
            ConsentDecision::ApproveAll => true,
            ConsentDecision::SafeOnly => false,
            ConsentDecision::ApproveItems { ids } => ids.contains(&id),
        };
        if let ConsentDecision::ApproveItems { ids } = decision {
            if let Some(unknown) = ids.iter().find(|id| **id >= count) {
                return Err(ImportError::UnknownItem(*unknown));
            }
        }
        // Items were numbered in the same order as the keys are visited here.
        let mut next_id = 0;
        let mut skipped_count = 0;
        let mut profiles = self.profiles;
        for (page, profile) in profiles.iter_mut().enumerate() {
            let mut key = 0;
            profile.bindings.retain(|_| {
                let keep = if self.risky.contains(&(page, key)) {
                    next_id += 1;
                    approves(next_id - 1)
                } else {
                    true
                };
                key += 1;
                skipped_count += usize::from(!keep);
                keep
            });
        }
        Ok(ApprovedImport {
            profiles,
            skipped_count,
        })
    }
}

/// Profiles that the user has agreed to. Every key in them may run.
#[derive(Debug, Clone, PartialEq)]
pub struct ApprovedImport {
    pub(crate) profiles: Vec<Profile>,
    skipped_count: usize,
}

impl ApprovedImport {
    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    /// Risky keys that the user left out.
    pub fn skipped_count(&self) -> usize {
        self.skipped_count
    }
}
