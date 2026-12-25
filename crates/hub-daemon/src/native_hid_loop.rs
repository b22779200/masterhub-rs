//! Bounded HID polling with interruptible idle waits and no raw device logging.
use crate::activity::{self, Activity};
use crate::display::SharedDisplay;
use crate::timers::{lock_timers, SharedTimers, TimerKey};
use hub_actions::ActionBackend;
use hub_flow::{
    DetectedPress, DispatchMode, FlowDispatcher, Gesture, GestureDetector, PlaybackControl, Profile,
};
use hub_hal::{DeviceDescriptor, HidTransport};
use hub_modules::{ControlEvent, ControlId, ModuleRegistry};
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Reports taken from one module before the next one has its turn.
const MAX_BURST: usize = 64;
/// A key that is held this long, while nothing is heard about any key of its module, counts as
/// released: its release may have got lost, and a stuck key is worse than a hold that ends early.
const MAX_SILENT_HOLD: Duration = Duration::from_secs(60);

trait EventTarget {
    fn emit(&mut self, event: ControlEvent);
}
impl<B: ActionBackend> EventTarget for FlowDispatcher<B> {
    fn emit(&mut self, event: ControlEvent) {
        let _ = self.handle_event(&event);
    }
}
struct QueuedTarget {
    sender: mpsc::SyncSender<(u64, ControlEvent)>,
    control: PlaybackControl,
    epoch: Arc<AtomicU64>,
    generation: u64,
    display: SharedDisplay,
}
impl EventTarget for QueuedTarget {
    fn emit(&mut self, event: ControlEvent) {
        if let ControlEvent::KeyPress(control) | ControlEvent::EncoderPress(control) = &event {
            // The key that has started a sequence stops it, whatever else waits or it could do.
            if self.control.stop_playing_of(control).is_some() {
                return;
            }
        }
        if let ControlEvent::DeviceDisconnected { device_id } = &event {
            // Cancel sleeping sequences without waiting for the dispatcher mutex.
            self.control.on_device_disconnected(device_id);
            // A screen that comes back is blank, so nothing on it may count as already sent.
            self.display
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .on_device_disconnected(device_id);
        }
        if self.sender.try_send((self.generation, event)).is_err() {
            // Bound memory and discard stale gestures after overflow. The action
            // worker releases every held key before accepting the new epoch.
            self.epoch.fetch_add(1, Ordering::AcqRel);
        }
    }
}

