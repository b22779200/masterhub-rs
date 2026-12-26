//! Runs sequences that take longer on a thread of their own, so that no other key has to wait,
//! and keeps what the user records.
use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome, InputStep, MouseButton};
use hub_flow::{FlowDispatcher, PlaybackControl, Player};
use hub_macros::{CancelReason, RunStatus, SequenceRunner};
use hub_win32::record::{Heap, Heard, Recorder, What, LONGEST_SECONDS, MOST_EVENTS};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, PoisonError, Weak};

type Shared<B> = Mutex<FlowDispatcher<B>>;

struct PlayerBackend<B: ActionBackend> {
    backend: B,
    dispatcher: Weak<Shared<B>>,
}
impl<B: ActionBackend> ActionBackend for PlayerBackend<B> {
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        if !matches!(
            action,
            ActionKind::SwitchProfile { .. }
                | ActionKind::KeyPage { .. }
                | ActionKind::DialPage { .. }
        ) {
            return self.backend.execute(action);
        }
        let Some(dispatcher) = self.dispatcher.upgrade() else {
            return Err(ActionError::Told(hub_lang::tr("引擎正在關閉").into()));
        };
        let mut dispatcher = dispatcher.lock().unwrap_or_else(PoisonError::into_inner);
        dispatcher.change_page(action)
    }
    fn release_held_keys(&mut self, keys: &[String]) {
        self.backend.release_held_keys(keys);
    }
    fn input(&mut self, step: &InputStep) -> Result<(), ActionError> {
        self.backend.input(step)
    }
}

/// One sequence at a time: the next one starts when the one before has let go of its keys.
pub(crate) fn player<B: ActionBackend + Send + 'static>(
    backend: B,
    dispatcher: &Arc<Shared<B>>,
    control: PlaybackControl,
) -> Player {
    let dispatcher = Arc::downgrade(dispatcher);
    let backend = Arc::new(Mutex::new(PlayerBackend {
        backend,
        dispatcher,
    }));
    Arc::new(move |sequence, cancel| {
        let (backend, control, own) = (Arc::clone(&backend), control.clone(), cancel.clone());
        let unstarted = control.clone();
        let active = control.playing().map(|(control, _)| control);
        let thread = std::thread::Builder::new().name("sequence".into());
        let started = thread.spawn(move || {
            hub_win32::input::count_real_pixels();
            let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(active) = active {
                let model = active.model.as_code();
                backend.backend.set_active_control(model, active.index);
            }
            let (text, ok) = match SequenceRunner::new().run(&sequence, &mut *backend, &own) {
                Ok(summary) => match summary.status {
                    RunStatus::Completed => (hub_lang::tr("全部完成").into(), true),
                    RunStatus::Cancelled(CancelReason::DeviceDisconnected) => {
                        (hub_lang::tr("裝置拔掉了，已停止").into(), true)
                    }
                    RunStatus::Cancelled(_) => {
                        (hub_lang::tr("已停止，按住的鍵都放開了").into(), true)
                    }
                    RunStatus::Failed {
                        step_index,
                        message,
                        told,
                    } => {
                        // Only texts that are meant for people; the others can name parts of the
                        // system.
                        let step = step_index + 1;
                        if told {
                            let text = hub_lang::fill("第 {0} 步沒有成功：{1}", &[&step, &message]);
                            (text, false)
                        } else {
                            (hub_lang::fill("第 {0} 步沒有成功", &[&step]), false)
                        }
                    }
                },
                Err(_) => (hub_lang::tr("這個組合不能執行").into(), false),
            };
            control.has_ended(&own, &text, ok);
        });
        if started.is_err() {
            unstarted.has_ended(&cancel, hub_lang::tr("電腦太忙，沒有開始"), false);
        }
    })
}

/// What the user is recording now. Its content is only handed out when it stops.
#[derive(Default)]
pub(crate) struct Recording {
    now: Option<Source>,
}
enum Source {
    Computer(Recorder),
    /// Nothing listens in virtual mode; there is always the same example.
    Example,
}
type ApiResult = Result<Value, (u16, &'static str)>;

impl Recording {
    pub(crate) fn start(&mut self, native: bool, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "invalid JSON"))?;
        let mouse = body["mouse"].as_bool().ok_or((400, "invalid recording"))?;
        self.now = None;
        self.now = Some(if native {
            Source::Computer(Recorder::start(mouse).ok_or((500, "Windows 不讓這個程式錄製"))?)
        } else {
            Source::Example
        });
        Ok(self.look())
    }
    pub(crate) fn look(&self) -> Value {
        let (count, ended) = match &self.now {
            Some(Source::Computer(recorder)) => recorder.look(),
            Some(Source::Example) => (example().len(), None),
            None => (0, None),
        };
        json!({"recording": self.now.is_some(), "count": count, "ended": ended,
            "most": MOST_EVENTS, "seconds": LONGEST_SECONDS})
    }
    pub(crate) fn stop(&mut self) -> ApiResult {
        let heap = match self.now.take() {
            Some(Source::Computer(recorder)) => recorder.stop(),
            Some(Source::Example) => Heap {
                events: example(),
                ended: None,
            },
            None => return Err((409, "現在沒有在錄製")),
        };
        Ok(json!({"events": heap.events, "ended": heap.ended}))
    }
}

