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
        style: None,
        gesture: None,
        moved_picture: None,
        active_picture: None,
        mode: 0,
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
        dial_account: None,
        dial_more: Vec::new(),
        dial_seconds: None,
        marquee_speed: None,
        key_faces: Vec::new(),
        resting: None,
        page_of: None,
        back_to_first: false,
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
    let mut cfg = cfg;
    cfg.panels.push(crate::KeyPanel {
        id: "panel-1".into(),
        name: "mine".into(),
        bindings: cfg.profiles[0].bindings.clone(),
        key_faces: Vec::new(),
    });
    cfg.boards.push(board("board-1", 1, None));
    let raw = serde_json::to_string(&cfg).unwrap();
    let imported = AppConfig::import_json(&raw).unwrap();
    assert!(imported.profiles[0].bindings[0].awaiting_import_consent);
    // Nothing that others have put aside comes along, and nothing of one's own leaves.
    assert!(imported.panels.is_empty() && cfg.export_sanitized().panels.is_empty());
    assert!(imported.boards.is_empty() && cfg.export_sanitized().boards.is_empty());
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

#[test]
fn pressing_a_knob_with_several_uses_brings_the_next() {
    let knob = |gesture: &str, mode, step| -> Binding {
        serde_json::from_value(serde_json::json!({"model": "M131E", "control_index": 0,
            "label": format!("{mode}"), "gesture": gesture, "mode": mode,
            "action": {"type": "step_brightness", "step": step}}))
        .unwrap()
    };
    let mut config = AppConfig::default_starter();
    config.profiles[0].bindings = vec![
        knob("increase", 0, 1),
        knob("press", 0, 9),
        knob("increase", 1, 2),
        knob("decrease", 1, -2),
        knob("long_press", 0, 7),
    ];
    let mut flow = FlowDispatcher::new(config.clone(), RecordingBackend::default());
    let control = ControlId {
        device_id: "dial".into(),
        model: ModuleModel::M131E,
        index: 0,
    };
    let turn = |delta| ControlEvent::EncoderRotate {
        control: control.clone(),
        delta,
    };
    let press = ControlEvent::EncoderPress(control.clone());
    let mut say = |event: &ControlEvent| flow.handle_event(event).unwrap().map(|o| o.summary);
    say(&turn(1));
    // Only the first use has nothing for this way.
    assert_eq!(say(&turn(-1)), None);
    assert_eq!(say(&press).unwrap(), "旋鈕現在是「1」");
    say(&turn(1));
    say(&turn(-1));
    assert_eq!(say(&press).unwrap(), "旋鈕現在是「0」");
    say(&turn(1));
    let long = flow.handle_gesture(&control, Gesture::LongPress);
    assert!(long.unwrap().is_some());
    let steps = [1, 2, -2, 1, 7].map(|step| ActionKind::StepBrightness { step });
    assert_eq!(flow.backend().executed, steps);

    assert_eq!(flow.knob_modes(), [(ModuleModel::M131E, 0, 0)]);
    assert!(flow.set_mode_of(&ModuleModel::M131E, 0, 1));
    assert!(!flow.set_mode_of(&ModuleModel::M131E, 0, 2));
    assert_eq!(flow.knob_modes(), [(ModuleModel::M131E, 0, 1)]);
    // Without its other use, the knob is what it was, and what is saved says nothing of uses.
    config.profiles[0].bindings.retain(|b| b.mode == 0);
    let bindings = serde_json::to_string(&config.profiles[0].bindings);
    assert!(!bindings.unwrap().contains("\"mode\""));
    let mut flow = FlowDispatcher::new(config, RecordingBackend::default());
    assert!(flow.handle_event(&press).unwrap().is_some());
    let step = ActionKind::StepBrightness { step: 9 };
    assert_eq!(flow.backend().executed, [step]);
}

