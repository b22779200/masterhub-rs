//! Sequence playback with immediate cancellation.

use crate::{ActionSequence, MacroError, SequenceStep};
use hub_actions::{ActionBackend, ActionError, ActionKind, InputStep, MouseButton};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    UserRequested,
    DeviceDisconnected,
}

/// Shared stop signal. Clone it to the thread that watches the device or the UI.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    shared: Arc<(Mutex<Option<CancelReason>>, Condvar)>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops the run and wakes a delay in progress. The first reason is kept.
    pub fn cancel(&self, reason: CancelReason) {
        let (state, wake) = &*self.shared;
        state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert(reason);
        wake.notify_all();
    }

    /// Whether both stop the same run.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }

    pub fn reason(&self) -> Option<CancelReason> {
        *self.shared.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for `duration`, or returns early with the reason once cancelled.
    pub fn wait(&self, duration: Duration) -> Option<CancelReason> {
        let (state, wake) = &*self.shared;
        let guard = state.lock().unwrap_or_else(PoisonError::into_inner);
        let (guard, _) = wake
            .wait_timeout_while(guard, duration, |reason| reason.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        *guard
    }
}

/// How delays pass, so tests need no real time.
pub trait Waiter {
    /// Waits `ms`; returns the milliseconds actually waited. Must return early on cancel.
    fn wait(&mut self, ms: u64, cancel: &CancelToken) -> u64;
}

#[derive(Debug, Default)]
pub struct RealTimeWaiter;

impl Waiter for RealTimeWaiter {
    fn wait(&mut self, ms: u64, cancel: &CancelToken) -> u64 {
        let start = Instant::now();
        if cancel.wait(Duration::from_millis(ms)).is_none() {
            return ms;
        }
        u64::try_from(start.elapsed().as_millis()).map_or(ms, |waited| waited.min(ms))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunStatus {
    Completed,
    Cancelled(CancelReason),
    /// The action at `step_index` failed; later steps did not run.
    Failed {
        step_index: usize,
        message: String,
        /// Whether the message is meant for people.
        told: bool,
    },
}

/// What actually ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    pub status: RunStatus,
    pub total_steps: usize,
    /// Steps finished in full. An interrupted delay or a failed action is not counted.
    pub completed_steps: usize,
    pub actions_executed: usize,
    pub waited_ms: u64,
}

/// What a sequence without any wait in it rests after every round, so that it cannot keep the
/// whole computer busy.
const ROUND_REST_MS: u64 = 10;

/// A repeated part, or the whole sequence, that is running.
struct Round {
    first: usize,
    /// 0 for until it is stopped.
    left: u32,
    waited_before: u64,
}

/// Keys and buttons that are down.
#[derive(Default)]
struct Held {
    keys: Vec<String>,
    buttons: Vec<MouseButton>,
}
impl Held {
    fn note(&mut self, input: &InputStep) {
        match input {
            InputStep::KeyDown(key) if !self.keys.contains(key) => self.keys.push(key.clone()),
            InputStep::KeyUp(key) => self.keys.retain(|held| held != key),
            InputStep::ButtonDown { button, .. } if !self.buttons.contains(button) => {
                self.buttons.push(*button);
            }
            InputStep::ButtonUp { button, .. } => self.buttons.retain(|held| held != button),
            _ => {}
        }
    }
    fn release(&mut self, backend: &mut dyn ActionBackend) {
        for button in self.buttons.drain(..) {
            let _ = backend.input(&InputStep::ButtonUp { button, at: None });
        }
        if !self.keys.is_empty() {
            self.keys.reverse();
            backend.release_held_keys(&self.keys);
            self.keys.clear();
        }
    }
}

/// Plays one sequence at a time on the calling thread, which should not be the HID thread:
/// `run` blocks for as long as the delays last.
///
/// `ActionKind::SwitchProfile` is passed to the backend like any other action. In this
/// workspace profile switching is done by `hub-flow`, so whoever connects the two must
/// handle it there.
pub struct SequenceRunner<W: Waiter = RealTimeWaiter> {
    waiter: W,
}

impl SequenceRunner {
    pub fn new() -> Self {
        Self::with_waiter(RealTimeWaiter)
    }
}

impl Default for SequenceRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl<W: Waiter> SequenceRunner<W> {
    pub fn with_waiter(waiter: W) -> Self {
        Self { waiter }
    }

    /// Runs the steps in order until done, cancelled or failed.
    ///
    /// Every hotkey is released as soon as its step ends, also when it fails. Keys and buttons
    /// that a step holds down are released at the end, however it ends, so none can stay stuck.
    ///
    /// # Errors
    /// Only [`MacroError::ConsentRequired`], before anything runs. A failing action is
    /// reported in [`RunSummary::status`].
    pub fn run(
        &mut self,
        sequence: &ActionSequence,
        backend: &mut dyn ActionBackend,
        cancel: &CancelToken,
    ) -> Result<RunSummary, MacroError> {
        if sequence.awaiting_import_consent() {
            return Err(MacroError::ConsentRequired(sequence.name().to_string()));
        }
        let mut summary = RunSummary {
            status: RunStatus::Completed,
            total_steps: sequence.steps().len(),
            completed_steps: 0,
            actions_executed: 0,
            waited_ms: 0,
        };
        let steps = sequence.steps();
        let mut held = Held::default();
        let begin = |first, left, waited_before| Round {
            first,
            left,
            waited_before,
        };
        let mut rounds = vec![begin(0, sequence.repeat(), 0)];
        let mut next = 0;
        loop {
            if let Some(reason) = cancel.reason() {
                summary.status = RunStatus::Cancelled(reason);
                break;
            }
            let step_index = next;
            let Some(step) = steps.get(step_index).or_else(|| {
                // The end of all steps is the end of a round of the whole.
                (!steps.is_empty()).then_some(&SequenceStep::RepeatEnd {})
            }) else {
                break;
            };
            next += 1;
            match step {
                SequenceStep::DelayMs(ms) => {
                    let waited = self.waiter.wait(*ms, cancel);
                    summary.waited_ms += waited;
                    if waited < *ms {
                        if let Some(reason) = cancel.reason() {
                            summary.status = RunStatus::Cancelled(reason);
                            break;
                        }
                    }
                }
                SequenceStep::Repeat(times) => rounds.push(begin(next, *times, summary.waited_ms)),
                SequenceStep::RepeatEnd {} => {
                    let Some(round) = rounds.last_mut() else {
                        break;
                    };
                    if round.left == 1 {
                        rounds.pop();
                        if step_index >= steps.len() {
                            break;
                        }
                    } else {
                        round.left = round.left.saturating_sub(1);
                        next = round.first;
                        if summary.waited_ms == round.waited_before {
                            summary.waited_ms += self.waiter.wait(ROUND_REST_MS, cancel);
                        }
                        round.waited_before = summary.waited_ms;
                    }
                }
                SequenceStep::Input(input) => {
                    held.note(input);
                    if let Err(error) = backend.input(input) {
                        summary.status = RunStatus::Failed {
                            step_index,
                            message: error.to_string(),
                            told: matches!(error, ActionError::Told(_)),
                        };
                        break;
                    }
                    summary.actions_executed += 1;
                }
                SequenceStep::Snippet(_) => {
                    summary.status = RunStatus::Failed {
                        step_index,
                        message: MacroError::NoSuchPart.to_string(),
                        told: false,
                    };
                    break;
                }
                SequenceStep::Action(action) => {
                    let result = backend.execute(action);
                    if let ActionKind::Hotkey { keys } = action {
                        backend.release_held_keys(keys);
                    }
                    if let Err(error) = result {
                        summary.status = RunStatus::Failed {
                            step_index,
                            message: error.to_string(),
                            told: matches!(error, ActionError::Told(_)),
                        };
                        break;
                    }
                    summary.actions_executed += 1;
                }
            }
            let done = (step_index + 1).min(steps.len());
            summary.completed_steps = summary.completed_steps.max(done);
        }
        held.release(backend);
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_actions::{ActionError, ActionOutcome, RecordingBackend};
    use std::thread;

    /// Records delays without sleeping; can cancel part-way through the nth delay.
    #[derive(Default)]
    struct FakeWaiter {
        delays: Vec<u64>,
        cancel_during: Option<(usize, u64, CancelReason)>,
    }

    impl Waiter for FakeWaiter {
        fn wait(&mut self, ms: u64, cancel: &CancelToken) -> u64 {
            self.delays.push(ms);
            match self.cancel_during {
                Some((nth, after_ms, reason)) if nth == self.delays.len() => {
                    cancel.cancel(reason);
                    after_ms
                }
                _ => ms,
            }
        }
    }

    fn hotkey(key: &str) -> SequenceStep {
        SequenceStep::Action(ActionKind::Hotkey {
            keys: vec!["Ctrl".to_string(), key.to_string()],
        })
    }

    fn keys(key: &str) -> Vec<String> {
        vec!["Ctrl".to_string(), key.to_string()]
    }

    fn sequence(steps: Vec<SequenceStep>) -> ActionSequence {
        ActionSequence::new("test", steps).unwrap()
    }

    /// Runs the steps with a wait that is cancelled at the nth delay.
    fn run(
        sequence: &ActionSequence,
        cancel_at: usize,
    ) -> (RunSummary, RecordingBackend, Vec<u64>) {
        let waiter = FakeWaiter {
            cancel_during: Some((cancel_at, 0, CancelReason::UserRequested)),
            ..Default::default()
        };
        let mut runner = SequenceRunner::with_waiter(waiter);
        let mut backend = RecordingBackend::default();
        let summary = runner
            .run(sequence, &mut backend, &CancelToken::new())
            .unwrap();
        (summary, backend, runner.waiter.delays)
    }

    #[test]
    fn parts_repeat_inside_each_other() {
        let steps = vec![
            SequenceStep::Repeat(2),
            hotkey("A"),
            SequenceStep::Repeat(3),
            hotkey("B"),
            SequenceStep::DelayMs(5),
            SequenceStep::RepeatEnd {},
            SequenceStep::RepeatEnd {},
            hotkey("C"),
        ];
        let (summary, backend, delays) = run(&sequence(steps.clone()), 99);
        assert_eq!(summary.status, RunStatus::Completed);
        assert_eq!(summary.completed_steps, 8);
        let pressed: String = backend
            .executed
            .iter()
            .map(|action| match action {
                ActionKind::Hotkey { keys } => keys[1].as_str(),
                _ => "?",
            })
            .collect();
        assert_eq!(pressed, "ABBBABBBC");
        assert_eq!(delays, [5; 6]);
        let twice = sequence(steps).repeated(2).unwrap();
        assert_eq!(run(&twice, 99).1.executed.len(), 18);
    }

    #[test]
    fn an_endless_sequence_rests_and_lets_go_of_everything_when_it_is_stopped() {
        let left = MouseButton::Left;
        let steps = [
            InputStep::KeyDown("W".into()),
            InputStep::KeyDown("Shift".into()),
            InputStep::ButtonDown {
                button: left,
                at: None,
            },
        ];
        let steps = steps.map(SequenceStep::Input).to_vec();
        let (summary, backend, delays) = run(&sequence(steps).repeated(0).unwrap(), 4);
        let stopped = RunStatus::Cancelled(CancelReason::UserRequested);
        assert_eq!(summary.status, stopped);
        assert_eq!(delays, [ROUND_REST_MS; 4]);
        let released = InputStep::ButtonUp {
            button: left,
            at: None,
        };
        assert_eq!(backend.inputs.last(), Some(&released));
        assert_eq!(backend.released_keys, [["Shift", "W"]]);
    }

    #[test]
    fn repeats_have_both_ends_and_parts_come_from_the_library() {
        let end = SequenceStep::RepeatEnd {};
        let many = SequenceStep::Repeat(1);
        for wrong in [
            vec![many.clone()],
            vec![end.clone()],
            vec![end.clone(), many.clone()],
            [vec![many.clone(); 5], vec![end.clone(); 5]].concat(),
        ] {
            assert!(ActionSequence::new("test", wrong).is_err());
        }
        let part = crate::Snippet {
            id: "one".into(),
            name: "One".into(),
            steps: vec![hotkey("A"), hotkey("B")],
        };
        assert!(part.is_possible());
        let uses = sequence(vec![SequenceStep::Snippet("one".into()), hotkey("C")]);
        assert_eq!(uses.with_parts(&[part]).unwrap().steps().len(), 3);
        let missing = uses.with_parts(&[]);
        assert!(matches!(missing, Err(MacroError::NoSuchPart)));
        // Old programs read a sequence that uses nothing new.
        let plain = sequence(vec![hotkey("A")]);
        assert!(!serde_json::to_string(&plain).unwrap().contains("repeat"));
    }

    #[test]
    fn runs_actions_and_delays_in_order() {
        let sequence = sequence(vec![
            hotkey("C"),
            SequenceStep::DelayMs(50),
            SequenceStep::Action(ActionKind::SetBrightness { level: 40 }),
            SequenceStep::DelayMs(200),
            hotkey("V"),
        ]);
        let mut backend = RecordingBackend::default();
        let mut runner = SequenceRunner::with_waiter(FakeWaiter::default());
        let summary = runner
            .run(&sequence, &mut backend, &CancelToken::new())
            .unwrap();

        assert_eq!(
            summary,
            RunSummary {
                status: RunStatus::Completed,
                total_steps: 5,
                completed_steps: 5,
                actions_executed: 3,
                waited_ms: 250,
            }
        );
        assert_eq!(runner.waiter.delays, [50, 200]);
        assert_eq!(
            backend.executed,
            [
                ActionKind::Hotkey { keys: keys("C") },
                ActionKind::SetBrightness { level: 40 },
                ActionKind::Hotkey { keys: keys("V") },
            ]
        );
    }

    #[test]
    fn disconnect_during_a_delay_stops_the_rest_with_no_key_held() {
        let sequence = sequence(vec![
            hotkey("C"),
            SequenceStep::DelayMs(1_000),
            hotkey("V"),
            hotkey("X"),
        ]);
        let mut backend = RecordingBackend::default();
        let mut runner = SequenceRunner::with_waiter(FakeWaiter {
            cancel_during: Some((1, 300, CancelReason::DeviceDisconnected)),
            ..FakeWaiter::default()
        });
        let summary = runner
            .run(&sequence, &mut backend, &CancelToken::new())
            .unwrap();

        assert_eq!(
            summary,
            RunSummary {
                status: RunStatus::Cancelled(CancelReason::DeviceDisconnected),
                total_steps: 4,
                completed_steps: 1,
                actions_executed: 1,
                waited_ms: 300,
            }
        );
        assert_eq!(backend.executed.len(), 1);
        assert_eq!(backend.released_keys, [keys("C")]);
    }

    #[test]
    fn cancel_before_start_runs_nothing_and_keeps_the_first_reason() {
        let cancel = CancelToken::new();
        cancel.cancel(CancelReason::UserRequested);
        cancel.cancel(CancelReason::DeviceDisconnected);
        let mut backend = RecordingBackend::default();
        let summary = SequenceRunner::new()
            .run(&sequence(vec![hotkey("C")]), &mut backend, &cancel)
            .unwrap();
        assert_eq!(
            summary.status,
            RunStatus::Cancelled(CancelReason::UserRequested)
        );
        assert_eq!(summary.completed_steps, 0);
        assert!(backend.executed.is_empty());
    }

    #[test]
    fn cancel_from_another_thread_wakes_a_real_delay() {
        let cancel = CancelToken::new();
        let remote = cancel.clone();
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            remote.cancel(CancelReason::UserRequested);
        });
        let start = Instant::now();
        let summary = SequenceRunner::new()
            .run(
                &sequence(vec![SequenceStep::DelayMs(60_000), hotkey("C")]),
                &mut RecordingBackend::default(),
                &cancel,
            )
            .unwrap();
        handle.join().unwrap();
        assert!(start.elapsed() < Duration::from_secs(30));
        assert_eq!(
            summary.status,
            RunStatus::Cancelled(CancelReason::UserRequested)
        );
        assert_eq!(summary.actions_executed, 0);
    }

    #[test]
    fn a_failed_action_stops_the_run_and_still_releases_its_keys() {
        #[derive(Default)]
        struct FailingBackend(RecordingBackend);
        impl ActionBackend for FailingBackend {
            fn execute(&mut self, _: &ActionKind) -> Result<ActionOutcome, ActionError> {
                Err(ActionError::ExecutionFailed("no input desktop".to_string()))
            }
            fn release_held_keys(&mut self, keys: &[String]) {
                self.0.release_held_keys(keys);
            }
        }
        let mut backend = FailingBackend::default();
        let summary = SequenceRunner::new()
            .run(
                &sequence(vec![hotkey("C"), hotkey("V")]),
                &mut backend,
                &CancelToken::new(),
            )
            .unwrap();
        assert!(matches!(
            summary.status,
            RunStatus::Failed { step_index: 0, .. }
        ));
        assert_eq!(summary.completed_steps, 0);
        assert_eq!(backend.0.released_keys, [keys("C")]);
    }

    #[test]
    fn imported_sequence_does_not_run_without_consent() {
        let json = r#"{"name":"tool","steps":[{"action":{"type":"launch_app","program":"x"}}]}"#;
        let mut imported = ActionSequence::import_json(json).unwrap();
        let mut backend = RecordingBackend::default();
        let mut runner = SequenceRunner::new();
        assert!(matches!(
            runner.run(&imported, &mut backend, &CancelToken::new()),
            Err(MacroError::ConsentRequired(_))
        ));
        assert!(backend.executed.is_empty());

        imported.grant_import_consent();
        assert!(runner
            .run(&imported, &mut backend, &CancelToken::new())
            .is_ok());
        assert_eq!(backend.executed.len(), 1);
    }
}