fn example() -> Vec<Heard> {
    let key = |at, name: &str, down| Heard {
        at,
        what: What::Key {
            name: name.into(),
            down,
        },
    };
    let click = |at, down| Heard {
        at,
        what: What::Button {
            button: MouseButton::Left,
            down,
            x: 640,
            y: 360,
        },
    };
    vec![
        key(300, "Ctrl", true),
        key(380, "C", true),
        key(450, "C", false),
        key(500, "Ctrl", false),
        click(1300, true),
        click(1380, false),
        key(2000, "Ctrl", true),
        key(2080, "V", true),
        key(2150, "V", false),
        key(2200, "Ctrl", false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_actions::RecordingBackend;
    use hub_flow::{AppConfig, BindingAction};
    use hub_hal::ModuleModel;
    use hub_macros::{ActionSequence, SequenceStep};
    use hub_modules::{ControlEvent, ControlId};
    use std::time::{Duration, Instant};

    fn until(what: impl Fn() -> bool) {
        let started = Instant::now();
        while !what() {
            assert!(started.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_long_sequence_keeps_nothing_waiting_and_stops_with_the_same_key() {
        let down = SequenceStep::Input(InputStep::KeyDown("W".into()));
        let steps = vec![down, SequenceStep::DelayMs(20)];
        let endless = ActionSequence::new("走路", steps).unwrap();
        let mut config = AppConfig::default_starter();
        let page = config.profiles.first_mut().unwrap();
        let key = |index, label| {
            let action = json!({"type": "hotkey", "keys": ["B"]});
            let key = json!({"model": "M4315", "control_index": index, "label": label,
                "action": action});
            serde_json::from_value(key).unwrap()
        };
        page.bindings = vec![key(0, "走路"), key(1, "")];
        page.bindings[0].action = BindingAction::Sequence(endless.repeated(0).unwrap());
        page.bindings[1].action = BindingAction::Single(ActionKind::Hotkey {
            keys: vec!["A".into()],
        });
        let dispatcher = FlowDispatcher::new(config, RecordingBackend::default());
        let dispatcher = Arc::new(Mutex::new(dispatcher));
        let control = dispatcher.lock().unwrap().playback_control();
        let play = player(RecordingBackend::default(), &dispatcher, control.clone());
        dispatcher.lock().unwrap().set_player(play);
        let press = |index| {
            let control = ControlId {
                device_id: "one".into(),
                model: ModuleModel::M4315,
                index,
            };
            let event = ControlEvent::KeyPress(control);
            let mut dispatcher = dispatcher.lock().unwrap();
            dispatcher.handle_event(&event).unwrap().unwrap().summary
        };
        assert_eq!(press(0), "「走路」開始了，再按一次就停");
        std::thread::sleep(Duration::from_millis(50));
        press(1);
        assert_eq!(control.playing().unwrap().1, "走路");
        assert_eq!(press(0), "「走路」停下來了");
        until(|| control.playing().is_none());
        assert_eq!(control.ended().unwrap().text, "已停止，按住的鍵都放開了");
        assert_eq!(press(0), "「走路」開始了，再按一次就停");
        control.on_device_disconnected("one");
        until(|| control.playing().is_none());
        assert_eq!(control.ended().unwrap().number, 2);
    }

    #[test]
    fn virtual_mode_hands_out_an_example_only_when_it_stops() {
        let mut recording = Recording::default();
        assert_eq!(recording.stop().unwrap_err().0, 409);
        assert!(recording.start(false, b"{}").is_err());
        let state = recording.start(false, br#"{"mouse":true}"#).unwrap();
        assert_eq!(state["recording"], true);
        assert!(state.get("events").is_none());
        let heard = recording.stop().unwrap();
        assert_eq!(heard["events"][0]["name"], "Ctrl");
        assert_eq!(recording.look()["recording"], false);
    }
}
