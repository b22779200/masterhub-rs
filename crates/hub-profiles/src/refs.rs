//! Keys that switch pages name the page by id. When an id changes, they have to follow.

use hub_actions::ActionKind;
use hub_flow::{BindingAction, Profile};
use hub_macros::{ActionSequence, MacroError, SequenceStep};
use std::collections::HashMap;

/// Runs `change` on every single action and every action in a sequence.
pub(crate) fn map_actions<E: From<MacroError>>(
    action: &mut BindingAction,
    mut change: impl FnMut(&ActionKind) -> Result<ActionKind, E>,
) -> Result<(), E> {
    match action {
        BindingAction::Single(ActionKind::Alternate { first, second }) => {
            **first = change(first)?;
            **second = change(second)?;
        }
        BindingAction::Single(single) => *single = change(single)?,
        BindingAction::Sequence(sequence) => {
            let awaiting = sequence.awaiting_import_consent();
            let steps = sequence
                .steps()
                .iter()
                .map(|step| {
                    Ok(match step {
                        SequenceStep::Action(action) => SequenceStep::Action(change(action)?),
                        other => other.clone(),
                    })
                })
                .collect::<Result<_, E>>()?;
            let mut changed =
                ActionSequence::new(sequence.name(), steps)?.repeated(sequence.repeat())?;
            if awaiting {
                // The only way to set the flag is an import, which works it out again.
                changed = ActionSequence::import_json(&changed.to_json()?)?;
            }
            *sequence = changed;
        }
    }
    Ok(())
}

/// Points `SwitchProfile` actions and further pages to the new ids. Ids that are not in the map stay.
pub(crate) fn follow_ids(
    profile: &mut Profile,
    new_ids: &HashMap<String, String>,
) -> Result<(), MacroError> {
    if let Some(new) = profile.page_of.as_ref().and_then(|id| new_ids.get(id)) {
        profile.page_of = Some(new.clone());
    }
    for binding in &mut profile.bindings {
        map_actions(&mut binding.action, |action| {
            Ok::<_, MacroError>(match action {
                ActionKind::SwitchProfile { profile_id } => ActionKind::SwitchProfile {
                    profile_id: new_ids.get(profile_id).unwrap_or(profile_id).clone(),
                },
                other => other.clone(),
            })
        })?;
    }
    Ok(())
}