struct Poller<T> {
    transport: T,
    registry: ModuleRegistry,
    devices: Vec<DeviceDescriptor>,
    /// Pressed keys, with the time something was last heard about the keys of their module.
    held: HashMap<ControlId, (Instant, ControlEvent)>,
}
impl<T: HidTransport> Poller<T> {
    fn new(transport: T) -> Self {
        Self {
            transport,
            registry: ModuleRegistry::new(),
            devices: Vec::new(),
            held: HashMap::new(),
        }
    }
    fn disconnect(&mut self, id: &str, dispatcher: &mut impl EventTarget) {
        dispatcher.emit(ControlEvent::DeviceDisconnected {
            device_id: id.into(),
        });
        self.held.retain(|control, _| control.device_id != id);
    }
    fn note_held(&mut self, event: &ControlEvent, now: Instant) {
        let (control, release) = match event {
            ControlEvent::KeyPress(c) => (c, Some(ControlEvent::KeyRelease(c.clone()))),
            ControlEvent::EncoderPress(c) => (c, Some(ControlEvent::EncoderRelease(c.clone()))),
            ControlEvent::KeyRelease(c) | ControlEvent::EncoderRelease(c) => (c, None),
            _ => return,
        };
        // Every key report tells the state of all keys, so the others are still held for sure.
        for (other, (heard, _)) in &mut self.held {
            if other.device_id == control.device_id {
                *heard = now;
            }
        }
        match release {
            Some(release) => self.held.insert(control.clone(), (now, release)),
            None => self.held.remove(control),
        };
    }
    fn release_forgotten(&mut self, dispatcher: &mut impl EventTarget, now: Instant) {
        self.held.retain(|_, (heard, release)| {
            let keep = now.saturating_duration_since(*heard) < MAX_SILENT_HOLD;
            if !keep {
                dispatcher.emit(release.clone());
            }
            keep
        });
    }
    fn scan(&mut self, dispatcher: &mut impl EventTarget) {
        // Discovery failure is not evidence of removal; read errors still release keys.
        let Ok(mut current) = self.transport.discover() else {
            return;
        };
        current.truncate(64);
        let removed: Vec<_> = self
            .devices
            .iter()
            .filter(|old| !current.iter().any(|new| new.logical_id == old.logical_id))
            .map(|device| device.logical_id.clone())
            .collect();
        for id in removed {
            self.disconnect(&id, dispatcher);
        }
        self.devices = current;
    }
    /// Whether a module failed, which makes it worth looking for modules again.
    fn poll(&mut self, dispatcher: &mut impl EventTarget, enabled: bool) -> bool {
        let mut failed = Vec::new();
        let devices = std::mem::take(&mut self.devices);
        let turns = devices
            .iter()
            .flat_map(|d| std::iter::repeat_n(d, MAX_BURST));
        let mut done = None;
        for device in turns {
            if done == Some(&device.logical_id) {
                continue;
            }
            let report = match self.transport.poll_input(&device.logical_id) {
                Ok(Some(report)) => report,
                Ok(None) => {
                    done = Some(&device.logical_id);
                    continue;
                }
                Err(_) => {
                    failed.push(device.logical_id.clone());
                    done = Some(&device.logical_id);
                    continue;
                }
            };
            let Some(codec) = self.registry.get(&device.model) else {
                continue;
            };
            let Ok(events) = codec.decode_input(&device.logical_id, &report) else {
                continue;
            };
            for event in events {
                self.note_held(&event, Instant::now());
                if !enabled
                    && !matches!(
                        event,
                        ControlEvent::KeyRelease(_) | ControlEvent::EncoderRelease(_)
                    )
                {
                    continue;
                }
                // Dispatcher mode is serialized under the same mutex as pause/preview.
                dispatcher.emit(event);
            }
        }
        self.devices = devices;
        self.release_forgotten(dispatcher, Instant::now());
        for id in &failed {
            self.disconnect(id, dispatcher);
            self.devices.retain(|device| device.logical_id != *id);
        }
        !failed.is_empty()
    }
}

/// A fader that nobody touches still reports a neighbouring percent now and then. It moves for sure
/// when it is two percent away from where it was, or goes on in the same direction.
#[derive(Default)]
struct StillFaders(HashMap<ControlId, Fader>);
struct Fader {
    percent: u8,
    /// Upwards or not, and when it last moved.
    moved: Option<(bool, Instant)>,
}
impl StillFaders {
    /// How long after a movement a single percent more still belongs to it.
    const GOES_ON: Duration = Duration::from_secs(1);

    /// Where a fader stands when it is heard of for the first time is no movement.
    fn hear(&mut self, control: &ControlId, percent: u8) {
        let moved = None;
        if !self.0.contains_key(control) {
            self.0.insert(control.clone(), Fader { percent, moved });
        }
    }
    fn moves(&mut self, control: &ControlId, percent: u8, now: Instant) -> bool {
        let Some(fader) = self.0.get_mut(control) else {
            return false;
        };
        let (away, up) = (percent.abs_diff(fader.percent), percent > fader.percent);
        let goes_on = fader.moved.is_some_and(|(was_up, at)| {
            was_up == up && now.saturating_duration_since(at) < Self::GOES_ON
        });
        // The ends have to be reached exactly: silent and full.
        let end = percent == 0 || percent >= 100;
        if away == 0 || (away < 2 && !goes_on && !end) {
            return false;
        }
        fader.percent = percent;
        fader.moved = Some((up, now));
        true
    }
    fn forget(&mut self, device_id: &str) {
        self.0.retain(|control, _| control.device_id != device_id);
    }
}

fn held_turn(delta: i8) -> Gesture {
    if delta < 0 {
        Gesture::HoldDecrease
    } else {
        Gesture::HoldIncrease
    }
}

