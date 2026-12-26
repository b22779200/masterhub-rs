//! What the keys and knobs did last, so that the page can show it. Kept in memory only.
use hub_actions::{ActionBackend, ActionError, ActionOutcome};
use hub_flow::{FlowDispatcher, FlowError, Gesture};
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
    /// Hears of every movement first. Returns whether that is all that comes of it.
    pub(crate) first: Option<First>,
    /// Hears what came of it: the level in percent, if it changed one, and whether it failed.
    pub(crate) after: Option<After>,
}
pub(crate) type After = Box<dyn Fn(&ControlId, Option<u8>, bool) + Send>;
pub(crate) type First = Box<dyn Fn(&ControlId, Option<Gesture>) -> bool + Send>;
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
    let run = |dispatcher: &mut FlowDispatcher<B>| dispatcher.handle_event(event);
    let gesture = Gesture::of(event);
    remember(dispatcher, control, gesture, (kind, value), activity, run)
}

/// The same for a movement that is only known after some time, such as a long press.
pub(crate) fn handle_gesture<B: ActionBackend>(
    dispatcher: &mut FlowDispatcher<B>,
    control: &ControlId,
    gesture: Gesture,
    activity: &Activity,
) -> Result<Option<ActionOutcome>, FlowError> {
    let kind = match gesture {
        Gesture::LongPress => "long_press",
        Gesture::DoublePress => "double_press",
        Gesture::HoldIncrease | Gesture::HoldDecrease => "hold_turn",
        _ => "press",
    };
    let run = |dispatcher: &mut FlowDispatcher<B>| dispatcher.handle_gesture(control, gesture);
    let gesture = Some(gesture);
    let value = i16::from(gesture == Some(Gesture::HoldIncrease));
    remember(dispatcher, control, gesture, (kind, value), activity, run)
}

fn remember<B: ActionBackend>(
    dispatcher: &mut FlowDispatcher<B>,
    control: &ControlId,
    gesture: Option<Gesture>,
    (kind, value): (&'static str, i16),
    activity: &Activity,
    run: impl FnOnce(&mut FlowDispatcher<B>) -> Result<Option<ActionOutcome>, FlowError>,
) -> Result<Option<ActionOutcome>, FlowError> {
    let taken = {
        let log = activity.lock().unwrap_or_else(PoisonError::into_inner);
        (log.first.as_ref()).is_some_and(|first| first(control, gesture))
    };
    // Before it runs, because it can change to another page of keys.
    let page = dispatcher.active_profile();
    let label = page.and_then(|p| p.binding_for(control, gesture).map(|b| b.label.clone()));
    let result = if taken { Ok(None) } else { run(dispatcher) };
    // What the user stopped, or what does nothing for now, is no failure.
    let failed = match &result {
        Ok(Some(outcome)) => !outcome.executed && !dispatcher.was_stopped(),
        Ok(None) => false,
        Err(_) => true,
    };
    let (text, ok) = match &result {
        _ if taken => (
            hub_lang::tr("回到按鍵圖示了，再按一次才會執行").into(),
            true,
        ),
        Ok(Some(outcome)) => (outcome.summary.clone(), outcome.executed),
        Ok(None) if label.is_none() => (hub_lang::tr("這顆還沒設定").into(), true),
        Ok(None) => (hub_lang::tr("目前不執行動作").into(), false),
        Err(FlowError::Action(ActionError::ConsentRequired(_))) => {
            (hub_lang::tr("匯入的設定還沒允許，沒有執行").into(), false)
        }
        // Only texts that are meant for people; the others can name parts of the system.
        Err(FlowError::Action(ActionError::Told(text))) => (text.clone(), false),
        Err(_) => (hub_lang::tr("沒有成功").into(), false),
    };
    let mut log = activity.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(after) = &log.after {
        after(control, level_in(&text), failed);
    }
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
        matches!(kind, "turn" | "slide" | "hold_turn")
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

/// What an action tells about a volume or brightness ends with the level it has now.
fn level_in(text: &str) -> Option<u8> {
    let number = text.strip_suffix('%')?.rsplit(' ').next()?;
    number.parse().ok().filter(|level| *level <= 100)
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

#[cfg(test)]
mod tests {
    #[test]
    fn the_level_is_the_number_at_the_end() {
        let level = super::level_in;
        assert_eq!(level("電腦音量 45%"), Some(45));
        assert_eq!(level("「100% 喇叭」音量 7%"), Some(7));
        assert_eq!(level("電腦靜音了"), None);
        assert_eq!(level("音量 400%"), None);
    }
}
