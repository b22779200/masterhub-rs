//! Pure-Rust lightweight background engine for masterhub-rs.
//!
//! Runs with zero WebView/UI overhead when the settings window is closed.
//!
//! It is a program without a console window, so that nothing opens at sign-in that somebody could
//! close by mistake. What it answers in a terminal goes to the one it was started from.
#![cfg_attr(windows, windows_subsystem = "windows")]

use hub_actions::{ActionKind, MediaCommand, RecordingBackend};
use hub_flow::{AppConfig, Binding, FlowDispatcher};
use hub_hal::{HidTransport, ModuleModel, VirtualHubTransport};
use hub_modules::{ModuleCodec, StandardModuleCodec};

fn run_virtual_self_test() -> Result<(), Box<dyn std::error::Error>> {
    let mut hub = VirtualHubTransport::full_six_module_kit();
    let devices = hub.discover()?;

    let mut cfg = AppConfig::default_starter();
    cfg.profiles[0].bindings.push(Binding {
        model: ModuleModel::M4315,
        control_index: 0,
        label: "Play / Pause".to_string(),
        action: ActionKind::Media {
            command: MediaCommand::PlayPause,
        }
        .into(),
        awaiting_import_consent: false,
        picture: None,
        active_picture: None,
        mode: 0,
        hide_name: false,
        style: None,
        gesture: None,
        moved_picture: None,
    });

    hub.inject_input("sim-m4315-0", vec![0x01, 0x00, 0x01])?;
    let report = hub.poll_input("sim-m4315-0")?.ok_or("missing report")?;
    let codec = StandardModuleCodec::for_model(ModuleModel::M4315)?;
    let events = codec.decode_input("sim-m4315-0", &report)?;

    let mut dispatcher = FlowDispatcher::new(cfg, RecordingBackend::default());
    for evt in &events {
        dispatcher.handle_event(evt)?;
    }

    let summary = serde_json::json!({
        "ok": true,
        "mode": "virtual-self-test",
        "modules_detected": devices.len(),
        "actions_executed": dispatcher.backend().executed.len(),
    });
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}

fn run_diagnose() -> Result<(), Box<dyn std::error::Error>> {
    let hub = VirtualHubTransport::full_six_module_kit();
    let devices = hub.discover()?;
    let report = serde_json::json!({
        "app": "masterhub-rs",
        "privacy_scrubbed": true,
        "devices": devices,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn main() {
    let mut args: Vec<String> = std::env::args().collect();
    // The engine stays out of the terminal, whose closing would end it, unless it is asked to.
    let shown = args.iter().position(|arg| arg == "--console");
    if let Some(at) = shown {
        args.remove(at);
    }
    if shown.is_some() || args.get(1).is_none_or(|arg| arg != "--serve") {
        hub_win32::console::use_terminal();
    }
    let result = match args.get(1).map(String::as_str) {
        Some("--serve") => hub_daemon::server::serve_args(&args[2..]),
        Some("--diagnose") => run_diagnose(),
        Some("--virtual-self-test") | None => run_virtual_self_test(),
        Some(other) => {
            eprintln!("Usage: hub-daemon [--virtual-self-test | --diagnose | --serve [--console] [--tray] [--port 17890] [--mode virtual|native] [--config path] [--allow-multiple-instances]] (got: {other})");
            std::process::exit(2);
        }
    };
    if let Err(err) = result {
        eprintln!("hub-daemon error: {err}");
        std::process::exit(1);
    }
}
