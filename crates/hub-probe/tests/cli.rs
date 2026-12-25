use serde_json::Value;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hub-probe"))
        .args(args)
        .output()
        .expect("CLI starts")
}

fn safe_text(output: &Output) -> String {
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    let combined =
        format!("{text}{}", String::from_utf8_lossy(&output.stderr)).to_ascii_lowercase();
    for forbidden in [
        "hid#", "vid_", "serial", "sim-m", "users\\", "/home/", "/users/",
    ] {
        assert!(
            !combined.contains(forbidden),
            "unexpected identifying metadata"
        );
    }
    text
}

#[test]
fn virtual_scan_has_six_models_dynamic_caps_and_session_ids() {
    let output = run(&["--scan", "--virtual"]);
    assert!(output.status.success());
    let scan: Value = serde_json::from_str(&safe_text(&output)).unwrap();
    assert_eq!(scan["schema_version"], 1);
    assert_eq!(scan["virtual"], true);
    assert!(scan["official_software"]["official_running"].is_boolean());
    let devices = scan["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 6);
    let mut models = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for device in devices {
        models.push(device["model"].as_str().unwrap());
        let id = device["logical_id"].as_str().unwrap();
        assert!(id.starts_with("hid-probe-"));
        assert!(ids.insert(id));
        for field in [
            "input_report_bytes",
            "output_report_bytes",
            "feature_report_bytes",
            "usage_page",
            "usage",
        ] {
            assert!(device["capabilities"][field].is_u64());
        }
    }
    models.sort_unstable();
    assert_eq!(
        models,
        ["M003K", "M005S", "M0064", "M032LE", "M131E", "M4315"]
    );
    assert_ne!(
        devices[0]["capabilities"]["output_report_bytes"],
        devices[1]["capabilities"]["output_report_bytes"]
    );
    let next: Value = serde_json::from_slice(&run(&["--scan", "--virtual"]).stdout).unwrap();
    assert_ne!(
        scan["devices"][0]["logical_id"],
        next["devices"][0]["logical_id"]
    );
}

#[test]
fn listen_emits_three_valid_json_lines_with_semantics() {
    let output = run(&["--listen", "--virtual", "--max-events", "3"]);
    assert!(output.status.success());
    let text = safe_text(&output);
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    for line in &lines {
        assert!(line["elapsed_ms"].is_u64());
        assert!(line["logical_id"]
            .as_str()
            .unwrap()
            .starts_with("hid-probe-"));
        assert!(line["model"].is_string());
        let hex = line["hex"].as_str().unwrap();
        assert_eq!(hex.len(), 2 * line["len"].as_u64().unwrap() as usize);
        assert!(hex.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert!(line["semantic"]["events"].is_array());
    }
    assert_eq!(lines[1]["semantic"]["status"], "decoded");
    let id = &lines[1]["logical_id"];
    assert_eq!(
        &lines[1]["semantic"]["events"][0]["KeyPress"]["device_id"],
        id
    );
}

#[test]
fn timeout_and_zero_event_budget_end_cleanly() {
    for args in [
        vec!["--listen", "--virtual", "--timeout-ms", "0"],
        vec!["--listen", "--virtual", "--max-events", "0"],
    ] {
        let output = run(&args);
        assert!(output.status.success());
        assert!(output.stdout.is_empty());
    }
    let start = std::time::Instant::now();
    let output = run(&[
        "--listen",
        "--virtual",
        "--max-events",
        "100",
        "--timeout-ms",
        "25",
    ]);
    assert!(output.status.success());
    assert_eq!(safe_text(&output).lines().count(), 7);
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn native_scan_is_safe_without_required_hardware() {
    let output = run(&["--scan"]);
    let text = safe_text(&output);
    // Native discovery failure is reported statically, never via OS error display.
    if output.status.success() {
        let value: Value = serde_json::from_str(&text).unwrap();
        assert!(value["devices"].is_array());
        assert_eq!(value["virtual"], false);
    } else {
        assert_eq!(
            String::from_utf8_lossy(&output.stderr).trim(),
            "hub-probe: HID scan failed"
        );
    }
}

#[test]
fn invalid_arguments_do_not_echo_user_input() {
    let output = run(&["--not-valid-SYNTHETIC-PRIVATE"]);
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("SYNTHETIC-PRIVATE"));
}

#[cfg(windows)]
mod control {
    use super::*;
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;

    /// Neither a window nor a keyboard, like a scheduled task.
    const DETACHED_PROCESS: u32 = 8;

    /// Only ever with simulated modules.
    fn control(extra: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_hub-probe"))
            .args(["--control", "--virtual"])
            .args(extra)
            .creation_flags(DETACHED_PROCESS)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        // The modules need a moment before they take instructions.
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let _ = stdin.write_all(input.as_bytes());
        std::thread::sleep(std::time::Duration::from_millis(1500));
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    #[test]
    fn a_program_without_a_window_cannot_confirm() {
        let output = control(&["--confirm"], "1234\n");
        assert!(!output.status.success() && output.stdout.is_empty());
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            error.trim(),
            "hub-probe: refused: nobody can confirm without a window"
        );
    }

    #[test]
    fn a_session_records_tests_and_gives_the_modules_back_when_stdin_ends() {
        let input = "\u{feff}record M4315 1\n\nnonsense PRIVATE\nbacklight M131E 30\n";
        let output = control(&[], input);
        assert!(output.status.success());
        let text = safe_text(&output);
        assert!(!text.contains("PRIVATE"));
        let lines: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let of =
            |kind: &str| -> Vec<&Value> { lines.iter().filter(|l| l["type"] == kind).collect() };
        assert_eq!(
            of("devices").last().unwrap()["models"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
        let reports = of("report");
        assert_eq!(reports.len(), 30);
        for (index, report) in reports.iter().enumerate() {
            assert_eq!(report["model"], "M4315");
            assert_eq!(report["semantic"]["status"], "decoded");
            let kind = ["KeyPress", "KeyRelease"][index % 2];
            let event = &report["semantic"]["events"][0][kind];
            assert_eq!(event["index"], index / 2, "{report}");
            assert!(
                report["hex"].as_str().unwrap().starts_with("0134"),
                "{index}"
            );
        }
        assert_eq!(of("recorded")[0]["reports"], 30);
        assert_eq!(of("recorded")[0]["lost"], false);
        assert_eq!(of("done").len(), 2);
        assert_eq!(of("refused")[0]["command"], "unknown");
        let end = lines.last().unwrap();
        assert_eq!(end["type"], "ended");
        assert_eq!(end["restored"].as_array().unwrap().len(), 2);
        assert!(end["failed"].as_array().unwrap().is_empty());
    }
}
