use hub_flow::AppConfig;
use hub_profiles::{
    export_verified_clean, ConsentDecision, ProfileImportInspector, RiskKind, ScanCounts,
};
use serde_json::{json, Value};

fn config(profiles: Value) -> AppConfig {
    let active = profiles[0]["id"].clone();
    serde_json::from_value(json!({
        "schema_version": 1, "revision": 3, "active_profile_id": active, "profiles": profiles,
    }))
    .unwrap()
}

fn key(index: u8, action: Value) -> Value {
    json!({ "model": "M4315", "control_index": index, "label": "Key", "action": action })
}

fn launch(program: &str, args: &[&str]) -> Value {
    json!({ "type": "launch_app", "program": program, "args": args })
}

#[test]
fn private_data_in_every_kind_of_field_is_removed() {
    // Made-up values. The word "private" marks everything that has to disappear.
    let usb = concat!("\\\\?\\hi", "d#vid_2516&pid_0199#private");
    let sequence = json!({
        "name": "from C:\\Users\\private\\x",
        "steps": [
            { "action": launch("C:\\Users\\private\\Desktop\\private\\a.exe", &["--token", "private"]) },
            { "action": { "type": "open_url", "url": "https://private:private@example.com/" } },
        ],
    });
    let original = config(json!([{
        "id": "D:\\private\\id",
        "name": "password: private",
        "match_process": "E:\\private\\game.exe",
        "bindings": [
            key(0, launch("\\\\private\\share\\b.exe", &[usb])),
            key(1, sequence),
            key(2, json!({
                "type": "external_plugin", "plugin_id": "obs", "action": "set_program_scene",
                "payload": { "scene": "Live", "password": "private" },
            })),
            key(3, json!({
                "type": "external_plugin", "plugin_id": "other", "action": "login",
                "payload": { "api_key": "private", "D:\\private\\k": ["oauth:private"] },
            })),
            key(4, json!({ "type": "switch_profile", "profile_id": "D:\\private\\id" })),
            key(5, json!({
                "type": "audio", "target": { "NamedEndpoint": "USB\\private\\0" },
                "op": "ToggleMute",
            })),
        ],
    }]));
    let before = original.clone();
    let export = export_verified_clean(&original).unwrap();
    assert_eq!(original, before);
    assert!(!export.json.contains("private"), "{}", export.json);

    let shared: Value = serde_json::from_str(&export.json).unwrap();
    let page = &shared["profiles"][0];
    assert_eq!(page["id"], "profile-1");
    assert_eq!(shared["active_profile_id"], "profile-1");
    assert_eq!(page["bindings"][4]["action"]["profile_id"], "profile-1");
    assert_eq!(page["match_process"], "<path>\\game.exe");
    assert_eq!(page["bindings"][0]["action"]["program"], "<path>\\b.exe");
    assert_eq!(
        page["bindings"][2]["action"]["payload"],
        json!({ "scene": "Live" })
    );

    let found = export.cleanup.by_final_scan;
    assert_eq!(
        found,
        ScanCounts {
            personal_paths: 5, // sequence name, match_process, two programs, a payload field name
            credentials: 5,    // page name, --token, web login, api_key, oauth
            usb_paths: 2,
        }
    );
    // Three page ids, two home paths and the OBS password.
    assert_eq!(export.cleanup.by_sanitizers, 6);
}

#[test]
fn a_clean_profile_is_unchanged_and_counts_nothing() {
    let original = config(json!([{
        "id": "stream", "name": "直播", "match_process": "obs64.exe",
        "bindings": [
            key(0, launch("C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe", &["--startstreaming"])),
            key(1, json!({ "type": "hotkey", "keys": ["Ctrl", "F13"] })),
            key(2, json!({ "type": "open_url", "url": "https://example.com/a?b=c" })),
        ],
    }]));
    let export = export_verified_clean(&original).unwrap();
    assert_eq!(export.cleanup, Default::default());
    let mut shared: AppConfig = serde_json::from_str(&export.json).unwrap();
    // The only difference: the program is marked for the next user's consent.
    assert!(shared.profiles[0].bindings[0].awaiting_import_consent);
    shared.profiles[0].bindings[0].awaiting_import_consent = false;
    assert_eq!(shared, original);
}

#[test]
fn private_ids_of_several_pages_stay_different() {
    let page = |id: &str, target: &str| {
        json!({
            "id": id, "name": "A",
            "bindings": [key(0, json!({ "type": "switch_profile", "profile_id": target }))],
        })
    };
    let original = config(json!([
        page("D:\\private\\a", "D:\\private\\b"),
        page("D:\\private\\b", "profile-1"),
        page("profile-1", "D:\\private\\a"),
    ]));
    let export = export_verified_clean(&original).unwrap();
    let shared: Value = serde_json::from_str(&export.json).unwrap();
    let pages: Vec<(&str, &str)> = shared["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let target = &p["bindings"][0]["action"]["profile_id"];
            (p["id"].as_str().unwrap(), target.as_str().unwrap())
        })
        .collect();
    assert_eq!(
        pages,
        [
            ("profile-2", "profile-3"),
            ("profile-3", "profile-1"),
            ("profile-1", "profile-2"),
        ]
    );
}

#[test]
fn an_export_can_be_imported_and_asks_again() {
    let original = config(json!([{
        "id": "a", "name": "A",
        "bindings": [key(0, launch("D:\\example\\tool.exe", &[])), key(1, launch("b", &[]))],
    }]));
    let export = export_verified_clean(&original).unwrap();
    let pending = ProfileImportInspector::default()
        .inspect(&export.json)
        .unwrap();
    let items = &pending.report().requires_consent_items;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].risks[0].kind, RiskKind::LaunchProgram);
    assert_eq!(items[0].risks[0].target, "<path>\\tool.exe");
    let approved = pending.finish(&ConsentDecision::SafeOnly).unwrap();
    assert!(approved.profiles()[0].bindings.is_empty());
}
