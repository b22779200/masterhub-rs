use hub_actions::{
    ActionBackend, ActionError, ActionKind, ActionOutcome, ActionSafetyClass, InputStep,
};
use hub_macros::{ActionSequence, CancelReason, CancelToken, SequenceStep};
use hub_modules::ControlId;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Untagged to preserve the original single-action JSON exactly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BindingAction {
    Single(ActionKind),
    Sequence(ActionSequence),
}

impl From<ActionKind> for BindingAction {
    fn from(action: ActionKind) -> Self {
        Self::Single(action)
    }
}
impl From<ActionSequence> for BindingAction {
    fn from(sequence: ActionSequence) -> Self {
        Self::Sequence(sequence)
    }
}
impl BindingAction {
    pub fn requires_consent(&self) -> bool {
        (match self {
            Self::Single(a) => a.safety_class(),
            Self::Sequence(s) => s.safety_class(),
        }) == ActionSafetyClass::RequiresImportConsent
    }
    pub fn awaiting_import_consent(&self) -> bool {
        matches!(self, Self::Sequence(s) if s.awaiting_import_consent())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StepReport {
    pub index: usize,
    pub executed: bool,
    pub summary: String,
}

#[derive(Default)]
struct ControlState {
    preview: bool,
    running: Option<(String, CancelToken)>,
    /// The sequence that runs on a thread of its own.
    playing: Option<Playing>,
    ended: Option<Ended>,
    count: u64,
}
struct Playing {
    number: u64,
    control: ControlId,
    name: String,
    cancel: CancelToken,
}
/// How the last sequence on a thread of its own ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ended {
    pub number: u64,
    pub name: String,
    pub text: String,
    pub ok: bool,
}

/// Clone before handing the dispatcher to a playback thread. Input/UI threads can
/// cancel a sleeping run without locking the dispatcher or its backend.
#[derive(Clone, Default)]
pub struct PlaybackControl(Arc<Mutex<ControlState>>);
impl PlaybackControl {
    pub fn set_mode(&self, mode: super::DispatchMode) {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.preview = mode == super::DispatchMode::EditingPreview;
        if state.preview {
            if let Some((_, cancel)) = &state.running {
                cancel.cancel(CancelReason::UserRequested);
            }
            if let Some(playing) = &state.playing {
                playing.cancel.cancel(CancelReason::UserRequested);
            }
        }
    }
    pub fn on_device_disconnected(&self, device_id: &str) {
        let state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((device, cancel)) = &state.running {
            if device == device_id {
                cancel.cancel(CancelReason::DeviceDisconnected);
            }
        }
        if let Some(playing) = &state.playing {
            if playing.control.device_id == device_id {
                playing.cancel.cancel(CancelReason::DeviceDisconnected);
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, ControlState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the place of what another control has started. `None` if this one still runs.
    pub(crate) fn start_playing(&self, control: &ControlId, name: &str) -> Option<CancelToken> {
        let mut state = self.lock();
        if let Some(playing) = &state.playing {
            if playing.control == *control && playing.cancel.reason().is_none() {
                return None;
            }
            playing.cancel.cancel(CancelReason::UserRequested);
        }
        let cancel = CancelToken::new();
        state.count += 1;
        state.playing = Some(Playing {
            number: state.count,
            control: control.clone(),
            name: name.into(),
            cancel: cancel.clone(),
        });
        Some(cancel)
    }

    /// If this control has started what runs now, stops it at once and returns its name.
    pub fn stop_playing_of(&self, control: &ControlId) -> Option<String> {
        self.stop_if(|playing| playing.control == *control)
    }
    pub fn stop_playing(&self) -> Option<String> {
        self.stop_if(|_| true)
    }
    fn stop_if(&self, which: impl Fn(&Playing) -> bool) -> Option<String> {
        let state = self.lock();
        let playing = state.playing.as_ref().filter(|playing| which(playing))?;
        // A second press while it ends starts it again.
        if playing.cancel.reason().is_some() {
            return None;
        }
        playing.cancel.cancel(CancelReason::UserRequested);
        Some(playing.name.clone())
    }

    /// Which control has started what runs now, and its name.
    pub fn playing(&self) -> Option<(ControlId, String)> {
        let state = self.lock();
        let playing = state.playing.as_ref()?;
        Some((playing.control.clone(), playing.name.clone()))
    }
    pub fn ended(&self) -> Option<Ended> {
        self.lock().ended.clone()
    }

    /// The thread with this token is done.
    pub fn has_ended(&self, cancel: &CancelToken, text: &str, ok: bool) {
        let mut state = self.lock();
        let mine = |playing: &Playing| playing.cancel.is_same(cancel);
        if state.playing.as_ref().is_some_and(mine) {
            if let Some(Playing { number, name, .. }) = state.playing.take() {
                let text = text.into();
                state.ended = Some(Ended {
                    number,
                    name,
                    text,
                    ok,
                });
            }
        }
    }
    pub(crate) fn begin(&self, device: &str) -> Option<CancelToken> {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.preview {
            return None;
        }
        let cancel = CancelToken::new();
        state.running = Some((device.into(), cancel.clone()));
        Some(cancel)
    }
    pub(crate) fn finish(&self) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .running = None;
    }
}

pub(crate) struct ProfileBackend<'a, B> {
    pub backend: &'a mut B,
    pub config: &'a mut super::AppConfig,
    pub fallback: &'a mut String,
    pub automatic: &'a mut bool,
    pub dial: &'a mut super::DialTurns,
    pub reports: &'a mut Vec<StepReport>,
    pub steps: &'a [SequenceStep],
    pub cursor: usize,
}
impl<B: ActionBackend> ActionBackend for ProfileBackend<'_, B> {
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        while matches!(self.steps.get(self.cursor), Some(SequenceStep::DelayMs(_))) {
            self.cursor += 1;
        }
        let result = if let ActionKind::SwitchProfile { profile_id } = action {
            if self.config.profiles.iter().any(|p| p.id == *profile_id) {
                self.config.active_profile_id.clone_from(profile_id);
                self.fallback.clone_from(profile_id);
                *self.automatic = false;
                Ok(ActionOutcome {
                    executed: true,
                    summary: format!("switched profile to {profile_id}"),
                })
            } else {
                Err(ActionError::Told(hub_lang::tr("找不到設定頁").into()))
            }
        } else if let ActionKind::KeyPage { go } = action {
            match self.config.page_after(&self.config.active_profile_id, *go) {
                Some((_, 1, _)) | None => {
                    Err(ActionError::Told(hub_lang::tr("這一組只有一頁").into()))
                }
                Some((number, count, id)) => {
                    // A set that a program brought still leaves together with the program.
                    if !*self.automatic {
                        self.fallback.clone_from(&id);
                    }
                    self.config.active_profile_id = id;
                    Ok(ActionOutcome {
                        executed: true,
                        summary: hub_lang::fill("第 {0} 頁，共 {1} 頁", &[&number, &count]),
                    })
                }
            }
        } else if let ActionKind::DialPage { go } = action {
            let id = &self.config.active_profile_id;
            let page = self.config.profiles.iter().find(|p| p.id == *id);
            let set = self.config.set_of(id);
            let now = std::time::Instant::now();
            match page.and_then(|page| self.dial.turn(set, page, *go, now)) {
                Some((number, count)) => Ok(ActionOutcome {
                    executed: true,
                    summary: hub_lang::fill(
                        "螢幕旋鈕：第 {0} 個畫面，共 {1} 個",
                        &[&number, &count],
                    ),
                }),
                None => Err(ActionError::Told(
                    hub_lang::tr("螢幕旋鈕平常只顯示一個畫面，請先多加幾個").into(),
                )),
            }
        } else {
            self.backend.execute(action)
        };
        self.reports.push(StepReport {
            index: self.cursor,
            executed: result.as_ref().is_ok_and(|o| o.executed),
            summary: result
                .as_ref()
                .map(|o| o.summary.clone())
                .unwrap_or_else(|e| e.to_string()),
        });
        self.cursor += 1;
        result
    }
    fn release_held_keys(&mut self, keys: &[String]) {
        self.backend.release_held_keys(keys);
    }
    fn input(&mut self, step: &InputStep) -> Result<(), ActionError> {
        self.backend.input(step)
    }
}
