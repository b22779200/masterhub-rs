use super::*;
use hub_actions::{AudioTarget, MediaCommand, RecordingBackend};
use hub_macros::{ActionSequence, CancelReason};
use std::sync::mpsc;
use std::time::Duration;

fn chord() -> ActionKind {
    ActionKind::Hotkey {
        keys: vec!["Ctrl".into(), "M".into()],
    }
}
fn press() -> ControlEvent {
    ControlEvent::KeyPress(ControlId {
        device_id: "virtual".into(),
        model: ModuleModel::M4315,
        index: 0,
    })
}
fn configured(action: impl Into<BindingAction>) -> AppConfig {
    let mut cfg = AppConfig::default_starter();
    cfg.profiles[0].bindings.push(Binding {
        model: ModuleModel::M4315,
        control_index: 0,
        label: "Test".into(),
        action: action.into(),
        awaiting_import_consent: false,
        picture: None,
        hide_name: false,
        gesture: None,
        moved_picture: None,
        active_picture: None,
    });
    cfg
}
fn page(id: &str, process: Option<&str>) -> Profile {
    Profile {
        id: id.into(),
        name: id.into(),
        match_process: process.map(str::to_string),
        bindings: vec![],
        lights: vec![],
        dial: None,
        marquee_speed: None,
        key_faces: Vec::new(),
        resting: None,
    }
}

#[test]
fn old_json_roundtrips_without_migration() {
    let raw = r#"{"schema_version":1,"revision":1,"active_profile_id":"default","profiles":[{"id":"default","name":"Default","bindings":[{"model":"M4315","control_index":0,"label":"Play","action":{"type":"media","command":"PlayPause"}}]}]}"#;
    let cfg: AppConfig = serde_json::from_str(raw).unwrap();
    assert!(matches!(
        cfg.profiles[0].bindings[0].action,
        BindingAction::Single(_)
    ));
    let mut flow = FlowDispatcher::new(cfg.clone(), RecordingBackend::default());
    assert!(flow.handle_event(&press()).unwrap().unwrap().executed);
    let value = serde_json::to_value(cfg).unwrap();
    assert_eq!(
        value["profiles"][0]["bindings"][0]["action"]["type"],
        "media"
    );
}

#[test]
fn sequences_switch_profiles_and_release_every_hotkey() {
    let sequence = ActionSequence::new(
        "multi",
        vec![
            SequenceStep::Action(chord()),
            SequenceStep::DelayMs(0),
            SequenceStep::Action(ActionKind::SwitchProfile {
                profile_id: "other".into(),
            }),
            SequenceStep::Action(chord()),
        ],
    )
    .unwrap();
    let mut cfg = configured(sequence);
    cfg.profiles.push(page("other", None));
    let mut flow = FlowDispatcher::new(cfg, RecordingBackend::default());
    assert!(flow.handle_event(&press()).unwrap().unwrap().executed);
    assert_eq!(flow.active_profile_id(), "other");
    assert_eq!(flow.backend().executed, vec![chord(), chord()]);
    assert_eq!(flow.backend().released_keys.len(), 2);
    assert_eq!(flow.last_steps().len(), 4);
    assert_eq!(flow.on_foreground_process_changed(None), None);
}

#[test]
fn missing_switch_stops_remaining_steps_and_reports_failure() {
    let sequence = ActionSequence::new(
        "multi",
        vec![
            SequenceStep::Action(ActionKind::SwitchProfile {
                profile_id: "missing".into(),
            }),
            SequenceStep::Action(chord()),
        ],
    )
    .unwrap();
    let mut flow = FlowDispatcher::new(configured(sequence), RecordingBackend::default());
    assert!(!flow.handle_event(&press()).unwrap().unwrap().executed);
    assert!(flow.backend().executed.is_empty());
    assert_eq!(flow.active_profile_id(), "default");
    assert_eq!(flow.last_steps().len(), 2);
    assert!(flow.last_steps().iter().all(|s| !s.executed));
}

