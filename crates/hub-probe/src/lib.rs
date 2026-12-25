//! Capture boundary. Never serialize transport descriptors or OS errors wholesale.
//!
//! `--scan` only lists devices. Everything that opens a real module needs a code that a person
//! types into the window, see [`consent`].
#[cfg(windows)]
mod consent;
#[cfg(windows)]
mod control;
#[cfg(windows)]
mod pattern;

use hub_hal::{DeviceDescriptor, HidTransport, ModuleModel, VirtualHubTransport};
use hub_modules::{ModuleCodec, ModuleRegistry};
use hub_win32::{OfficialSoftwareProbe, OpaqueIdHasher, Win32HidDiscovery};
use serde_json::{json, Value};
use std::io::Write;
use std::time::{Duration, Instant};

const USAGE: &str = "hub-probe --scan [--virtual]
hub-probe --listen [--virtual] [--max-events N] [--timeout-ms M]
hub-probe --control [--virtual [--confirm]] [--ended-file PATH]

--scan     lists the modules. Opens nothing for reading or writing.
--listen   prints input reports. Default limits: 1000 reports or 30000 ms.
--control  takes instructions from stdin until it ends: record, picture, backlight, light,
           status, quit.
Real modules (Windows only) are switched to software control for --listen and --control, because
they send no input otherwise, and back at the end. This asks for a code in the window first and
never works without one. No elevation required. IDs change each invocation.
--ended-file also writes the last line there, for when nobody can read the output any more.
--virtual  uses simulated modules. --confirm asks for the code even then.";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Scan,
    Listen,
    Control,
}

#[derive(Debug, PartialEq)]
struct Options {
    mode: Mode,
    virtual_hub: bool,
    confirm: bool,
    max_events: u64,
    timeout: Duration,
    ended_file: Option<std::path::PathBuf>,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, &'static str> {
        let mut args = args.into_iter();
        let mut mode = None;
        let mut virtual_hub = false;
        let mut confirm = false;
        let mut max_events = None;
        let mut timeout = None;
        let mut ended_file = None;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--scan" if mode.is_none() => mode = Some(Mode::Scan),
                "--listen" if mode.is_none() => mode = Some(Mode::Listen),
                "--control" if mode.is_none() => mode = Some(Mode::Control),
                "--virtual" if !virtual_hub => virtual_hub = true,
                "--confirm" if !confirm => confirm = true,
                "--max-events" if max_events.is_none() => {
                    max_events = Some(number(args.next())?);
                }
                "--ended-file" if ended_file.is_none() => {
                    ended_file = Some(args.next().ok_or(USAGE)?.into());
                }
                "--timeout-ms" if timeout.is_none() => timeout = Some(number(args.next())?),
                _ => return Err(USAGE),
            }
        }
        let mode = mode.ok_or(USAGE)?;
        let limited = max_events.is_some() || timeout.is_some();
        if (mode != Mode::Listen && limited)
            || (mode != Mode::Control && ended_file.is_some())
            || (confirm && (mode != Mode::Control || !virtual_hub))
        {
            return Err(USAGE);
        }
        Ok(Self {
            mode,
            virtual_hub,
            confirm,
            max_events: max_events.unwrap_or(1000),
            timeout: Duration::from_millis(timeout.unwrap_or(30_000)),
            ended_file,
        })
    }
}

fn number(value: Option<String>) -> Result<u64, &'static str> {
    value.and_then(|s| s.parse().ok()).ok_or(USAGE)
}

/// Run the CLI, exporting only an explicit metadata allowlist and sanitized reports.
pub fn run(
    args: impl IntoIterator<Item = String>,
    output: &mut impl Write,
) -> Result<(), &'static str> {
    let args: Vec<_> = args.into_iter().collect();
    if args == ["--help"] || args == ["-h"] {
        return writeln!(output, "{USAGE}").map_err(|_| "output unavailable");
    }
    let options = Options::parse(args)?;
    match options.mode {
        Mode::Scan if !options.virtual_hub => {
            let devices = Win32HidDiscovery::default().discover();
            scan(&devices.map_err(|_| "HID scan failed")?, false, output)
        }
        Mode::Scan => scan(
            &demo()?.discover().map_err(|_| "HID scan failed")?,
            true,
            output,
        ),
        Mode::Listen if options.virtual_hub => capture(&mut demo()?, &options, output),
        #[cfg(windows)]
        Mode::Listen => control::listen(&options, output),
        #[cfg(windows)]
        Mode::Control => control::run(&options, output),
        #[cfg(not(windows))]
        _ => Err("real modules and --control need Windows"),
    }
}

fn demo() -> Result<VirtualHubTransport, &'static str> {
    let mut hub = VirtualHubTransport::full_six_module_kit();
    for (id, report) in [
        ("sim-m0064-0", vec![0]),
        ("sim-m4315-0", vec![1, 0, 1]),
        ("sim-m003k-0", vec![2, 0, 1]),
        ("sim-m032le-0", vec![4, 0, 255]),
        ("sim-m131e-0", vec![3, 0, 1]),
        ("sim-m005s-0", vec![5, 0, 50]),
    ] {
        hub.inject_input(id, report)
            .map_err(|_| "demo unavailable")?;
    }
    // Continue with press/release and changing values; finite input then respects timeout.
    hub.inject_input("sim-m4315-0", vec![1, 0, 0])
        .map_err(|_| "demo unavailable")?;
    Ok(hub)
}

