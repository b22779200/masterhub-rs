use hub_actions::ActionKind;
use hub_flow::{AppConfig, BindingAction, DispatchMode, FlowDispatcher};
use hub_modules::{ControlEvent, ControlId};
use hub_profiles::{
    ConflictPolicy, ConsentDecision, IgnoredReason, ImportError, ImportReviewReport, MergeResult,
    PendingImport, ProfileImportInspector, RiskKind, DEFAULT_MAX_IMPORT_BYTES, MAX_IMPORT_PROFILES,
};
use serde_json::{json, Value};

fn key(index: u8, action: Value) -> Value {
    json!({
        "model": "M4315", "control_index": index, "label": format!("K{index}"),
        "action": action, "awaiting_import_consent": false,
    })
}

fn page(id: &str, name: &str, bindings: Vec<Value>) -> Value {
    json!({ "id": id, "name": name, "bindings": bindings })
}

fn package(profiles: Vec<Value>) -> String {
    json!({ "schema_version": 1, "profiles": profiles }).to_string()
}

fn inspect(raw: &str) -> Result<PendingImport, ImportError> {
    ProfileImportInspector::default().inspect(raw)
}

fn media() -> Value {
    json!({ "type": "media", "command": "PlayPause" })
}

fn launch() -> Value {
    json!({ "type": "launch_app", "program": "tool.exe", "args": ["--fast", "a b"] })
}

fn scene() -> Value {
    json!({
        "type": "external_plugin", "plugin_id": "obs", "action": "set_program_scene",
        "payload": { "scene": "開場" },
    })
}

/// Two safe keys, a program and a sequence whose third step switches an OBS scene. Every
/// consent flag in the file says that nothing needs to be asked.
fn mixed() -> String {
    let sequence = json!({
        "name": "Start",
        "steps": [{ "action": media() }, { "delay_ms": 100 }, { "action": scene() }],
        "awaiting_import_consent": false,
    });
    package(vec![page(
        "stream",
        "直播",
        vec![
            key(0, media()),
            key(1, launch()),
            key(2, sequence),
            key(
                3,
                json!({ "type": "open_url", "url": "https://example.com/" }),
            ),
        ],
    )])
}

fn indexes(pending: PendingImport, decision: &ConsentDecision) -> (Vec<u8>, usize) {
    let approved = pending.finish(decision).unwrap();
    let kept = approved.profiles()[0].bindings.iter();
    (
        kept.map(|b| b.control_index).collect(),
        approved.skipped_count(),
    )
}

#[test]
fn forged_consent_flags_are_ignored() {
    let pending = inspect(&mixed()).unwrap();
    let report = pending.report();
    assert_eq!(report.safe_everyday_count, 2);
    assert!(report.needs_decision());
    let risks: Vec<_> = report
        .requires_consent_items
        .iter()
        .flat_map(|item| {
            item.risks
                .iter()
                .map(|risk| (item.id, risk.step, risk.kind))
        })
        .collect();
    assert_eq!(
        risks,
        [
            (0, None, RiskKind::LaunchProgram),
            (1, Some(3), RiskKind::Obs),
        ]
    );
}

#[test]
fn the_flag_of_a_safe_key_is_worked_out_too() {
    let sequence = json!({
        "name": "s", "steps": [{ "action": media() }], "awaiting_import_consent": true,
    });
    let mut single = key(0, media());
    single["awaiting_import_consent"] = true.into();
    let raw = package(vec![page("a", "A", vec![single, key(1, sequence)])]);
    let pending = inspect(&raw).unwrap();
    assert!(!pending.report().needs_decision());
    let approved = pending.finish(&ConsentDecision::SafeOnly).unwrap();
    assert_eq!(approved.profiles()[0].bindings.len(), 2);
    for binding in &approved.profiles()[0].bindings {
        assert!(!binding.awaiting_import_consent && !binding.action.awaiting_import_consent());
    }
}