#[test]
fn imports_recompute_consent_even_when_shared_file_clears_both_flags() {
    let sequence = ActionSequence::new(
        "multi",
        vec![
            SequenceStep::Action(chord()),
            SequenceStep::Action(ActionKind::LaunchApp {
                program: "example-app".into(),
                args: vec![],
            }),
        ],
    )
    .unwrap();
    let cfg = configured(sequence);
    let raw = serde_json::to_string(&cfg).unwrap();
    let imported = AppConfig::import_json(&raw).unwrap();
    assert!(imported.profiles[0].bindings[0].awaiting_import_consent);
    let mut flow = FlowDispatcher::new(imported, RecordingBackend::default());
    assert!(matches!(
        flow.handle_event(&press()),
        Err(FlowError::Action(ActionError::ConsentRequired(_)))
    ));
    assert!(flow.backend().executed.is_empty());
    let exported = cfg.export_sanitized();
    assert!(exported.profiles[0].bindings[0].awaiting_import_consent);
    // A nested sequence's consent flag also blocks a locally loaded binding.
    let seq = ActionSequence::import_json(
        r#"{"name":"shared","steps":[{"action":{"type":"launch_app","program":"example-app"}}]}"#,
    )
    .unwrap();
    let mut flow = FlowDispatcher::new(configured(seq), RecordingBackend::default());
    assert!(flow.handle_event(&press()).is_err());
    let mut flow = FlowDispatcher::new(cfg, RecordingBackend::default());
    assert!(flow.handle_event(&press()).unwrap().unwrap().executed);
}

#[test]
fn foreground_matches_filenames_case_insensitively_and_preserves_manual_intent() {
    let mut cfg = AppConfig::default_starter();
    cfg.profiles.extend([
        page("stream", Some("obs64.exe")),
        page("web", Some("chrome.exe")),
        page("manual", None),
    ]);
    let mut flow = FlowDispatcher::new(cfg, RecordingBackend::default());
    assert_eq!(
        flow.on_foreground_process_changed(Some(r"C:\Apps\OBS64.EXE")),
        Some("stream".into())
    );
    assert_eq!(flow.on_foreground_process_changed(Some("obs64.exe")), None);
    assert_eq!(
        flow.on_foreground_process_changed(Some("Chrome.exe")),
        Some("web".into())
    );
    assert_eq!(
        flow.on_foreground_process_changed(Some("unknown.exe")),
        Some("default".into())
    );
    assert!(flow.switch_profile("manual"));
    assert_eq!(
        flow.on_foreground_process_changed(Some("obs64.exe")),
        Some("stream".into())
    );
    assert_eq!(
        flow.on_foreground_process_changed(None),
        Some("manual".into())
    );
    flow.on_foreground_process_changed(Some("chrome.exe"));
    flow.switch_profile("stream");
    assert_eq!(flow.on_foreground_process_changed(None), None);
    assert_eq!(flow.active_profile_id(), "stream");
    assert!(!flow.switch_profile("missing"));
}

#[test]
fn automatic_page_that_was_selected_manually_stays_selected() {
    let mut cfg = AppConfig::default_starter();
    cfg.profiles[0].match_process = Some("obs64.exe".into());
    let mut flow = FlowDispatcher::new(cfg, RecordingBackend::default());
    assert_eq!(flow.on_foreground_process_changed(Some("obs64.exe")), None);
    assert_eq!(flow.on_foreground_process_changed(None), None);
}

#[test]
fn editing_an_automatic_page_preserves_fallback_but_explicit_selection_replaces_it() {
    let mut cfg = AppConfig::default_starter();
    cfg.profiles.push(page("stream", Some("obs64.exe")));
    let mut flow = FlowDispatcher::new(cfg.clone(), RecordingBackend::default());
    flow.on_foreground_process_changed(Some("obs64.exe"));
    cfg.active_profile_id = "stream".into();
    cfg.profiles[1].name = "Edited".into();
    flow.replace_config(cfg.clone(), false);
    assert_eq!(
        flow.on_foreground_process_changed(None),
        Some("default".into())
    );
    flow.on_foreground_process_changed(Some("obs64.exe"));
    flow.replace_config(cfg, true);
    assert_eq!(flow.on_foreground_process_changed(None), None);
    assert_eq!(flow.active_profile_id(), "stream");
}

#[test]
fn all_exported_strings_and_payload_keys_are_scrubbed_without_mutating_original() {
    let secret = "/home/example/private";
    let sequence = ActionSequence::new(
        secret,
        vec![
            SequenceStep::Action(ActionKind::ExternalPlugin {
                plugin_id: secret.into(),
                action: secret.into(),
                payload: serde_json::json!({secret: [secret, {"nested": "C:/Users/example/file"}]}),
            }),
            SequenceStep::Action(ActionKind::OpenUrl {
                url: "file:///home/example/file".into(),
            }),
        ],
    )
    .unwrap();
    let mut cfg = configured(sequence);
    cfg.profiles[0].name = secret.into();
    cfg.profiles[0].bindings[0].label = secret.into();
    let before = serde_json::to_string(&cfg).unwrap();
    let exported = serde_json::to_string(&cfg.export_sanitized()).unwrap();
    assert!(!exported.contains("example"));
    assert!(exported.contains("<user>"));
    assert_eq!(serde_json::to_string(&cfg).unwrap(), before);
    let single = configured(ActionKind::OpenUrl { url: secret.into() });
    assert!(!serde_json::to_string(&single.export_sanitized())
        .unwrap()
        .contains("example"));
}