#[test]
fn further_pages_of_a_set_come_and_go_with_it() {
    use hub_actions::PageStep;
    let key = |index, action: ActionKind| -> Binding {
        serde_json::from_value(serde_json::json!({"model":"M4315","control_index":index,
            "label":"","action":action}))
        .unwrap()
    };
    let go = |go| ActionKind::KeyPage { go };
    let mut config = AppConfig::default_starter();
    let mut page = |id: &str, of: Option<&str>| {
        let mut page = config.profiles[0].clone();
        page.id = id.into();
        page.page_of = of.map(Into::into);
        page.bindings = vec![
            key(0, go(PageStep::Next)),
            key(1, go(PageStep::Previous)),
            key(2, go(PageStep::First)),
            key(3, ActionKind::StepBrightness { step: 5 }),
        ];
        config.profiles.push(page);
    };
    page("second", Some("default"));
    page("obs", None);
    page("third", Some("default"));
    page("obs-2", Some("obs"));
    config.profiles[0].bindings = config.profiles[1].bindings.clone();
    config.profiles[3].match_process = Some("obs64.exe".into());
    // The rule belongs to the first page of the other set.
    config.profiles.swap(2, 3);
    config.profiles[3].match_process = Some("obs64.exe".into());
    config.profiles[2].match_process = None;
    assert!(config.pages_fit());
    assert_eq!(config.pages_of("third"), ["default", "second", "third"]);

    let mut flow = FlowDispatcher::new(config.clone(), RecordingBackend::default());
    let press = |flow: &mut FlowDispatcher<RecordingBackend>, index| {
        let id = ControlId {
            device_id: "keys".into(),
            model: ModuleModel::M4315,
            index,
        };
        let outcome = flow.handle_event(&ControlEvent::KeyPress(id));
        let text = outcome.map(|o| o.unwrap().summary).unwrap_or_default();
        (flow.active_profile_id().to_owned(), text)
    };
    let at = |id: &str, text: &str| (id.to_owned(), text.to_owned());
    assert_eq!(press(&mut flow, 0), at("second", "第 2 頁，共 3 頁"));
    assert_eq!(press(&mut flow, 0), at("third", "第 3 頁，共 3 頁"));
    assert_eq!(flow.page_number(), (3, 3));
    assert_eq!(press(&mut flow, 0), at("default", "第 1 頁，共 3 頁"));
    assert_eq!(press(&mut flow, 1).0, "third");
    assert_eq!(press(&mut flow, 2).0, "default");
    // Without the wish to go back, the page stays after another key.
    press(&mut flow, 0);
    assert_eq!(press(&mut flow, 3).0, "second");

    // A program brings its own set; its pages stay with it, and afterwards the old page is back.
    let program = Some("obs64.exe");
    assert_eq!(flow.on_foreground_process_changed(program).unwrap(), "obs");
    assert_eq!(press(&mut flow, 0).0, "obs-2");
    assert_eq!(flow.on_foreground_process_changed(program), None);
    let back = flow.on_foreground_process_changed(Some("other.exe"));
    assert_eq!(back.unwrap(), "second");

    for page in &mut config.profiles {
        page.back_to_first = true;
    }
    let mut flow = FlowDispatcher::new(config.clone(), RecordingBackend::default());
    assert_eq!(press(&mut flow, 0).0, "second");
    assert_eq!(press(&mut flow, 3).0, "default");
    assert_eq!(flow.backend().executed.len(), 1);

    // What cannot be: a page of a page, a page of nothing, more than ten.
    let mut wrong = config.clone();
    wrong.profiles[1].page_of = Some("third".into());
    assert!(!wrong.pages_fit());
    wrong.profiles[1].page_of = Some("nowhere".into());
    assert!(!wrong.pages_fit());
    let mut many = AppConfig::default_starter();
    for number in 2..=11 {
        let mut page = many.profiles[0].clone();
        page.id = number.to_string();
        page.page_of = Some("default".into());
        assert!(many.pages_fit());
        many.profiles.push(page);
    }
    assert!(!many.pages_fit());
}