#[test]
fn each_decision_keeps_the_right_keys() {
    let pending = || inspect(&mixed()).unwrap();
    let only = |ids: &[usize]| ConsentDecision::ApproveItems {
        ids: ids.iter().copied().collect(),
    };
    for (decision, expected) in [
        (ConsentDecision::ApproveAll, (vec![0, 1, 2, 3], 0)),
        (ConsentDecision::SafeOnly, (vec![0, 3], 2)),
        (only(&[]), (vec![0, 3], 2)),
        (only(&[0]), (vec![0, 1, 3], 1)),
        (only(&[1]), (vec![0, 2, 3], 1)),
        (only(&[0, 1]), (vec![0, 1, 2, 3], 0)),
    ] {
        assert_eq!(indexes(pending(), &decision), expected, "{decision:?}");
    }
    assert_eq!(
        pending().finish(&only(&[0, 2])),
        Err(ImportError::UnknownItem(2))
    );
}

#[test]
fn item_numbers_go_on_over_several_pages() {
    let raw = package(vec![
        page("a", "A", vec![key(0, launch()), key(1, media())]),
        page("b", "B", vec![key(0, media()), key(1, scene())]),
    ]);
    let decision = ConsentDecision::ApproveItems { ids: [1].into() };
    let approved = inspect(&raw).unwrap().finish(&decision).unwrap();
    let kept: Vec<Vec<u8>> = approved
        .profiles()
        .iter()
        .map(|p| p.bindings.iter().map(|b| b.control_index).collect())
        .collect();
    assert_eq!(kept, [vec![1], vec![0, 1]]);
}

#[test]
fn approved_keys_run_in_the_engine_at_once() {
    let approved = inspect(&mixed())
        .unwrap()
        .finish(&ConsentDecision::ApproveAll)
        .unwrap();
    let mine = AppConfig::default_starter();
    let merged = approved
        .merge_into(&mine, ConflictPolicy::RenameOnConflict)
        .unwrap();
    let backend = hub_actions::RecordingBackend::default();
    let mut engine = FlowDispatcher::new(merged.config, backend);
    engine.set_mode(DispatchMode::Active);
    assert!(engine.switch_profile("stream"));
    for index in 0..4 {
        let control = ControlId {
            device_id: "virtual".to_string(),
            model: hub_hal::ModuleModel::M4315,
            index,
        };
        let outcome = engine.handle_event(&ControlEvent::KeyPress(control));
        assert!(outcome.unwrap().unwrap().executed);
    }
    assert_eq!(engine.backend().executed.len(), 5);
}

#[test]
fn the_summary_names_key_action_and_target_in_both_languages() {
    let pending = inspect(&mixed()).unwrap();
    let summary = pending.report().summary();
    assert_eq!(
        summary.zh_tw,
        "2 個按鍵：安全、可直接使用。\n\
         2 個按鍵需要您同意，因為會啟動程式或操作其他軟體：\n\
         - 設定頁「直播」15 鍵面板的按鍵 2「K1」：啟動外部程式：tool.exe --fast \"a b\"\n\
         - 設定頁「直播」15 鍵面板的按鍵 3「K2」（第 3 步）：OBS：切換場景：開場"
    );
    assert_eq!(
        summary.en,
        "2 keys: safe, ready to use.\n\
         2 keys need your consent, because they start programs or control other software:\n\
         - Page \"直播\", 15-key pad, key 2 \"K1\": Starts a program: tool.exe --fast \"a b\"\n\
         - Page \"直播\", 15-key pad, key 3 \"K2\" (step 3): OBS: switches the scene: 開場"
    );
}

#[test]
fn the_report_can_be_sent_to_the_interface() {
    let pending = inspect(&mixed()).unwrap();
    let report = serde_json::to_value(pending.report()).unwrap();
    assert_eq!(
        report["requires_consent_items"][1],
        json!({
            "id": 1,
            "profile_name": "直播",
            "position": { "zh_tw": "15 鍵面板的按鍵 3", "en": "15-key pad, key 3", "text": "15 鍵面板的按鍵 3" },
            "label": "K2",
            "risks": [{
                "step": 3,
                "kind": "obs",
                "action": { "zh_tw": "OBS：切換場景", "en": "OBS: switches the scene", "text": "OBS：切換場景" },
                "target": "開場",
            }],
        })
    );
    let decision: ConsentDecision =
        serde_json::from_value(json!({ "type": "approve_items", "ids": [1] })).unwrap();
    assert_eq!(indexes(pending, &decision).0, [0, 2, 3]);
}

