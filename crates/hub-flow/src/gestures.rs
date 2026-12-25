//! Long-press and double-press detector with zero added latency when unused.
//!
//! If a control has neither `LongPress` nor `DoublePress` bound, presses pass through immediately.

use crate::Gesture;
use hub_modules::ControlId;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const LONG_PRESS_DURATION: Duration = Duration::from_millis(500);
pub const DOUBLE_PRESS_WINDOW: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetectedPress {
    /// Normal single press (with `None` for keys or `Some(Gesture::Press)` for knobs).
    Single(ControlId),
    Long(ControlId),
    Double(ControlId),
}

#[derive(Debug, Clone)]
enum KeyState {
    /// Currently held down waiting to see if it reaches `LONG_PRESS_DURATION`.
    Holding {
        since: Instant,
        has_long: bool,
        has_double: bool,
    },
    /// Already triggered `LongPress`; waiting for physical release to reset.
    LongFired,
    /// Released once quickly; waiting `DOUBLE_PRESS_WINDOW` for a second press.
    AwaitingDouble { released_at: Instant },
}

#[derive(Debug, Default)]
pub struct GestureDetector {
    states: HashMap<ControlId, KeyState>,
}

impl GestureDetector {
    /// Handles a physical press down. Returns an immediate `DetectedPress` when no delay is needed
    /// (no long/double configured, or the second tap of a double press).
    pub fn on_press(
        &mut self,
        control: ControlId,
        has_long: bool,
        has_double: bool,
        now: Instant,
    ) -> Option<DetectedPress> {
        if !has_long && !has_double {
            self.states.remove(&control);
            return Some(DetectedPress::Single(control));
        }
        self.on_press_to_turn(control, has_long, has_double, now)
    }

    /// The same for a knob that does something else when it is turned while held: a press counts
    /// only once it is let go.
    pub fn on_press_to_turn(
        &mut self,
        control: ControlId,
        has_long: bool,
        has_double: bool,
        now: Instant,
    ) -> Option<DetectedPress> {
        if let Some(KeyState::AwaitingDouble { released_at }) = self.states.get(&control) {
            if now.saturating_duration_since(*released_at) <= DOUBLE_PRESS_WINDOW {
                self.states.remove(&control);
                return Some(DetectedPress::Double(control));
            }
        }

        self.states.insert(
            control,
            KeyState::Holding {
                since: now,
                has_long,
                has_double,
            },
        );
        None
    }

    /// Handles a physical release. Fires `Single` immediately if `DoublePress` is not configured.
    pub fn on_release(&mut self, control: &ControlId, now: Instant) -> Option<DetectedPress> {
        let state = self.states.remove(control)?;
        match state {
            KeyState::LongFired => None,
            KeyState::Holding { has_double, .. } => {
                if has_double {
                    self.states.insert(
                        control.clone(),
                        KeyState::AwaitingDouble { released_at: now },
                    );
                    None
                } else {
                    Some(DetectedPress::Single(control.clone()))
                }
            }
            KeyState::AwaitingDouble { .. } => None,
        }
    }

    /// Advances timers and returns any `Long` or timed-out `Single` presses ready at `now`.
    pub fn tick(&mut self, now: Instant) -> Vec<DetectedPress> {
        let mut ready = Vec::new();
        let mut expired = Vec::new();
        for (control, state) in &mut self.states {
            match state {
                KeyState::Holding {
                    since,
                    has_long: true,
                    ..
                } if now.saturating_duration_since(*since) >= LONG_PRESS_DURATION => {
                    *state = KeyState::LongFired;
                    ready.push(DetectedPress::Long(control.clone()));
                }
                KeyState::AwaitingDouble { released_at }
                    if now.saturating_duration_since(*released_at) >= DOUBLE_PRESS_WINDOW =>
                {
                    expired.push(control.clone());
                    ready.push(DetectedPress::Single(control.clone()));
                }
                _ => {}
            }
        }
        for id in expired {
            self.states.remove(&id);
        }
        ready
    }

    /// Whether this control is held down and that still means something.
    pub fn is_held(&self, control: &ControlId) -> bool {
        matches!(
            self.states.get(control),
            Some(KeyState::Holding { .. } | KeyState::LongFired)
        )
    }

    /// It was turned while it was held, so that letting it go is no press any more.
    pub fn on_turn(&mut self, control: &ControlId) {
        if let Some(state) = self.states.get_mut(control) {
            *state = KeyState::LongFired;
        }
    }

    pub fn on_device_disconnected(&mut self, device_id: &str) {
        self.states.retain(|cid, _| cid.device_id != device_id);
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }

    /// Helper converting a `DetectedPress` into its target `Gesture` for `FlowDispatcher`.
    pub fn gesture_for(press: &DetectedPress) -> Option<Gesture> {
        match press {
            DetectedPress::Single(_) => None,
            DetectedPress::Long(_) => Some(Gesture::LongPress),
            DetectedPress::Double(_) => Some(Gesture::DoublePress),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_hal::ModuleModel;

    fn key(index: u8) -> ControlId {
        ControlId {
            device_id: "sim-m4315-0".into(),
            model: ModuleModel::M4315,
            index,
        }
    }

    #[test]
    fn plain_key_fires_immediately_with_zero_delay() {
        let mut det = GestureDetector::default();
        let t0 = Instant::now();
        assert_eq!(
            det.on_press(key(0), false, false, t0),
            Some(DetectedPress::Single(key(0)))
        );
        assert!(det.tick(t0 + Duration::from_secs(1)).is_empty());
    }

    #[test]
    fn long_press_and_double_press_distinguish_cleanly() {
        let mut det = GestureDetector::default();
        let t0 = Instant::now();

        // Short single press when only long-press is configured fires immediately on release.
        assert_eq!(det.on_press(key(1), true, false, t0), None);
        assert_eq!(
            det.on_release(&key(1), t0 + Duration::from_millis(120)),
            Some(DetectedPress::Single(key(1)))
        );

        // Holding >= 500ms fires LongPress on tick, and subsequent release does not double-fire.
        assert_eq!(det.on_press(key(1), true, true, t0), None);
        assert_eq!(
            det.tick(t0 + LONG_PRESS_DURATION),
            vec![DetectedPress::Long(key(1))]
        );
        assert_eq!(
            det.on_release(&key(1), t0 + Duration::from_millis(650)),
            None
        );

        // Two quick presses within 300ms fire DoublePress immediately on second down.
        let t1 = t0 + Duration::from_secs(2);
        assert_eq!(det.on_press(key(2), true, true, t1), None);
        assert_eq!(
            det.on_release(&key(2), t1 + Duration::from_millis(80)),
            None
        );
        assert_eq!(
            det.on_press(key(2), true, true, t1 + Duration::from_millis(200)),
            Some(DetectedPress::Double(key(2)))
        );

        // Single quick tap with double-press configured fires Single after 300ms window expires.
        let t2 = t1 + Duration::from_secs(1);
        assert_eq!(det.on_press(key(2), false, true, t2), None);
        assert_eq!(
            det.on_release(&key(2), t2 + Duration::from_millis(50)),
            None
        );
        assert!(det.tick(t2 + Duration::from_millis(250)).is_empty());
        assert_eq!(
            det.tick(t2 + Duration::from_millis(360)),
            vec![DetectedPress::Single(key(2))]
        );
    }
}