#[test]
fn two_actions_on_one_key_take_turns() {
    let hotkey = |key: &str| ActionKind::Hotkey {
        keys: vec![key.into()],
    };
    let both = ActionKind::Alternate {
        first: hotkey("A").into(),
        second: hotkey("B").into(),
    };
    let mut config = AppConfig::default_starter();
    for index in 0..2 {
        let key = serde_json::json!({"model":"M4315","control_index":index,"label":"",
            "action":both});
        let key = serde_json::from_value(key).unwrap();
        config.profiles[0].bindings.push(key);
    }
    let mut flow = FlowDispatcher::new(config, RecordingBackend::default());
    for index in [0, 0, 1, 0] {
        let id = ControlId {
            device_id: "keys".into(),
            model: ModuleModel::M4315,
            index,
        };
        flow.handle_event(&ControlEvent::KeyPress(id)).unwrap();
    }
    let done = ["A", "B", "A", "A"].map(hotkey);
    assert_eq!(flow.backend().executed, done);
}

fn board(id: &str, column: i8, profile: Option<&str>) -> crate::Board {
    let seat = |model, column, row| crate::BoardSeat {
        model,
        column,
        row,
        rotation_degrees: 0,
    };
    crate::Board {
        id: id.into(),
        name: "mine".into(),
        standing: false,
        modules: vec![
            seat(ModuleModel::M4315, column, 1),
            seat(ModuleModel::M032LE, 1, 4),
        ],
        profile_id: profile.map(Into::into),
    }
}

#[test]
fn an_arrangement_brings_its_keys_once_and_does_not_insist() {
    let mut cfg = AppConfig::default_starter();
    let first = cfg.active_profile_id.clone();
    for id in ["work", "play"] {
        let mut page = cfg.profiles[0].clone();
        (page.id, page.page_of, page.match_process) = (id.into(), None, None);
        cfg.profiles.push(page);
    }
    cfg.boards = vec![
        board("a", 1, Some("work")),
        board("b", 2, Some("play")),
        board("c", 3, None),
        board("d", 4, Some("deleted")),
    ];
    let seats: Vec<_> = cfg.boards.iter().map(|b| b.modules.clone()).collect();
    let mut flow = FlowDispatcher::new(cfg, RecordingBackend::default());
    assert_eq!(flow.on_board_seen(&seats[0]).as_deref(), Some("work"));
    // The order in which the modules are listed does not matter, and what the user chooses stays.
    assert!(flow.switch_profile(&first));
    let reversed: Vec<_> = seats[0].iter().rev().cloned().collect();
    assert_eq!(flow.on_board_seen(&reversed), None);
    // One module loses contact and comes back.
    assert_eq!(flow.on_board_seen(&seats[0][..1]), None);
    assert_eq!(flow.on_board_seen(&seats[0]), None);
    assert_eq!(flow.active_profile_id(), first);
    assert_eq!(flow.on_board_seen(&seats[1]).as_deref(), Some("play"));
    // Without a set of keys, or with one that is gone, nothing changes.
    for other in [2, 3] {
        assert_eq!(flow.on_board_seen(&seats[other]), None);
        assert_eq!(flow.active_profile_id(), "play");
    }
    // Put together in a way that is not saved, and then back.
    assert_eq!(flow.on_board_seen(&seats[0]).as_deref(), Some("work"));
    let mut other = seats[0].clone();
    other[0].rotation_degrees = 180;
    assert_eq!(flow.on_board_seen(&other), None);
    assert!(flow.switch_profile(&first));
    assert_eq!(flow.on_board_seen(&seats[0]).as_deref(), Some("work"));
    // A module more is another arrangement.
    other = seats[1].clone();
    other.push(crate::BoardSeat {
        model: ModuleModel::M003K,
        ..other[0].clone()
    });
    assert_eq!(flow.on_board_seen(&other), None);
}

