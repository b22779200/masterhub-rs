//! What the keys and knobs did last, so that the page can show it. Kept in memory only.
use hub_actions::{ActionBackend, ActionError, ActionOutcome};
use hub_flow::{FlowDispatcher, FlowError};
use hub_modules::{ControlEvent, ControlId};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const KEEP: usize = 12;
/// A knob that is being turned is one entry.
const SAME_GESTURE: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub(crate) struct Log {
    number: u64,
    entries: VecDeque<Entry>,
}
struct Entry {
    number: u64,
    at: Instant,
    control: ControlId,
    kind: &'static str,
    value: i16,
    label: Option<String>,
    text: String,
    ok: bool,
}
pub(crate) type Activity = Arc<Mutex<Log>>;

/// Lets the dispatcher handle an event and remembers what came of it.
pub(crate) fn handle<B: ActionBackend>(
    dispatcher: &mut FlowDispatcher<B>,
    event: &ControlEvent,
    activity: &Activity,
) -> Result<Option<ActionOutcome>, FlowError> {
    let (control, kind, value) = match event {
        ControlEvent::KeyPress(c) | ControlEvent::EncoderPress(c) => (c, "press", 0),
        ControlEvent::EncoderRotate { control, delta }
        | ControlEvent::RollerMove { control, delta } => (control, "turn", i16::from(*delta)),
        ControlEvent::FaderMove { control, percent } => (control, "slide", i16::from(*percent)),
        _ => return dispatcher.handle_event(event),
    };
    // Before it runs, because it can change to another page of keys.
    let bindings = dispatcher.active_profile().map(|p| &p.bindings);
    let binding = bindings
        .into_iter()
        .flatten()
        .find(|b| b.model == control.model && b.control_index == control.index);
    let label = binding.map(|b| b.label.clone());
    let result = dispatcher.handle_event(event);
    let (text, ok) = match &result {
        Ok(Some(outcome)) => (outcome.summary.clone(), outcome.executed),
        Ok(None) if label.is_none() => ("這顆還沒設定".into(), true),
        Ok(None) => ("目前不執行動作".into(), false),
        Err(FlowError::Action(ActionError::ConsentRequired(_))) => {
            ("匯入的設定還沒允許，沒有執行".into(), false)
        }
        // Only texts that are meant for people; the others can name parts of the system.
        Err(FlowError::Action(ActionError::ExecutionFailed(text))) if !text.is_ascii() => {
            (text.clone(), false)
        }
        Err(_) => ("沒有成功".into(), false),
    };
    let mut log = activity.lock().unwrap_or_else(PoisonError::into_inner);
    log.number += 1;
    let entry = Entry {
        number: log.number,
        at: Instant::now(),
        control: control.clone(),
        kind,
        value,
        label,
        text,
        ok,
    };
    let entries = &mut log.entries;
    if entries.front().is_some_and(|last| {
        kind != "press"
            && last.kind == kind
            && last.control == entry.control
            && last.at.elapsed() < SAME_GESTURE
    }) {
        entries.pop_front();
    }
    entries.push_front(entry);
    entries.truncate(KEEP);
    result
}

/// The newest first.
pub(crate) fn describe(activity: &Activity) -> Value {
    let log = activity.lock().unwrap_or_else(PoisonError::into_inner);
    log.entries
        .iter()
        .map(|e| {
            json!({"number": e.number, "model": e.control.model.as_code(),
                "control_index": e.control.index, "kind": e.kind, "value": e.value,
                "label": e.label, "text": e.text, "ok": e.ok,
                "ago_ms": e.at.elapsed().as_millis() as u64})
        })
        .collect()
}