fn safe_model(model: &ModuleModel) -> &str {
    match model {
        ModuleModel::Unknown(_) => "Unknown",
        _ => model.as_code(),
    }
}

fn public_id(hasher: &OpaqueIdHasher, device: &DeviceDescriptor) -> String {
    // Unknown model text and even virtual descriptor IDs must never be copied out.
    hasher.logical_id(&ModuleModel::Unknown("probe".into()), &device.logical_id)
}

fn scan_device(device: &DeviceDescriptor, id: &str) -> Value {
    json!({
        "logical_id": id,
        "model": safe_model(&device.model),
        "capabilities": device.capabilities,
        "simulated": device.simulated,
    })
}

fn scan(
    devices: &[DeviceDescriptor],
    virtual_hub: bool,
    output: &mut impl Write,
) -> Result<(), &'static str> {
    let hasher = OpaqueIdHasher::with_random_session_salt();
    let devices: Vec<_> = devices
        .iter()
        .map(|d| scan_device(d, &public_id(&hasher, d)))
        .collect();
    emit(
        output,
        &json!({
            "schema_version": 1,
            "virtual": virtual_hub,
            "native_supported": cfg!(windows),
            "official_software": OfficialSoftwareProbe::scan(),
            "devices": devices,
        }),
    )
}

fn capture(
    transport: &mut dyn HidTransport,
    options: &Options,
    output: &mut impl Write,
) -> Result<(), &'static str> {
    let devices = transport.discover().map_err(|_| "HID scan failed")?;
    let hasher = OpaqueIdHasher::with_random_session_salt();
    let ids: Vec<_> = devices.iter().map(|d| public_id(&hasher, d)).collect();
    let registry = ModuleRegistry::new();
    let start = Instant::now();
    let mut count = 0;
    while count < options.max_events && start.elapsed() < options.timeout && !devices.is_empty() {
        for (device, id) in devices.iter().zip(&ids) {
            if count >= options.max_events || start.elapsed() >= options.timeout {
                break;
            }
            let report = transport.poll_input(&device.logical_id).map_err(|_| {
                "HID read failed; reconnect or close competing hardware software and retry"
            })?;
            let Some(report) = report else { continue };
            if start.elapsed() >= options.timeout {
                break;
            }
            emit(
                output,
                &report_event(device, id, &report, start.elapsed(), &registry),
            )?;
            count += 1;
        }
        std::thread::sleep(
            Duration::from_millis(1).min(options.timeout.saturating_sub(start.elapsed())),
        );
    }
    Ok(())
}

fn emit(output: &mut impl Write, value: &Value) -> Result<(), &'static str> {
    serde_json::to_writer(&mut *output, value).map_err(|_| "output unavailable")?;
    writeln!(output).map_err(|_| "output unavailable")?;
    output.flush().map_err(|_| "output unavailable")
}

/// Mask ASCII and UTF-16 ASCII text runs, including encoded paths/serial strings.
/// This is heuristic payload protection, not a claim to recognize arbitrary binary identifiers.
fn redact_text(report: &[u8]) -> (Vec<u8>, bool) {
    let mut mask = vec![false; report.len()];
    for stride in [1, 2] {
        for offset in 0..stride {
            let mut begin = offset;
            let mut cursor = offset;
            while cursor < report.len() {
                let printable = (0x20..=0x7e).contains(&report[cursor])
                    && (stride == 1 || report.get(cursor + 1) == Some(&0));
                if printable {
                    cursor += stride;
                } else {
                    if cursor - begin >= 4 * stride {
                        mask[begin..cursor].fill(true);
                    }
                    cursor += stride;
                    begin = cursor;
                }
            }
            if cursor - begin >= 4 * stride {
                mask[begin..cursor.min(report.len())].fill(true);
            }
        }
    }
    let changed = mask.iter().any(|&bit| bit);
    (
        report
            .iter()
            .zip(mask)
            .map(|(&b, hide)| if hide { 0 } else { b })
            .collect(),
        changed,
    )
}

fn report_event(
    device: &DeviceDescriptor,
    id: &str,
    report: &[u8],
    elapsed: Duration,
    registry: &ModuleRegistry,
) -> Value {
    let (safe, redacted) = redact_text(report);
    // Decode only sanitized bytes and use the public ID, never transport metadata.
    let semantic = match registry.get(&device.model) {
        Some(codec) if !redacted => decode(codec, id, &[&safe]),
        _ => json!({"status": if redacted { "redacted" } else { "unsupported" }, "events": []}),
    };
    event_line(&device.model, id, &safe, redacted, semantic, elapsed)
}

fn decode(codec: &dyn ModuleCodec, id: &str, frames: &[&[u8]]) -> Value {
    let mut events = Vec::new();
    for frame in frames {
        match codec.decode_input(id, frame) {
            Ok(more) => events.extend(more),
            Err(_) => return json!({"status": "unrecognized", "events": []}),
        }
    }
    json!({"status": "decoded", "events": events})
}

