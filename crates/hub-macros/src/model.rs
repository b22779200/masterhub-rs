//! Validated data model. Limits hold after every edit and after every JSON load.

use crate::export::sanitize_action;
use crate::MacroError;
use hub_actions::{ActionKind, ActionSafetyClass};
use serde::{Deserialize, Serialize};

/// Longest single delay: 1 minute.
pub const MAX_DELAY_MS: u64 = 60_000;
/// Most steps in one recorded macro.
pub const MAX_STEPS: usize = 256;
/// Most steps in one sequence: room for a delay before every recorded step.
pub const MAX_SEQUENCE_STEPS: usize = MAX_STEPS * 2;
/// Longest total of all delays: 5 minutes.
pub const MAX_TOTAL_DELAY_MS: u64 = 300_000;
pub const MACRO_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SequenceStep {
    Action(ActionKind),
    DelayMs(u64),
}

/// Flat Multi-Action: one key press runs `steps` in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SequenceData")]
pub struct ActionSequence {
    name: String,
    steps: Vec<SequenceStep>,
    /// Same meaning as `hub_flow::Binding::awaiting_import_consent`.
    awaiting_import_consent: bool,
}

#[derive(Deserialize)]
struct SequenceData {
    name: String,
    steps: Vec<SequenceStep>,
    #[serde(default)]
    awaiting_import_consent: bool,
}

impl TryFrom<SequenceData> for ActionSequence {
    type Error = MacroError;

    fn try_from(data: SequenceData) -> Result<Self, MacroError> {
        let mut sequence = Self::new(data.name, data.steps)?;
        sequence.awaiting_import_consent = data.awaiting_import_consent;
        Ok(sequence)
    }
}