#[test]
fn everything_outside_everyday_control_is_listed() {
    let plugin = |id: &str, action: &str, payload: Value| json!({ "type": "external_plugin", "plugin_id": id, "action": action, "payload": payload });
    let actions = [
        (
            plugin("discord", "toggle_mute", json!({})),
            RiskKind::Discord,
        ),
        (
            plugin("streamlabs", "toggle_stream", json!({})),
            RiskKind::Streamlabs,
        ),
        (
            plugin("twitch", "run_ad", json!({ "seconds": 30 })),
            RiskKind::Twitch,
        ),
        (
            plugin("other", "x", json!({ "a": 1 })),
            RiskKind::UnknownPlugin,
        ),
        (
            plugin("obs", "format_disk", json!({})),
            RiskKind::UnknownPlugin,
        ),
        (
            json!({ "type": "open_url", "url": "file:///C:/a.exe" }),
            RiskKind::UnusualAddress,
        ),
    ];
    let keys = (0..)
        .zip(&actions)
        .map(|(i, (a, _))| key(i, a.clone()))
        .collect();
    let pending = inspect(&package(vec![page("a", "A", keys)])).unwrap();
    let report: &ImportReviewReport = pending.report();
    assert_eq!(report.safe_everyday_count, 0);
    let found: Vec<_> = report
        .requires_consent_items
        .iter()
        .map(|item| item.risks[0].kind)
        .collect();
    assert_eq!(found, actions.map(|(_, kind)| kind));
}

#[test]
fn every_day_actions_are_all_safe() {
    let actions = [
        json!({ "type": "hotkey", "keys": ["Ctrl", "C"] }),
        media(),
        json!({ "type": "audio", "target": "DefaultOutput", "op": { "StepPercent": 5 } }),
        json!({ "type": "open_url", "url": "http://example.com" }),
        json!({ "type": "switch_profile", "profile_id": "a" }),
        json!({ "type": "set_brightness", "level": 50 }),
    ];
    let count = actions.len();
    let keys = (0..).zip(actions).map(|(i, a)| key(i, a)).collect();
    let pending = inspect(&package(vec![page("a", "A", keys)])).unwrap();
    assert_eq!(pending.report().safe_everyday_count, count);
    assert!(!pending.report().needs_decision());
}

#[test]
fn a_plugin_payload_holds_only_what_the_review_shows() {
    let mut action = scene();
    action["payload"]["password"] = "made-up".into();
    let pending = inspect(&package(vec![page("a", "A", vec![key(0, action)])])).unwrap();
    let approved = pending.finish(&ConsentDecision::ApproveAll).unwrap();
    let BindingAction::Single(ActionKind::ExternalPlugin { payload, .. }) =
        &approved.profiles()[0].bindings[0].action
    else {
        panic!("not a plugin action");
    };
    assert_eq!(payload, &json!({ "scene": "開場" }));
}

#[test]
fn unusable_keys_are_left_out_and_reported() {
    let mut unknown = key(0, launch());
    unknown["model"] = json!({ "Unknown": "M9999" });
    let keys = vec![key(0, media()), key(0, launch()), key(15, media()), unknown];
    let pending = inspect(&package(vec![page("a", "A", keys)])).unwrap();
    let report = pending.report();
    assert_eq!(report.safe_everyday_count, 1);
    assert!(!report.needs_decision());
    let reasons: Vec<_> = report.ignored_items.iter().map(|i| i.reason).collect();
    assert_eq!(
        reasons,
        [
            IgnoredReason::DuplicateControl,
            IgnoredReason::UnknownControl,
            IgnoredReason::UnknownControl
        ]
    );
    assert!(report.summary().zh_tw.contains("模組「M9999」的控制項 1"));
    assert_eq!(indexes(pending, &ConsentDecision::ApproveAll), (vec![0], 0));
}