fn event_line(
    model: &ModuleModel,
    id: &str,
    safe: &[u8],
    redacted: bool,
    semantic: Value,
    elapsed: Duration,
) -> Value {
    let hex: String = safe.iter().map(|b| format!("{b:02x}")).collect();
    json!({
        "elapsed_ms": elapsed.as_millis(), "logical_id": id,
        "model": safe_model(model), "len": safe.len(), "hex": hex,
        "payload_redacted": redacted, "semantic": semantic,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_hal::DeviceCommand;

    #[test]
    fn arguments_reject_ambiguous_modes_and_unbounded_input() {
        for args in [
            vec![],
            vec!["--scan", "--listen"],
            vec!["--scan", "--max-events", "3"],
            vec!["--listen", "--timeout-ms", "-1"],
            vec!["--listen", "--max-events"],
            vec!["--control", "--max-events", "3"],
            vec!["--control", "--confirm"],
            vec!["--control", "--ended-file"],
            vec!["--listen", "--ended-file", "x"],
            vec!["--listen", "--virtual", "--confirm"],
            vec!["--listen", "--max-events", "18446744073709551616"],
        ] {
            assert!(Options::parse(args.into_iter().map(String::from)).is_err());
        }
    }

    #[test]
    fn metadata_and_payload_text_cannot_escape() {
        let mut device = demo().unwrap().discover().unwrap().remove(0);
        let secret = "SYNTHETIC-SERIAL-PRIVATE";
        device.logical_id = secret.into();
        device.display_name = secret.into();
        device.model = ModuleModel::Unknown(secret.into());
        let id = public_id(&OpaqueIdHasher::with_salt(123), &device);
        assert_ne!(id, public_id(&OpaqueIdHasher::with_salt(456), &device));
        let value = scan_device(&device, &id).to_string();
        assert!(!value.contains(secret));
        assert_eq!(scan_device(&device, &id)["model"], "Unknown");
        for report in [
            secret.as_bytes().to_vec(),
            secret.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        ] {
            let event = report_event(
                &device,
                &id,
                &report,
                Duration::ZERO,
                &ModuleRegistry::new(),
            );
            assert_eq!(event["payload_redacted"], true);
            assert!(event["hex"].as_str().unwrap().bytes().all(|b| b == b'0'));
        }
    }

    struct FailingTransport {
        fail_scan: bool,
    }

    impl HidTransport for FailingTransport {
        fn discover(&self) -> Result<Vec<DeviceDescriptor>, hub_hal::HalError> {
            if self.fail_scan {
                Err(hub_hal::HalError::DeviceNotFound(
                    "SYNTHETIC-PRIVATE".into(),
                ))
            } else {
                demo().unwrap().discover()
            }
        }
        fn poll_input(&mut self, _: &str) -> Result<Option<Vec<u8>>, hub_hal::HalError> {
            Err(hub_hal::HalError::DeviceNotFound(
                "SYNTHETIC-PRIVATE".into(),
            ))
        }
        fn send_command(&mut self, _: &str, _: &DeviceCommand) -> Result<(), hub_hal::HalError> {
            panic!("capture must never write")
        }
    }

    #[test]
    fn transport_failures_never_export_inner_error_text() {
        let options = Options::parse(["--listen".into()]).unwrap();
        for fail_scan in [false, true] {
            let mut output = Vec::new();
            let error =
                capture(&mut FailingTransport { fail_scan }, &options, &mut output).unwrap_err();
            assert!(!error.contains("SYNTHETIC-PRIVATE"));
            assert!(output.is_empty());
        }
    }

    #[test]
    fn zero_budget_never_polls_or_writes() {
        let options =
            Options::parse(["--listen".into(), "--max-events".into(), "0".into()]).unwrap();
        assert!(capture(
            &mut FailingTransport { fail_scan: false },
            &options,
            &mut Vec::new()
        )
        .is_ok());
    }

    #[test]
    fn payload_mask_handles_odd_lengths_offsets_and_keeps_lengths() {
        for size in 0..256 {
            let mut bytes = vec![0; size];
            for (index, byte) in bytes.iter_mut().enumerate() {
                if index % 2 == 1 {
                    *byte = b'A';
                }
            }
            let (masked, _) = redact_text(&bytes);
            assert_eq!(masked.len(), size);
        }
        assert_eq!(redact_text(&[1, 0, 1]), (vec![1, 0, 1], false));
    }

    #[test]
    fn malformed_reports_stay_available_and_gestures_decode() {
        let devices = demo().unwrap().discover().unwrap();
        let key = &devices[1];
        let registry = ModuleRegistry::new();
        assert_eq!(
            report_event(key, "opaque", &[255], Duration::ZERO, &registry)["semantic"]["status"],
            "unrecognized"
        );
        assert_eq!(
            report_event(key, "opaque", &[1, 0, 1], Duration::ZERO, &registry)["semantic"]
                ["status"],
            "decoded"
        );
    }
}
