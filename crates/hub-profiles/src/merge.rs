//! Adds approved profiles to the user's configuration.

use crate::refs::follow_ids;
use crate::{ApprovedImport, ImportError};
use hub_flow::{AppConfig, Profile};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What to do when the user already has a page with the same id or name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    /// Adds the imported page under a new name that ends in `(匯入)`. The user's own pages are
    /// never changed.
    RenameOnConflict,
    /// Puts the imported page in the place of the user's page. A page with the same id is
    /// replaced first, otherwise one with the same name, which keeps its id. Pages without a
    /// conflict are added.
    ReplaceExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeResult {
    Added,
    AddedUnderNewName,
    Replaced,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MergedProfile {
    pub id: String,
    pub name: String,
    pub result: MergeResult,
}

/// A new configuration to show or save. The one passed in is unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeOutcome {
    /// `revision` and `active_profile_id` are as before; the store counts revisions.
    pub config: AppConfig,
    /// One entry for each imported page, in the order of the file.
    pub profiles: Vec<MergedProfile>,
}

impl ApprovedImport {
    pub fn merge_into(
        self,
        config: &AppConfig,
        policy: ConflictPolicy,
    ) -> Result<MergeOutcome, ImportError> {
        let mut config = config.clone();
        let mut imported = self.profiles;
        let replaced = match policy {
            ConflictPolicy::RenameOnConflict => vec![None; imported.len()],
            ConflictPolicy::ReplaceExisting => pages_to_replace(&imported, &config.profiles),
        };

        // Decide every id first, because a key can switch to a page further down.
        let mut new_ids = HashMap::new();
        let mut merged = Vec::new();
        let mut taken: Vec<(String, String)> = config
            .profiles
            .iter()
            .map(|page| (page.id.clone(), page.name.clone()))
            .collect();
        for (page, slot) in imported.iter_mut().zip(&replaced) {
            let old_id = page.id.clone();
            let result = if let Some(index) = slot {
                page.id.clone_from(&config.profiles[*index].id);
                MergeResult::Replaced
            } else if rename_if_taken(page, &taken) {
                MergeResult::AddedUnderNewName
            } else {
                MergeResult::Added
            };
            taken.push((page.id.clone(), page.name.clone()));
            merged.push(MergedProfile {
                id: page.id.clone(),
                name: page.name.clone(),
                result,
            });
            new_ids.insert(old_id, page.id.clone());
        }
        for (mut page, slot) in imported.into_iter().zip(replaced) {
            follow_ids(&mut page, &new_ids).map_err(|_| ImportError::InvalidStructure)?;
            match slot {
                Some(index) => config.profiles[index] = page,
                None => config.profiles.push(page),
            }
        }
        // A further page whose first one did not come along stands for itself.
        let ids: Vec<_> = config.profiles.iter().map(|page| page.id.clone()).collect();
        for page in &mut config.profiles {
            if page
                .page_of
                .as_ref()
                .is_some_and(|first| !ids.contains(first))
            {
                page.page_of = None;
            }
        }
        Ok(MergeOutcome {
            config,
            profiles: merged,
        })
    }
}

/// For each imported page the index of the user's page that it replaces, each at most once.
fn pages_to_replace(imported: &[Profile], existing: &[Profile]) -> Vec<Option<usize>> {
    let mut slots: Vec<Option<usize>> = imported
        .iter()
        .map(|page| existing.iter().position(|own| own.id == page.id))
        .collect();
    for index in 0..imported.len() {
        if slots[index].is_none() {
            slots[index] = existing.iter().enumerate().position(|(own_index, own)| {
                same_name(&own.name, &imported[index].name) && !slots.contains(&Some(own_index))
            });
        }
    }
    slots
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Returns whether the page got a new name.
fn rename_if_taken(page: &mut Profile, taken: &[(String, String)]) -> bool {
    let id_taken = |id: &str| taken.iter().any(|(other, _)| other == id);
    let name_taken = |name: &str| taken.iter().any(|(_, other)| same_name(other, name));
    let id_conflict = id_taken(&page.id);
    if !id_conflict && !name_taken(&page.name) {
        return false;
    }
    if id_conflict {
        page.id = first_free(
            &page.id,
            "-imported",
            |n| format!("-imported-{n}"),
            id_taken,
        );
    }
    page.name = first_free(
        page.name.trim(),
        hub_lang::tr(" (匯入)"),
        |n| hub_lang::fill(" (匯入 {0})", &[&n]),
        name_taken,
    );
    true
}

fn first_free(
    base: &str,
    first: &str,
    numbered: impl Fn(usize) -> String,
    is_taken: impl Fn(&str) -> bool,
) -> String {
    std::iter::once(first.to_string())
        .chain((2..).map(numbered))
        .map(|suffix| format!("{base}{suffix}"))
        .find(|candidate| !is_taken(candidate))
        .expect("there are more numbers than profiles")
}