#[test]
fn broken_and_foreign_files_are_friendly_errors() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    let invalid_step = json!({ "name": "x", "steps": [{ "delay_ms": 60_001 }] });
    for (raw, expected) in [
        (
            "{\n\"schema_version\": 1,",
            ImportError::InvalidJson {
                line: 2,
                column: 20,
            },
        ),
        ("", ImportError::InvalidJson { line: 1, column: 0 }),
        ("{\"profiles\":[]}", ImportError::MissingSchemaVersion),
        (
            "{\"schema_version\":2}",
            ImportError::NewerSchemaVersion {
                found: 2,
                supported: 1,
            },
        ),
        ("[]", ImportError::InvalidStructure),
        ("{\"schema_version\":1}", ImportError::NoProfiles),
        (
            "{\"schema_version\":1,\"profiles\":[]}",
            ImportError::NoProfiles,
        ),
        (
            "{\"schema_version\":1,\"profiles\":{}}",
            ImportError::InvalidStructure,
        ),
        (
            "{\"schema_version\":1,\"profiles\":[{\"id\":7}]}",
            ImportError::InvalidStructure,
        ),
        (
            &package(vec![page(" ", "A", vec![])]),
            ImportError::InvalidStructure,
        ),
        (
            &package(vec![page("a", "A", vec![]), page("a", "B", vec![])]),
            ImportError::InvalidStructure,
        ),
        (
            &package(vec![page("a", "A", vec![key(0, invalid_step)])]),
            ImportError::InvalidStructure,
        ),
    ] {
        let error = inspect(raw).unwrap_err();
        assert_eq!(error, expected, "{raw}");
        assert!(!error.message().zh_tw.is_empty() && !error.message().en.is_empty());
    }
    assert!(matches!(
        inspect(&deep),
        Err(ImportError::InvalidJson { .. })
    ));

    let many = (0..=MAX_IMPORT_PROFILES).map(|i| page(&i.to_string(), "A", vec![]));
    assert!(matches!(
        inspect(&package(many.collect())),
        Err(ImportError::TooManyProfiles { .. })
    ));
}

#[test]
fn the_size_limit_is_checked_first() {
    let too_large = " ".repeat(DEFAULT_MAX_IMPORT_BYTES + 1);
    assert_eq!(
        inspect(&too_large).unwrap_err(),
        ImportError::TooLarge {
            actual: DEFAULT_MAX_IMPORT_BYTES + 1,
            max: DEFAULT_MAX_IMPORT_BYTES
        }
    );
    let raw = mixed();
    assert!(ProfileImportInspector::with_max_bytes(raw.len())
        .inspect(&raw)
        .is_ok());
    assert!(ProfileImportInspector::with_max_bytes(raw.len() - 1)
        .inspect(&raw)
        .is_err());
}

#[test]
fn a_single_page_and_a_byte_order_mark_are_accepted() {
    let single = json!({ "schema_version": 1, "profile": page("a", "A", vec![]) });
    let raw = format!("\u{FEFF}{single}");
    assert_eq!(inspect(&raw).unwrap().report().profile_names, ["A"]);
}

// ---- Merge ----

fn mine() -> AppConfig {
    serde_json::from_value(json!({
        "schema_version": 1, "revision": 7, "active_profile_id": "default",
        "profiles": [
            page("default", "Default", vec![key(0, media())]),
            page("mine", "Work", vec![key(1, media())]),
        ],
    }))
    .unwrap()
}

fn merge(raw: &str, policy: ConflictPolicy) -> hub_profiles::MergeOutcome {
    let approved = inspect(raw).unwrap().finish(&ConsentDecision::ApproveAll);
    approved.unwrap().merge_into(&mine(), policy).unwrap()
}

fn names(config: &AppConfig) -> Vec<(&str, &str)> {
    config
        .profiles
        .iter()
        .map(|p| (p.id.as_str(), p.name.as_str()))
        .collect()
}

fn switches_to(config: &AppConfig, page: usize) -> String {
    match &config.profiles[page].bindings[0].action {
        BindingAction::Single(ActionKind::SwitchProfile { profile_id }) => profile_id.clone(),
        other => panic!("{other:?}"),
    }
}