fn dispatch_detected<B: ActionBackend>(
    dispatcher: &mut FlowDispatcher<B>,
    detected: DetectedPress,
    activity: &Activity,
    timers: &SharedTimers,
) {
    match detected {
        DetectedPress::Single(cid) => {
            let evt = if matches!(cid.model, hub_hal::ModuleModel::M4315) {
                ControlEvent::KeyPress(cid)
            } else {
                ControlEvent::EncoderPress(cid)
            };
            let _ = activity::handle(dispatcher, &evt, activity);
        }
        DetectedPress::Long(cid) => {
            let has_explicit_long = dispatcher
                .active_profile()
                .is_some_and(|p| p.has_explicit_gesture(&cid.model, cid.index, Gesture::LongPress));
            if !has_explicit_long
                && lock_timers(timers)
                    .active_display(&cid.model, cid.index)
                    .is_some()
            {
                lock_timers(timers).reset(&TimerKey {
                    model: cid.model,
                    control_index: cid.index,
                });
                return;
            }
            let _ = activity::handle_gesture(dispatcher, &cid, Gesture::LongPress, activity);
        }
        DetectedPress::Double(cid) => {
            let _ = activity::handle_gesture(dispatcher, &cid, Gesture::DoublePress, activity);
        }
    }
}

pub(crate) struct NativeHidLoop {
    stop: mpsc::Sender<()>,
    thread: Option<JoinHandle<()>>,
    actions: Option<JoinHandle<()>>,
    control: PlaybackControl,
    enabled: Arc<AtomicBool>,
    epoch: Arc<AtomicU64>,
}
impl NativeHidLoop {
    #[allow(dead_code)]
    pub(crate) fn start<T: HidTransport + 'static, B: ActionBackend + Send + 'static>(
        transport: T,
        dispatcher: Arc<Mutex<FlowDispatcher<B>>>,
        enabled: Arc<AtomicBool>,
        display: SharedDisplay,
        activity: Activity,
    ) -> io::Result<Self> {
        Self::start_with_timers(
            transport,
            dispatcher,
            enabled,
            display,
            activity,
            SharedTimers::default(),
        )
    }

