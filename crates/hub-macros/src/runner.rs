//! Sequence playback with immediate cancellation.

use crate::{ActionSequence, MacroError, SequenceStep};
use hub_actions::{ActionBackend, ActionKind};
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
    /// Every hotkey is released as soon as its step ends, also when it fails, so no key is
    /// held during a delay and a cancel can never leave one stuck.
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
        for (step_index, step) in sequence.steps().iter().enumerate() {
            if let Some(reason) = cancel.reason() {
                summary.status = RunStatus::Cancelled(reason);
                break;
            }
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
                SequenceStep::Action(action) => {
                    let result = backend.execute(action);
                    if let ActionKind::Hotkey { keys } = action {
                        backend.release_held_keys(keys);
                    }
                    if let Err(error) = result {
                        summary.status = RunStatus::Failed {
                            step_index,
                            message: error.to_string(),
                        };
                        break;
                    }
                    summary.actions_executed += 1;
                }
            }
            summary.completed_steps += 1;
        }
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