impl ActionSequence {
    pub fn new(name: impl Into<String>, steps: Vec<SequenceStep>) -> Result<Self, MacroError> {
        let delays = steps.iter().map(|step| match step {
            SequenceStep::DelayMs(ms) => *ms,
            SequenceStep::Action(_) => 0,
        });
        check_limits(delays, MAX_SEQUENCE_STEPS)?;
        Ok(Self {
            name: name.into(),
            steps,
            awaiting_import_consent: false,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn steps(&self) -> &[SequenceStep] {
        &self.steps
    }

    /// The strictest class of any contained action.
    pub fn safety_class(&self) -> ActionSafetyClass {
        strictest(self.steps.iter().filter_map(|step| match step {
            SequenceStep::Action(action) => Some(action),
            SequenceStep::DelayMs(_) => None,
        }))
    }

    pub fn awaiting_import_consent(&self) -> bool {
        self.awaiting_import_consent
    }

    /// Call once the user has agreed to run an imported sequence.
    pub fn grant_import_consent(&mut self) {
        self.awaiting_import_consent = false;
    }

    pub fn to_json(&self) -> Result<String, MacroError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Loads the user's own saved sequence.
    pub fn from_json(json: &str) -> Result<Self, MacroError> {
        Ok(serde_json::from_str(json)?)
    }

    /// Loads a sequence shared by someone else. The consent flag is worked out from the
    /// actions, so a shared file cannot clear it.
    pub fn import_json(json: &str) -> Result<Self, MacroError> {
        let mut sequence = Self::from_json(json)?;
        sequence.awaiting_import_consent = needs_consent(sequence.safety_class());
        Ok(sequence)
    }

    /// Copy safe for sharing: local user names are removed from every path.
    pub fn sanitized_for_export(&self) -> Result<Self, MacroError> {
        let steps = self
            .steps
            .iter()
            .map(|step| {
                Ok(match step {
                    SequenceStep::Action(action) => SequenceStep::Action(sanitize_action(action)?),
                    SequenceStep::DelayMs(ms) => SequenceStep::DelayMs(*ms),
                })
            })
            .collect::<Result<_, MacroError>>()?;
        Ok(Self {
            name: crate::scrub_user_paths(&self.name),
            steps,
            awaiting_import_consent: needs_consent(self.safety_class()),
        })
    }
}

/// One recorded action and how long to wait before running it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroStep {
    #[serde(default)]
    pub delay_before_ms: u64,
    pub action: ActionKind,
}

/// Editable macro recording, saved as JSON.
///
/// Steps are whole actions (a hotkey is one chord), because `ActionBackend` has no separate
/// key-down and key-up calls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "MacroData")]
pub struct RecordedMacro {
    schema_version: u32,
    name: String,
    steps: Vec<MacroStep>,
    awaiting_import_consent: bool,
}

#[derive(Deserialize)]
struct MacroData {
    schema_version: u32,
    name: String,
    steps: Vec<MacroStep>,
    #[serde(default)]
    awaiting_import_consent: bool,
}

impl TryFrom<MacroData> for RecordedMacro {
    type Error = MacroError;

    fn try_from(data: MacroData) -> Result<Self, MacroError> {
        if data.schema_version != MACRO_SCHEMA_VERSION {
            return Err(MacroError::UnsupportedSchema(data.schema_version));
        }
        let delays = data.steps.iter().map(|step| step.delay_before_ms);
        check_limits(delays, MAX_STEPS)?;
        Ok(Self {
            schema_version: data.schema_version,
            name: data.name,
            steps: data.steps,
            awaiting_import_consent: data.awaiting_import_consent,
        })
    }
}

impl RecordedMacro {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            schema_version: MACRO_SCHEMA_VERSION,
            name: name.into(),
            steps: Vec::new(),
            awaiting_import_consent: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn steps(&self) -> &[MacroStep] {
        &self.steps
    }

    pub fn total_delay_ms(&self) -> u64 {
        self.steps.iter().map(|step| step.delay_before_ms).sum()
    }

    /// Appends a recorded action. On error the macro is unchanged.
    pub fn push(&mut self, delay_before_ms: u64, action: ActionKind) -> Result<(), MacroError> {
        let delays = self.steps.iter().map(|step| step.delay_before_ms);
        check_limits(delays.chain([delay_before_ms]), MAX_STEPS)?;
        self.steps.push(MacroStep {
            delay_before_ms,
            action,
        });
        Ok(())
    }

    /// Edits the delay before one step. On error the macro is unchanged.
    pub fn set_delay(&mut self, index: usize, delay_before_ms: u64) -> Result<(), MacroError> {
        if index >= self.steps.len() {
            return Err(MacroError::NoSuchStep(index));
        }
        let delays = self.steps.iter().enumerate().map(|(i, step)| {
            if i == index {
                delay_before_ms
            } else {
                step.delay_before_ms
            }
        });
        check_limits(delays, MAX_STEPS)?;
        self.steps[index].delay_before_ms = delay_before_ms;
        Ok(())
    }

    pub fn remove_step(&mut self, index: usize) -> Result<MacroStep, MacroError> {
        if index >= self.steps.len() {
            return Err(MacroError::NoSuchStep(index));
        }
        Ok(self.steps.remove(index))
    }

    pub fn safety_class(&self) -> ActionSafetyClass {
        strictest(self.steps.iter().map(|step| &step.action))
    }

    pub fn awaiting_import_consent(&self) -> bool {
        self.awaiting_import_consent
    }

    /// Call once the user has agreed to run an imported macro.
    pub fn grant_import_consent(&mut self) {
        self.awaiting_import_consent = false;
    }

    /// Converts to a playable sequence. A step with a delay becomes two sequence steps, which
    /// always fits in [`MAX_SEQUENCE_STEPS`].
    pub fn to_sequence(&self) -> ActionSequence {
        let mut steps = Vec::with_capacity(self.steps.len() * 2);
        for step in &self.steps {
            if step.delay_before_ms > 0 {
                steps.push(SequenceStep::DelayMs(step.delay_before_ms));
            }
            steps.push(SequenceStep::Action(step.action.clone()));
        }
        ActionSequence {
            name: self.name.clone(),
            steps,
            awaiting_import_consent: self.awaiting_import_consent,
        }
    }

    pub fn to_json(&self) -> Result<String, MacroError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Loads the user's own saved macro.
    pub fn from_json(json: &str) -> Result<Self, MacroError> {
        Ok(serde_json::from_str(json)?)
    }

    /// Loads a macro shared by someone else; see [`ActionSequence::import_json`].
    pub fn import_json(json: &str) -> Result<Self, MacroError> {
        let mut recorded = Self::from_json(json)?;
        recorded.awaiting_import_consent = needs_consent(recorded.safety_class());
        Ok(recorded)
    }

    /// Copy safe for sharing: local user names are removed from every path.
    pub fn sanitized_for_export(&self) -> Result<Self, MacroError> {
        let steps = self
            .steps
            .iter()
            .map(|step| {
                Ok(MacroStep {
                    delay_before_ms: step.delay_before_ms,
                    action: sanitize_action(&step.action)?,
                })
            })
            .collect::<Result<_, MacroError>>()?;
        Ok(Self {
            schema_version: self.schema_version,
            name: crate::scrub_user_paths(&self.name),
            steps,
            awaiting_import_consent: needs_consent(self.safety_class()),
        })
    }
}

fn check_limits(delays: impl Iterator<Item = u64>, max_steps: usize) -> Result<(), MacroError> {
    let mut count = 0usize;
    let mut total = 0u64;
    for (index, actual) in delays.enumerate() {
        if actual > MAX_DELAY_MS {
            return Err(MacroError::DelayTooLong {
                index,
                actual,
                max: MAX_DELAY_MS,
            });
        }
        count += 1;
        total = total.saturating_add(actual);
    }
    if count > max_steps {
        return Err(MacroError::TooManySteps {
            actual: count,
            max: max_steps,
        });
    }
    if total > MAX_TOTAL_DELAY_MS {
        return Err(MacroError::TotalDelayTooLong {
            actual: total,
            max: MAX_TOTAL_DELAY_MS,
        });
    }
    Ok(())
}

fn strictest<'a>(mut actions: impl Iterator<Item = &'a ActionKind>) -> ActionSafetyClass {
    if actions.any(|a| needs_consent(a.safety_class())) {
        ActionSafetyClass::RequiresImportConsent
    } else {
        ActionSafetyClass::EverydayDirect
    }
}

fn needs_consent(class: ActionSafetyClass) -> bool {
    class == ActionSafetyClass::RequiresImportConsent
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_actions::MediaCommand;

    fn mute() -> ActionKind {
        ActionKind::Media {
            command: MediaCommand::VolumeMute,
        }
    }

    fn launch(program: &str) -> ActionKind {
        ActionKind::LaunchApp {
            program: program.to_string(),
            args: vec![],
        }
    }

    #[test]
    fn delay_limits_are_checked_at_the_boundary() {
        assert!(ActionSequence::new("ok", vec![SequenceStep::DelayMs(MAX_DELAY_MS)]).is_ok());
        assert!(matches!(
            ActionSequence::new("long", vec![SequenceStep::DelayMs(MAX_DELAY_MS + 1)]),
            Err(MacroError::DelayTooLong { index: 0, .. })
        ));
        assert!(ActionSequence::new("ok", vec![SequenceStep::DelayMs(MAX_DELAY_MS); 5]).is_ok());
        assert!(matches!(
            ActionSequence::new("total", vec![SequenceStep::DelayMs(MAX_DELAY_MS); 6]),
            Err(MacroError::TotalDelayTooLong { .. })
        ));
        assert!(matches!(
            ActionSequence::new(
                "many",
                vec![SequenceStep::DelayMs(0); MAX_SEQUENCE_STEPS + 1]
            ),
            Err(MacroError::TooManySteps { .. })
        ));
    }

    #[test]
    fn macro_edits_are_validated_and_leave_the_macro_unchanged_on_error() {
        let mut recorded = RecordedMacro::new("demo");
        recorded.push(0, mute()).unwrap();
        recorded.push(120, mute()).unwrap();
        recorded.set_delay(1, 250).unwrap();
        assert_eq!(recorded.total_delay_ms(), 250);

        let before = recorded.clone();
        assert!(recorded.set_delay(1, MAX_DELAY_MS + 1).is_err());
        assert!(matches!(
            recorded.set_delay(2, 1),
            Err(MacroError::NoSuchStep(2))
        ));
        assert!(recorded.push(MAX_DELAY_MS + 1, mute()).is_err());
        assert!(recorded.remove_step(9).is_err());
        assert_eq!(recorded, before);

        recorded.remove_step(0).unwrap();
        assert_eq!(recorded.steps().len(), 1);
    }

    #[test]
    fn json_round_trips_and_uses_the_documented_shape() {
        let mut recorded = RecordedMacro::new("demo");
        recorded.push(120, mute()).unwrap();
        let json = recorded.to_json().unwrap();
        assert_eq!(RecordedMacro::from_json(&json).unwrap(), recorded);

        let sequence = ActionSequence::from_json(
            r#"{"name":"s","steps":[{"delay_ms":5},{"action":{"type":"set_brightness","level":3}}]}"#,
        )
        .unwrap();
        assert_eq!(
            sequence.steps(),
            [
                SequenceStep::DelayMs(5),
                SequenceStep::Action(ActionKind::SetBrightness { level: 3 }),
            ]
        );
        assert_eq!(
            ActionSequence::from_json(&sequence.to_json().unwrap()).unwrap(),
            sequence
        );
    }

    #[test]
    fn loading_json_cannot_bypass_limits_or_schema() {
        let long = format!(
            r#"{{"name":"x","steps":[{{"delay_ms":{}}}]}}"#,
            MAX_DELAY_MS + 1
        );
        assert!(ActionSequence::from_json(&long).is_err());

        let step = r#"{"delay_before_ms":60000,"action":{"type":"set_brightness","level":1}}"#;
        let steps = [step; 6].join(",");
        let json = format!(r#"{{"schema_version":1,"name":"x","steps":[{steps}]}}"#);
        assert!(RecordedMacro::from_json(&json).is_err());
        let json = r#"{"schema_version":2,"name":"x","steps":[]}"#;
        assert!(RecordedMacro::from_json(json).is_err());
    }

    #[test]
    fn a_full_length_macro_with_delays_still_converts_and_reloads() {
        let mut recorded = RecordedMacro::new("full");
        for _ in 0..MAX_STEPS {
            recorded.push(1, mute()).unwrap();
        }
        assert!(recorded.push(1, mute()).is_err());
        let sequence = recorded.to_sequence();
        let reloaded = ActionSequence::from_json(&sequence.to_json().unwrap()).unwrap();
        assert_eq!(reloaded, sequence);
    }

    #[test]
    fn imported_launch_steps_wait_for_consent_even_if_the_file_says_otherwise() {
        let mut recorded = RecordedMacro::new("tool");
        recorded.push(0, launch("tool")).unwrap();
        let json = recorded.to_json().unwrap();
        assert!(json.contains("\"awaiting_import_consent\": false"));

        let mut imported = RecordedMacro::import_json(&json).unwrap();
        assert!(imported.to_sequence().awaiting_import_consent());
        imported.grant_import_consent();
        assert!(!imported.to_sequence().awaiting_import_consent());

        let everyday = ActionSequence::new("m", vec![SequenceStep::Action(mute())]).unwrap();
        let json = everyday.to_json().unwrap();
        assert!(!ActionSequence::import_json(&json)
            .unwrap()
            .awaiting_import_consent());
    }

    #[test]
    fn export_removes_user_names_from_sequence_and_macro() {
        let action = launch("C:\\Users\\alice\\Apps\\tool.exe");
        let sequence = ActionSequence::new(
            "from C:\\Users\\alice\\x",
            vec![SequenceStep::Action(action.clone())],
        )
        .unwrap();
        let mut recorded = RecordedMacro::new("m");
        recorded.push(0, action).unwrap();

        let a = sequence.sanitized_for_export().unwrap();
        let b = recorded.sanitized_for_export().unwrap();
        for json in [a.to_json().unwrap(), b.to_json().unwrap()] {
            assert!(!json.contains("alice"), "{json}");
            assert!(json.contains("<user>"));
        }
        assert!(a.awaiting_import_consent() && b.awaiting_import_consent());
    }
}