    pub(crate) fn start_with_timers<
        T: HidTransport + 'static,
        B: ActionBackend + Send + 'static,
    >(
        transport: T,
        dispatcher: Arc<Mutex<FlowDispatcher<B>>>,
        enabled: Arc<AtomicBool>,
        display: SharedDisplay,
        activity: Activity,
        timers: SharedTimers,
    ) -> io::Result<Self> {
        let (stop, receiver) = mpsc::channel();
        let (sender, events) = mpsc::sync_channel::<(u64, ControlEvent)>(64);
        let epoch = Arc::new(AtomicU64::new(0));
        let control = dispatcher
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .playback_control();
        let mut target = QueuedTarget {
            sender,
            control: control.clone(),
            epoch: Arc::clone(&epoch),
            generation: 0,
            display,
        };
        let action_enabled = Arc::clone(&enabled);
        let action_epoch = Arc::clone(&epoch);
        let actions = thread::Builder::new()
            .name("native-actions".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let mut previous_epoch = 0;
                let mut waiting = None;
                let mut gestures = GestureDetector::default();
                let mut faders = StillFaders::default();
                loop {
                    let next = match waiting.take() {
                        Some(item) => Some(item),
                        None => match events.recv_timeout(Duration::from_millis(25)) {
                            Ok(item) => Some(item),
                            Err(mpsc::RecvTimeoutError::Timeout) => None,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        },
                    };
                    let now = Instant::now();
                    let ready_gestures = gestures.tick(now);
                    if !ready_gestures.is_empty() && action_enabled.load(Ordering::Acquire) {
                        let mut dispatcher =
                            dispatcher.lock().unwrap_or_else(|e| e.into_inner());
                        for detected in ready_gestures {
                            dispatch_detected(&mut dispatcher, detected, &activity, &timers);
                        }
                    }
                    let Some((event_epoch, event)) = next else {
                        continue;
                    };
                    // A fader moves faster than a volume is set; only where it is now counts.
                    if let ControlEvent::FaderMove { control, percent } = &event {
                        faders.hear(control, *percent);
                        waiting = events.try_recv().ok();
                        let newer = |event: &ControlEvent| matches!(event, ControlEvent::FaderMove { control: c, .. } if c == control);
                        if waiting.as_ref().is_some_and(|(_, next)| newer(next)) {
                            continue;
                        }
                        if !faders.moves(control, *percent, now) {
                            continue;
                        }
                    }
                    if let ControlEvent::DeviceDisconnected { device_id } = &event {
                        faders.forget(device_id);
                    }
                    let mut dispatcher = dispatcher.lock().unwrap_or_else(|e| e.into_inner());
                    let current = action_epoch.load(Ordering::Acquire);
                    if current != previous_epoch {
                        dispatcher.release_all_held();
                        gestures.clear();
                        previous_epoch = current;
                    }
                    if event_epoch == current
                        && (action_enabled.load(Ordering::Acquire)
                            || matches!(
                                event,
                                ControlEvent::KeyRelease(_)
                                    | ControlEvent::EncoderRelease(_)
                                    | ControlEvent::DeviceDisconnected { .. }
                            ))
                    {
                        match &event {
                            ControlEvent::DeviceDisconnected { device_id } => {
                                gestures.on_device_disconnected(device_id);
                                let _ = activity::handle(&mut dispatcher, &event, &activity);
                            }
                            ControlEvent::KeyPress(cid) | ControlEvent::EncoderPress(cid) => {
                                let holds = |p: &Profile| {
                                    let turns = [Gesture::HoldIncrease, Gesture::HoldDecrease];
                                    (turns.iter()).any(|turn| {
                                        p.has_explicit_gesture(&cid.model, cid.index, *turn)
                                    })
                                };
                                let (has_explicit_long, has_double, has_hold) = dispatcher
                                    .active_profile()
                                    .map(|p| {
                                        (
                                            p.has_explicit_gesture(
                                                &cid.model,
                                                cid.index,
                                                Gesture::LongPress,
                                            ),
                                            p.has_explicit_gesture(
                                                &cid.model,
                                                cid.index,
                                                Gesture::DoublePress,
                                            ),
                                            holds(&p),
                                        )
                                    })
                                    .unwrap_or((false, false, false));
                                let timer_active = lock_timers(&timers)
                                    .active_display(&cid.model, cid.index)
                                    .is_some();
                                let has_long = has_explicit_long || timer_active;
                                let id = cid.clone();
                                let detected = if has_hold {
                                    gestures.on_press_to_turn(id, has_long, has_double, now)
                                } else {
                                    gestures.on_press(id, has_long, has_double, now)
                                };
                                if let Some(detected) = detected {
                                    dispatch_detected(
                                        &mut dispatcher,
                                        detected,
                                        &activity,
                                        &timers,
                                    );
                                }
                            }
                            ControlEvent::KeyRelease(cid) | ControlEvent::EncoderRelease(cid) => {
                                if let Some(detected) = gestures.on_release(cid, now) {
                                    dispatch_detected(
                                        &mut dispatcher,
                                        detected,
                                        &activity,
                                        &timers,
                                    );
                                }
                                let _ = activity::handle(&mut dispatcher, &event, &activity);
                            }
                            ControlEvent::EncoderRotate { control, delta }
                                if gestures.is_held(control)
                                    && dispatcher.active_profile().is_some_and(|p| {
                                        let turn = held_turn(*delta);
                                        p.has_explicit_gesture(&control.model, control.index, turn)
                                    }) =>
                            {
                                gestures.on_turn(control);
                                let turn = held_turn(*delta);
                                let _ = activity::handle_gesture(
                                    &mut dispatcher,
                                    control,
                                    turn,
                                    &activity,
                                );
                            }
                            _ => {
                                let _ = activity::handle(&mut dispatcher, &event, &activity);
                            }
                        }
                    }
                }
                dispatcher
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .release_all_held();
            })?;
        let poll_enabled = Arc::clone(&enabled);
        let thread = thread::Builder::new()
            .name("native-hid".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let mut poller = Poller::new(transport);
                let mut scan = Instant::now();
                loop {
                    let idle;
                    {
                        target.generation = target.epoch.load(Ordering::Acquire);
                        if Instant::now() >= scan {
                            poller.scan(&mut target);
                            scan = Instant::now() + Duration::from_secs(2);
                        }
                        if poller.poll(&mut target, poll_enabled.load(Ordering::Acquire)) {
                            // It may only have lost input, or be back already.
                            scan = scan.min(Instant::now() + Duration::from_millis(250));
                        }
                        idle = poller.devices.is_empty();
                    }
                    let wait = if idle {
                        Duration::from_millis(250)
                    } else {
                        Duration::from_millis(10)
                    };
                    if receiver.recv_timeout(wait) != Err(mpsc::RecvTimeoutError::Timeout) {
                        break;
                    }
                }
            });
        let thread = match thread {
            Ok(thread) => thread,
            Err(error) => {
                let _ = actions.join();
                return Err(error);
            }
        };
        Ok(Self {
            stop,
            thread: Some(thread),
            actions: Some(actions),
            control,
            enabled,
            epoch,
        })
    }

    pub(crate) fn invalidate_pending(&self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn is_active(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
            && self
                .actions
                .as_ref()
                .is_some_and(|thread| !thread.is_finished())
    }
}
impl Drop for NativeHidLoop {
    fn drop(&mut self) {
        self.enabled.store(false, Ordering::Release);
        self.invalidate_pending();
        self.control.set_mode(DispatchMode::EditingPreview);
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        if let Some(thread) = self.actions.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_actions::{ActionKind, RecordingBackend};
    use hub_flow::{AppConfig, Binding};
    use hub_hal::{DeviceCommand, HalError, ModuleModel, VirtualHubTransport};
    #[test]
    fn a_fader_that_nobody_touches_does_nothing() {
        let id = ControlId {
            device_id: "faders".into(),
            model: ModuleModel::M005S,
            index: 2,
        };
        let (mut faders, start) = (StillFaders::default(), Instant::now());
        let mut at = |seconds, percent| {
            faders.hear(&id, percent);
            faders.moves(&id, percent, start + Duration::from_secs(seconds))
        };
        // Known since the start, and trembling.
        for (seconds, percent) in [(0, 50), (1, 51), (2, 50), (3, 49), (4, 50)] {
            assert!(!at(seconds, percent), "{percent}");
        }
        // Moved slowly: the second percent counts, and so does every one after it.
        assert!(!at(10, 51) && at(10, 52) && at(10, 53) && at(10, 54));
        assert!(!at(10, 53), "trembling right after it was let go");
        assert!(!at(20, 55));
        // The ends count even from next to them.
        assert!(at(30, 1) && at(40, 0) && !at(41, 1) && !at(42, 0));
        assert!(at(50, 99) && at(60, 100));
    }

    struct Mock {
        hub: VirtualHubTransport,
        connected: bool,
        fail_read: Arc<AtomicBool>,
    }
    impl HidTransport for Mock {
        fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
            if self.connected {
                self.hub.discover()
            } else {
                Ok(vec![])
            }
        }
        fn poll_input(&mut self, id: &str) -> Result<Option<Vec<u8>>, HalError> {
            if self.fail_read.load(Ordering::Acquire) {
                Err(HalError::DeviceNotFound("removed".into()))
            } else {
                self.hub.poll_input(id)
            }
        }
        fn send_command(&mut self, _: &str, _: &DeviceCommand) -> Result<(), HalError> {
            panic!("reading input must not send anything")
        }
    }
    fn fixture(
        model: ModuleModel,
        action: ActionKind,
    ) -> (Poller<Mock>, FlowDispatcher<RecordingBackend>) {
        let mut config = AppConfig::default_starter();
        config.profiles[0].bindings.push(Binding {
            model,
            control_index: 0,
            label: "test".into(),
            action: action.into(),
            awaiting_import_consent: false,
            picture: None,
            hide_name: false,
            style: None,
            gesture: None,
            moved_picture: None,
            active_picture: None,
            mode: 0,
        });
        let mut poller = Poller::new(Mock {
            hub: VirtualHubTransport::full_six_module_kit(),
            connected: true,
            fail_read: Arc::new(AtomicBool::new(false)),
        });
        let mut dispatcher = FlowDispatcher::new(config, RecordingBackend::default());
        poller.scan(&mut dispatcher);
        (poller, dispatcher)
    }
    #[test]
    fn removal_and_read_failure_release_held_keys() {
        for read_failure in [false, true] {
            let (mut poller, mut dispatcher) = fixture(
                ModuleModel::M4315,
                ActionKind::Hotkey {
                    keys: vec!["CTRL".into()],
                },
            );
            poller
                .transport
                .hub
                .inject_input("sim-m4315-0", vec![1, 0, 1])
                .unwrap();
            poller.poll(&mut dispatcher, true);
            assert_eq!(dispatcher.backend().executed.len(), 1);
            poller.transport.connected = false;
            if read_failure {
                poller.transport.fail_read.store(true, Ordering::Release);
                poller.poll(&mut dispatcher, true);
            } else {
                poller.scan(&mut dispatcher);
            }
            assert_eq!(
                dispatcher.backend().released_keys,
                vec![vec!["CTRL".to_string()]]
            );
        }
    }
    #[test]
    fn a_lost_release_does_not_leave_the_key_held() {
        let (mut poller, mut dispatcher) = fixture(
            ModuleModel::M4315,
            ActionKind::Hotkey {
                keys: vec!["CTRL".into()],
            },
        );
        let inject = |poller: &mut Poller<Mock>, key, down| {
            let report = vec![1, key, down];
            let hub = &mut poller.transport.hub;
            hub.inject_input("sim-m4315-0", report).unwrap();
        };
        // One pass takes everything that is waiting.
        inject(&mut poller, 0, 1);
        inject(&mut poller, 5, 1);
        assert!(!poller.poll(&mut dispatcher, true));
        assert_eq!(poller.held.len(), 2);
        let pressed = Instant::now();
        poller.release_forgotten(&mut dispatcher, pressed + MAX_SILENT_HOLD / 2);
        assert!(dispatcher.backend().released_keys.is_empty());

        // Another key of the module proves that the first one is still down.
        let later = pressed + MAX_SILENT_HOLD / 2;
        let control = poller.held.keys().find(|c| c.index == 5).unwrap().clone();
        poller.note_held(&ControlEvent::KeyRelease(control), later);
        poller.release_forgotten(&mut dispatcher, pressed + MAX_SILENT_HOLD);
        assert!(dispatcher.backend().released_keys.is_empty());

        poller.release_forgotten(&mut dispatcher, later + MAX_SILENT_HOLD);
        assert_eq!(dispatcher.backend().released_keys.len(), 1);
        assert!(poller.held.is_empty());
    }
    #[test]
    fn a_volume_goes_where_the_fader_is() {
        let volume = |percent| ActionKind::Audio {
            target: hub_actions::AudioTarget::NamedApp("a.exe".into()),
            op: hub_actions::AudioOp::SetPercent(percent),
        };
        let (mut poller, mut dispatcher) = fixture(ModuleModel::M005S, volume(50));
        let mut slide = |dispatcher: &mut FlowDispatcher<RecordingBackend>, position, enabled| {
            let hub = &mut poller.transport.hub;
            hub.inject_input("sim-m005s-0", vec![5, 0, position])
                .unwrap();
            poller.poll(dispatcher, enabled);
        };
        slide(&mut dispatcher, 100, true);
        slide(&mut dispatcher, 0, true);
        // Paused, nothing follows it. Afterwards the next movement counts again.
        slide(&mut dispatcher, 70, false);
        slide(&mut dispatcher, 71, true);
        let wanted = [volume(100), volume(0), volume(71)];
        assert_eq!(dispatcher.backend().executed, wanted);
    }
    #[test]
    fn a_knob_can_do_something_else_while_it_is_held() {
        let step = |step| serde_json::json!({"type": "step_brightness", "step": step});
        let mut config = AppConfig::default_starter();
        for (gesture, n) in [("increase", 1), ("press", 2), ("hold_increase", 3)] {
            let binding = serde_json::json!({"model": "M003K", "control_index": 1, "label": "",
                "gesture": gesture, "action": step(n)});
            config.profiles[0]
                .bindings
                .push(serde_json::from_value(binding).unwrap());
        }
        let mut hub = VirtualHubTransport::full_six_module_kit();
        // Turned, held and turned twice, let go, turned the other way while held, let go, pressed.
        for report in [
            [2, 1, 1],
            [3, 1, 1],
            [2, 1, 1],
            [2, 1, 1],
            [3, 1, 0],
            [3, 1, 1],
            [3, 1, 0],
        ] {
            hub.inject_input("sim-m003k-0", report.to_vec()).unwrap();
        }
        let dispatcher = FlowDispatcher::new(config, RecordingBackend::default());
        let dispatcher = Arc::new(Mutex::new(dispatcher));
        let worker = NativeHidLoop::start(
            Mock {
                hub,
                connected: true,
                fail_read: Arc::new(AtomicBool::new(false)),
            },
            Arc::clone(&dispatcher),
            Arc::new(AtomicBool::new(true)),
            SharedDisplay::default(),
            Activity::default(),
        )
        .unwrap();
        let expected = [1, 3, 3, 2].map(|step| ActionKind::StepBrightness { step });
        let deadline = Instant::now() + Duration::from_secs(3);
        while dispatcher.lock().unwrap().backend().executed.len() < expected.len() {
            assert!(Instant::now() < deadline, "too little happened");
            thread::sleep(Duration::from_millis(10));
        }
        drop(worker);
        assert_eq!(dispatcher.lock().unwrap().backend().executed, expected);
    }
    #[test]
    fn background_disconnect_cancels_sleeping_sequence_without_dispatcher_lock() {
        struct NotifyingBackend {
            started: mpsc::Sender<()>,
            recording: RecordingBackend,
        }
        impl ActionBackend for NotifyingBackend {
            fn execute(
                &mut self,
                action: &ActionKind,
            ) -> Result<hub_actions::ActionOutcome, hub_actions::ActionError> {
                self.started.send(()).unwrap();
                self.recording.execute(action)
            }
            fn release_held_keys(&mut self, keys: &[String]) {
                self.recording.release_held_keys(keys);
            }
        }
        let action = serde_json::json!({"type":"hotkey", "keys":["CTRL"]});
        let mut config = AppConfig::default_starter();
        config.profiles[0].bindings.push(Binding {
            model: ModuleModel::M4315,
            control_index: 0,
            label: "cancel test".into(),
            awaiting_import_consent: false,
            picture: None,
            hide_name: false,
            style: None,
            gesture: None,
            moved_picture: None,
            active_picture: None,
            mode: 0,
            action: serde_json::from_value(serde_json::json!({"name":"long delay", "steps":[
                {"action":action}, {"delay_ms":60000}, {"action":action} ]}))
            .unwrap(),
        });
        let mut hub = VirtualHubTransport::full_six_module_kit();
        hub.inject_input("sim-m4315-0", vec![1, 0, 1]).unwrap();
        let fail_read = Arc::new(AtomicBool::new(false));
        let (started, receive) = mpsc::channel();
        let dispatcher = Arc::new(Mutex::new(FlowDispatcher::new(
            config,
            NotifyingBackend {
                started,
                recording: RecordingBackend::default(),
            },
        )));
        let worker = NativeHidLoop::start(
            Mock {
                hub,
                connected: true,
                fail_read: Arc::clone(&fail_read),
            },
            Arc::clone(&dispatcher),
            Arc::new(AtomicBool::new(true)),
            SharedDisplay::default(),
            Activity::default(),
        )
        .unwrap();
        receive.recv_timeout(Duration::from_secs(3)).unwrap();
        fail_read.store(true, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Ok(dispatcher) = dispatcher.try_lock() {
                assert_eq!(dispatcher.backend().recording.executed.len(), 1);
                assert_eq!(dispatcher.backend().recording.released_keys.len(), 1);
                break;
            }
            assert!(
                Instant::now() < deadline,
                "disconnect did not cancel sleeping sequence"
            );
            thread::sleep(Duration::from_millis(10));
        }
        drop(worker);
    }
    #[test]
    fn empty_transport_can_stop_without_hardware() {
        let dispatcher = Arc::new(Mutex::new(FlowDispatcher::new(
            AppConfig::default_starter(),
            RecordingBackend::default(),
        )));
        let worker = NativeHidLoop::start(
            Mock {
                hub: VirtualHubTransport::full_six_module_kit(),
                connected: false,
                fail_read: Arc::new(AtomicBool::new(false)),
            },
            dispatcher,
            Arc::new(AtomicBool::new(true)),
            SharedDisplay::default(),
            Activity::default(),
        )
        .unwrap();
        drop(worker);
    }
}