/// Two pages that switch to each other. The first has the user's id, the second the user's
/// name.
fn linked() -> String {
    let switch = |id: &str| json!({ "type": "switch_profile", "profile_id": id });
    package(vec![
        page("default", "Theirs", vec![key(5, switch("theirs-2"))]),
        page("theirs-2", "work", vec![key(6, switch("default"))]),
    ])
}

#[test]
fn renaming_never_changes_the_users_pages() {
    let outcome = merge(&linked(), ConflictPolicy::RenameOnConflict);
    assert_eq!(outcome.config.profiles[..2], mine().profiles[..]);
    assert_eq!(
        names(&outcome.config)[2..],
        [
            ("default-imported", "Theirs (匯入)"),
            ("theirs-2", "work (匯入)")
        ]
    );
    assert_eq!(outcome.config.active_profile_id, "default");
    assert_eq!(outcome.config.revision, 7);
    assert!(outcome
        .profiles
        .iter()
        .all(|p| p.result == MergeResult::AddedUnderNewName));
    // The pages still lead to each other, not to the user's page.
    assert_eq!(switches_to(&outcome.config, 2), "theirs-2");
    assert_eq!(switches_to(&outcome.config, 3), "default-imported");
}

#[test]
fn importing_the_same_file_again_finds_new_names() {
    let mut config = mine();
    for _ in 0..3 {
        let pending = inspect(&linked()).unwrap();
        let approved = pending.finish(&ConsentDecision::ApproveAll).unwrap();
        let outcome = approved.merge_into(&config, ConflictPolicy::RenameOnConflict);
        config = outcome.unwrap().config;
    }
    assert_eq!(
        names(&config)[4..],
        [
            ("default-imported-2", "Theirs (匯入 2)"),
            ("theirs-2-imported", "work (匯入 2)"),
            ("default-imported-3", "Theirs (匯入 3)"),
            ("theirs-2-imported-2", "work (匯入 3)"),
        ]
    );
}

#[test]
fn replacing_takes_the_place_of_the_same_id_or_name() {
    let outcome = merge(&linked(), ConflictPolicy::ReplaceExisting);
    assert_eq!(
        names(&outcome.config),
        [("default", "Theirs"), ("mine", "work")]
    );
    assert!(outcome
        .profiles
        .iter()
        .all(|p| p.result == MergeResult::Replaced));
    assert_eq!(switches_to(&outcome.config, 0), "mine");
    assert_eq!(switches_to(&outcome.config, 1), "default");
}

#[test]
fn one_page_of_the_user_is_replaced_only_once() {
    let raw = package(vec![
        page("x", "Default", vec![]),
        page("default", "Theirs", vec![]),
        page("new", "New", vec![]),
    ]);
    let outcome = merge(&raw, ConflictPolicy::ReplaceExisting);
    let results: Vec<_> = outcome.profiles.iter().map(|p| p.result).collect();
    assert_eq!(
        results,
        [
            MergeResult::AddedUnderNewName,
            MergeResult::Replaced,
            MergeResult::Added
        ]
    );
    assert_eq!(
        names(&outcome.config),
        [
            ("default", "Theirs"),
            ("mine", "Work"),
            ("x", "Default (匯入)"),
            ("new", "New"),
        ]
    );
}

#[test]
fn sequences_follow_a_renamed_page_too() {
    let sequence = json!({
        "name": "s",
        "steps": [
            { "delay_ms": 5 },
            { "action": { "type": "switch_profile", "profile_id": "default" } },
            { "action": { "type": "switch_profile", "profile_id": "elsewhere" } },
        ],
    });
    let raw = package(vec![page("default", "Theirs", vec![key(0, sequence)])]);
    let outcome = merge(&raw, ConflictPolicy::RenameOnConflict);
    let json = serde_json::to_value(&outcome.config.profiles[2].bindings[0].action).unwrap();
    assert_eq!(json["steps"][0]["delay_ms"], 5);
    assert_eq!(json["steps"][1]["action"]["profile_id"], "default-imported");
    assert_eq!(json["steps"][2]["action"]["profile_id"], "elsewhere");
}
