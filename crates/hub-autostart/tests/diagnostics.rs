use hub_actions::ActionKind;
use hub_autostart::{DiagnosticReport, RiskSummary};
use hub_flow::{AppConfig, Binding};
use hub_hal::{DeviceDescriptor, HidCapabilities, ModuleModel};
use hub_integrations::{DiscordAction, IntegrationAction, ObsAction};
use hub_win32::{CoexistenceMode, CoexistenceStatus};
use serde_json::Value;

/// Put into every free text of the input. None of it may come out.
const PRIVATE: &str =
    r"C:\Users\example\secret token=hunter2 \\?\usb#vid_2516&pid_0199#SERIAL42 oauth:abc";

fn device(model: ModuleModel, text: &str) -> DeviceDescriptor {
    DeviceDescriptor {
        logical_id: text.to_string(),
        model,
        display_name: text.to_string(),
        placement: None,
        capabilities: HidCapabilities {
            input_report_bytes: 64,
            output_report_bytes: 65,
            feature_report_bytes: 0,
            usage_page: 0xFF00,
            usage: 1,
        },
        simulated: false,
    }
}

fn binding(control_index: u8, action: ActionKind) -> Binding {
    Binding {
        model: ModuleModel::M4315,
        control_index,
        label: PRIVATE.to_string(),
        action: action.into(),
        awaiting_import_consent: control_index == 1,
        picture: None,
        active_picture: None,
        mode: 0,
        hide_name: false,
        style: None,
        gesture: None,
        moved_picture: None,
    }
}

fn integration(action: IntegrationAction) -> ActionKind {
    action.to_action_kind().unwrap()
}

fn config() -> AppConfig {
    let mut config = AppConfig::default_starter();
    let profile = &mut config.profiles[0];
    profile.id = PRIVATE.to_string();
    profile.name = PRIVATE.to_string();
    profile.match_process = Some(PRIVATE.to_string());
    let text = || PRIVATE.to_string();
    let launch = ActionKind::LaunchApp {
        program: text(),
        args: vec![text()],
    };
    let scene = IntegrationAction::Obs(ObsAction::SetProgramScene { scene: text() });
    let channel = DiscordAction::SelectVoiceChannel { channel_id: text() };
    let plugin = ActionKind::ExternalPlugin {
        plugin_id: text(),
        action: text(),
        payload: serde_json::json!({ PRIVATE: PRIVATE }),
    };
    let hotkey = ActionKind::Hotkey { keys: vec![text()] };
    let actions = [
        launch,
        integration(scene),
        integration(IntegrationAction::Discord(channel)),
        plugin,
        ActionKind::OpenUrl { url: text() },
        hotkey.clone(),
    ];
    profile.bindings = (0..).zip(actions).map(|(i, a)| binding(i, a)).collect();
    // The module has 15 keys, so there is no key 200.
    profile.bindings.push(binding(200, hotkey));
    config.active_profile_id = text();
    config
}

fn status(processes: &[&str]) -> CoexistenceStatus {
    CoexistenceStatus {
        official_running: !processes.is_empty(),
        detected_processes: processes.iter().map(ToString::to_string).collect(),
        recommended_mode: CoexistenceMode::OfficialSoftwareDetected,
    }
}

#[test]
fn nothing_private_gets_into_the_report() {
    let devices = [
        device(ModuleModel::M131E, PRIVATE),
        device(ModuleModel::Unknown(PRIVATE.to_string()), PRIVATE),
        device(ModuleModel::Unknown("PID_SERIAL".to_string()), PRIVATE),
        device(ModuleModel::Unknown("PID_+123".to_string()), PRIVATE),
    ];
    let report = DiagnosticReport::collect(Some(&devices), &status(&[PRIVATE]), Some(&config()));
    let shown = format!("{}{report:?}", report.to_clean_json()).to_lowercase();
    for private in [
        "users", "example", "secret", "hunter2", "usb#", "vid_", "serial", "oauth", "\\", "c:",
    ] {
        assert!(!shown.contains(private), "{private} in {shown}");
    }
    assert!(report.modules.unwrap()[1..]
        .iter()
        .all(|m| m.product_id.is_none()));
}

/// Fails when somebody adds a field that takes over a text from outside.
#[test]
fn every_text_in_the_json_is_a_known_word() {
    fn texts<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
        match value {
            Value::String(text) => found.push(text),
            Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
            Value::Object(map) => map.values().for_each(|item| texts(item, found)),
            _ => {}
        }
    }
    let devices = [
        device(ModuleModel::M4315, PRIVATE),
        device(ModuleModel::Unknown(PRIVATE.to_string()), PRIVATE),
    ];
    let report = DiagnosticReport::collect(Some(&devices), &status(&[PRIVATE]), Some(&config()));
    let json: Value = serde_json::from_str(&report.to_clean_json()).unwrap();
    let mut found = Vec::new();
    texts(&json, &mut found);
    found.sort_unstable();
    let mut expected = vec![
        "masterhub-rs",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        "M4315",
        "unknown",
    ];
    expected.sort_unstable();
    assert_eq!(found, expected);
}

#[test]
fn the_numbers_are_right() {
    let devices = [
        device(ModuleModel::M4315, "x"),
        device(ModuleModel::Unknown("PID_0ABC".to_string()), "x"),
    ];
    let processes = status(&["masterhub.exe", "masterplus.exe"]);
    let report = DiagnosticReport::collect(Some(&devices), &processes, Some(&config()));
    let modules = report.modules.unwrap();
    assert_eq!(modules[0].model, "M4315");
    assert_eq!(modules[0].capabilities, devices[0].capabilities);
    assert_eq!(modules[1].product_id, Some(0x0ABC));
    assert!(report.official_software.running);
    assert_eq!(report.official_software.programs, 2);

    let config = report.config.unwrap();
    assert_eq!((config.profiles, config.profiles_for_programs), (1, 1));
    assert_eq!((config.bindings, config.sequences), (7, 0));
    assert_eq!(config.awaiting_consent, 1);
    let expected = RiskSummary {
        everyday_keys: 1,
        risky_keys: 5,
        ignored_keys: 1,
        launch_program: 1,
        obs: 1,
        discord: 1,
        unknown_plugin: 1,
        unusual_address: 1,
        ..RiskSummary::default()
    };
    assert_eq!(config.risks, Some(expected));
}

#[test]
fn a_config_that_cannot_be_reviewed_still_gives_a_report() {
    let mut config = AppConfig::default_starter();
    config.profiles = vec![config.profiles[0].clone(); hub_profiles::MAX_IMPORT_PROFILES + 1];
    let report = DiagnosticReport::collect(Some(&[]), &status(&[]), Some(&config));
    let summary = report.config.unwrap();
    assert_eq!(summary.profiles, hub_profiles::MAX_IMPORT_PROFILES + 1);
    assert_eq!(summary.risks, None);

    let report = DiagnosticReport::collect(None, &status(&[]), None);
    assert!(report.to_clean_json().contains(r#""modules": null"#));
    assert!(report.to_clean_json().contains(r#""config": null"#));
}