#[test]
fn only_possible_arrangements_are_kept_and_old_settings_still_load() {
    let good = board("a", 1, None);
    assert!(good.is_possible());
    let wrong = |edit: fn(&mut crate::Board)| {
        let mut one = good.clone();
        edit(&mut one);
        !one.is_possible()
    };
    assert!(wrong(|b| b.name = "  ".into()));
    assert!(wrong(|b| b.id.clear()));
    assert!(wrong(|b| b.modules.clear()));
    assert!(wrong(|b| b.modules[0].column = 7));
    assert!(wrong(|b| b.modules[0].row = 0));
    assert!(wrong(|b| b.modules[0].rotation_degrees = 45));
    assert!(wrong(|b| b.modules[0].model = ModuleModel::M0064));
    assert!(wrong(|b| b.modules[1].model = ModuleModel::M4315));
    let mut cfg = AppConfig::default_starter();
    let old = serde_json::to_string(&cfg).unwrap();
    assert!(!old.contains("boards"));
    assert!(serde_json::from_str::<AppConfig>(&old)
        .unwrap()
        .boards
        .is_empty());
    cfg.boards.push(good);
    let saved = serde_json::to_string(&cfg).unwrap();
    assert_eq!(serde_json::from_str::<AppConfig>(&saved).unwrap(), cfg);
}

#[test]
fn a_knob_turns_what_the_screen_dial_shows() {
    use hub_actions::PageStep;
    let page = |raw: serde_json::Value| -> Profile {
        let mut all = serde_json::json!({"id": "default", "name": "", "bindings": [
            {"model": "M003K", "control_index": 0, "label": "", "action": {"type": "dial_page", "go": "next"}}]});
        let more = raw.as_object().unwrap().clone();
        all.as_object_mut().unwrap().extend(more);
        serde_json::from_value(all).unwrap()
    };
    let mut config = AppConfig::default_starter();
    let faces = serde_json::json!({"dial": "clock", "dial_more": [{"face": "codex_usage", "account": 2}, {"face": "weather"}]});
    config.profiles = vec![page(faces)];
    let saved = serde_json::to_string(&config).unwrap();
    assert!(
        saved.contains(r#"{"face":"codex_usage","account":2}"#) && !saved.contains("dial_seconds")
    );
    let knob = ControlId {
        device_id: "k".into(),
        model: ModuleModel::M003K,
        index: 0,
    };
    let mut flow = FlowDispatcher::new(config.clone(), RecordingBackend::default());
    let now = Instant::now();
    let mut turn = |gesture| {
        let told = flow.handle_gesture(&knob, gesture);
        (told.is_ok(), flow.dial_page(now))
    };
    let seen = [
        Gesture::Increase,
        Gesture::Increase,
        Gesture::Increase,
        Gesture::Decrease,
    ]
    .map(&mut turn);
    assert_eq!(seen, [(true, 1), (true, 2), (true, 0), (true, 2)]);
    assert!(flow.backend().executed.is_empty());

    // By themselves, beginning with the one that somebody has turned to.
    config.profiles[0].dial_seconds = Some(5);
    let mut flow = FlowDispatcher::new(config.clone(), RecordingBackend::default());
    assert!(flow.show_dial_page(2) && !flow.show_dial_page(3));
    let now = Instant::now();
    let after = |seconds| flow.dial_page(now + Duration::from_secs(seconds));
    assert_eq!([0, 4, 6, 11, 16].map(after), [2, 2, 0, 1, 2]);
    let go = ActionKind::DialPage {
        go: PageStep::First,
    };
    flow.change_page(&go).unwrap();
    assert_eq!(flow.dial_page(Instant::now()), 0);

    // The accounts stay on this computer.
    let shared = config.export_sanitized();
    assert_eq!(shared.profiles[0].dial_more[0].account, None);
    for (raw, good) in [
        (serde_json::json!({}), true),
        (
            serde_json::json!({"dial": "clock", "dial_seconds": 3}),
            true,
        ),
        (
            serde_json::json!({"dial": "clock", "dial_seconds": 2}),
            false,
        ),
        (serde_json::json!({"dial_more": [{"face": "clock"}]}), false),
    ] {
        assert_eq!(page(raw).dial_is_possible(), good);
    }
    // With one thing to show there is nothing to turn.
    config.profiles = vec![page(serde_json::json!({"dial": "clock"}))];
    let mut flow = FlowDispatcher::new(config, RecordingBackend::default());
    assert!(flow.handle_gesture(&knob, Gesture::Increase).is_err());
}