struct SignallingBackend {
    recording: RecordingBackend,
    signal: mpsc::Sender<()>,
}
impl ActionBackend for SignallingBackend {
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        self.signal.send(()).unwrap();
        self.recording.execute(action)
    }
    fn release_held_keys(&mut self, keys: &[String]) {
        self.recording.release_held_keys(keys);
    }
}

#[test]
fn disconnect_or_preview_cancels_in_flight_sequence_without_waiting_for_dispatcher_lock() {
    for reason in [
        CancelReason::DeviceDisconnected,
        CancelReason::UserRequested,
    ] {
        let sequence = ActionSequence::new(
            "multi",
            vec![
                SequenceStep::Action(chord()),
                SequenceStep::DelayMs(60_000),
                SequenceStep::Action(ActionKind::Media {
                    command: MediaCommand::PlayPause,
                }),
            ],
        )
        .unwrap();
        let (signal, ready) = mpsc::channel();
        let mut flow = FlowDispatcher::new(
            configured(sequence),
            SignallingBackend {
                recording: RecordingBackend::default(),
                signal,
            },
        );
        let control = flow.playback_control();
        let worker = std::thread::spawn(move || {
            let result = flow.handle_event(&press()).unwrap().unwrap();
            (flow, result)
        });
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        let cancelled_at = std::time::Instant::now();
        if reason == CancelReason::DeviceDisconnected {
            control.on_device_disconnected("unrelated");
            control.on_device_disconnected("virtual");
        } else {
            control.set_mode(DispatchMode::EditingPreview);
        }
        let (mut flow, result) = worker.join().unwrap();
        assert!(cancelled_at.elapsed() < Duration::from_secs(2));
        assert!(!result.executed);
        assert_eq!(flow.backend().recording.executed.len(), 1);
        assert_eq!(flow.backend().recording.released_keys.len(), 1);
        assert!(result.summary.contains("已停止"));
        if reason == CancelReason::UserRequested {
            assert!(flow.handle_event(&press()).unwrap().is_none());
        }
    }
}

#[test]
fn sequence_limits_are_enforced_at_json_boundary() {
    let mut value = serde_json::to_value(configured(chord())).unwrap();
    value["profiles"][0]["bindings"][0]["action"] =
        serde_json::json!({"name":"invalid","steps":[{"delay_ms":60001}]});
    assert!(serde_json::from_value::<AppConfig>(value).is_err());
}

#[test]
fn a_fader_sets_the_level_where_it_stands_and_does_anything_else_once() {
    let fader = |percent| ControlEvent::FaderMove {
        control: ControlId {
            device_id: "virtual".into(),
            model: ModuleModel::M005S,
            index: 0,
        },
        percent,
    };
    let done = |action: ActionKind| {
        let mut cfg = configured(action);
        cfg.profiles[0].bindings.last_mut().unwrap().model = ModuleModel::M005S;
        let mut flow = FlowDispatcher::new(cfg, RecordingBackend::default());
        for percent in [10, 45, 46] {
            assert!(flow.handle_event(&fader(percent)).unwrap().is_some());
        }
        flow.backend().executed.clone()
    };
    let volume = |percent| ActionKind::Audio {
        target: AudioTarget::NamedApp("game.exe".into()),
        op: AudioOp::SetPercent(percent),
    };
    assert_eq!(done(volume(50)), [volume(10), volume(45), volume(46)]);
    let light = |level| ActionKind::SetBrightness { level };
    assert_eq!(done(light(50)), [light(10), light(45), light(46)]);
    assert_eq!(done(chord()).len(), 1);
}

#[test]
fn one_step_for_a_whole_knob_makes_the_screens_brighter_and_darker() {
    let step = |step| ActionKind::StepBrightness { step };
    assert_eq!(Gesture::Increase.turned(step(-10)), step(10));
    assert_eq!(Gesture::Decrease.turned(step(-10)), step(-10));
    assert_eq!(Gesture::Press.turned(step(-10)), step(-10));
}
