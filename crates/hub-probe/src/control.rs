//! The session with open modules: one line of text in, lines of JSON out.
use crate::consent::{self, Consent};
use crate::pattern::{picture, Pattern};
use crate::{decode, emit, event_line, redact_text, safe_model, Options};
use hub_cmh::{CmhTransport, ModuleKind, RawReport, SimulatedModule, Simulator};
use hub_hal::{
    display_size, light_zones, DeviceCommand, DeviceDescriptor, HalError, HidTransport,
    LightEffect, ModuleModel,
};
use hub_modules::ModuleRegistry;
use hub_win32::{console::ConsoleGuard, OfficialSoftwareProbe, OpaqueIdHasher};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(20);
const LOOK_FOR_MODULES: Duration = Duration::from_millis(250);
const LONGEST_RECORDING: u64 = 600;

const OPTIONS: hub_cmh::Options = hub_cmh::Options {
    take_control: true,
    raw_reports: true,
};

type Practice = Vec<(ModuleModel, SimulatedModule)>;

/// The only way of hub-probe to a real module.
fn open_real(_: Consent) -> Result<CmhTransport, &'static str> {
    CmhTransport::open(OPTIONS).map_err(|_| "the modules cannot be opened")
}

fn ask() -> Result<Consent, &'static str> {
    if OfficialSoftwareProbe::scan().official_running {
        return Err("refused: the official software is running; end it from its own menu first");
    }
    consent::ask()
}

fn practice() -> Result<(CmhTransport, Practice), &'static str> {
    let bus = Simulator::new();
    let modules = [
        (ModuleModel::M0064, ModuleKind::Base),
        (ModuleModel::M4315, ModuleKind::Keys15),
        (ModuleModel::M003K, ModuleKind::Knobs3),
        (ModuleModel::M032LE, ModuleKind::Rollers2),
        (ModuleModel::M131E, ModuleKind::DialDisplay),
        (ModuleModel::M005S, ModuleKind::Faders5),
    ]
    .map(|(model, kind)| {
        let module = bus.plug(kind, model.as_code());
        (model, module)
    });
    let hub = CmhTransport::simulated(bus, || false, OPTIONS)
        .map_err(|_| "the modules cannot be opened")?;
    // A simulated screen has no backlight to read before one is set.
    let started = Instant::now();
    let mut left = vec![ModuleModel::M4315, ModuleModel::M131E];
    while !left.is_empty() && started.elapsed() < Duration::from_secs(5) {
        for device in hub.discover().map_err(|_| "HID scan failed")? {
            let half = DeviceCommand::SetBacklight { percent: 50 };
            if left.contains(&device.model)
                && hub.clone().send_command(&device.logical_id, &half).is_ok()
            {
                left.retain(|model| *model != device.model);
            }
        }
        std::thread::sleep(TICK);
    }
    Ok((hub, modules.into()))
}

pub fn listen(options: &Options, output: &mut impl Write) -> Result<(), &'static str> {
    let guard = ConsoleGuard::install().map_err(|_| "the window cannot be watched")?;
    let hub = open_real(ask()?)?;
    let result = Session::new(hub.clone(), Vec::new()).listen(options, output, guard.stop());
    let released = hub.close();
    if !released.failed.is_empty() {
        return Err("a module was not given back; unplug the base and plug it in again");
    }
    result
}

pub fn run(options: &Options, output: &mut impl Write) -> Result<(), &'static str> {
    let guard = ConsoleGuard::install().map_err(|_| "the window cannot be watched")?;
    let (hub, modules) = if options.virtual_hub {
        if options.confirm {
            consent::ask()?;
        }
        practice()?
    } else {
        (open_real(ask()?)?, Vec::new())
    };
    let (send, lines) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        // Ends with stdin, and then so does the session.
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            // PowerShell can put a byte order mark in front of the first line.
            let line = line.trim_start_matches('\u{feff}');
            if !line.trim().is_empty() && send.send(line.into()).is_err() {
                break;
            }
        }
    });
    let ended_file = options.ended_file.as_deref();
    Session::new(hub, modules).run(&lines, output, ended_file, guard.stop())
}

struct Recording {
    since: Instant,
    until: Instant,
    reports: u64,
    /// Reports with bytes that do not belong there.
    damaged: u64,
    lost: bool,
}

struct Session {
    hub: CmhTransport,
    practice: Practice,
    hasher: OpaqueIdHasher,
    registry: ModuleRegistry,
    devices: Vec<DeviceDescriptor>,
    /// Every module that was open at some time. One that left still has to report its loss.
    seen: Vec<String>,
    looked: Option<Instant>,
    recording: Option<Recording>,
    /// What the backlight was before the first change.
    backlights: Vec<(String, u8)>,
    lit: Vec<(String, ModuleModel)>,
}

impl Session {
    fn new(hub: CmhTransport, practice: Practice) -> Self {
        Self {
            hub,
            practice,
            hasher: OpaqueIdHasher::with_random_session_salt(),
            registry: ModuleRegistry::new(),
            devices: Vec::new(),
            seen: Vec::new(),
            looked: None,
            recording: None,
            backlights: Vec::new(),
            lit: Vec::new(),
        }
    }

    fn listen(
        mut self,
        options: &Options,
        output: &mut impl Write,
        stop: &AtomicBool,
    ) -> Result<(), &'static str> {
        let start = Instant::now();
        let mut count = 0;
        while count < options.max_events
            && start.elapsed() < options.timeout
            && !stop.load(Ordering::Acquire)
        {
            self.look_for_modules(&mut std::io::sink())?;
            for raw in self.hub.take_raw() {
                if count < options.max_events {
                    emit(output, &self.report(&raw, start))?;
                    count += 1;
                }
            }
            if self.input_was_lost() {
                return Err("input was lost; reconnect or close competing software and retry");
            }
            std::thread::sleep(TICK.min(options.timeout.saturating_sub(start.elapsed())));
        }
        Ok(())
    }

    /// Whatever happens in between, the modules are given back at the end.
    fn run(
        mut self,
        lines: &Receiver<String>,
        output: &mut impl Write,
        ended_file: Option<&std::path::Path>,
        stop: &AtomicBool,
    ) -> Result<(), &'static str> {
        let result = self.serve(lines, output, stop);
        self.restore_settings();
        let released = self.hub.close();
        let models = |list: &[ModuleModel]| -> Vec<String> {
            list.iter().map(|m| safe_model(m).to_owned()).collect()
        };
        let line = json!({
            "type": "ended",
            "restored": models(&released.restored),
            "failed": models(&released.failed),
            "left_to_official_software": released.left_to_official_software,
        });
        // When the window is closed, whoever reads the output is gone before this is known.
        let kept = ended_file.is_none_or(|path| std::fs::write(path, line.to_string()).is_ok());
        let ended = emit(output, &line);
        if !kept {
            return Err("the result could not be written");
        }
        if !released.failed.is_empty() {
            return Err("a module was not given back; unplug the base and plug it in again");
        }
        result.and(ended)
    }

    fn serve(
        &mut self,
        lines: &Receiver<String>,
        output: &mut impl Write,
        stop: &AtomicBool,
    ) -> Result<(), &'static str> {
        while !stop.load(Ordering::Acquire) {
            self.look_for_modules(output)?;
            self.record(output)?;
            match lines.recv_timeout(TICK) {
                Ok(line) if line.trim() == "quit" => break,
                Ok(line) => {
                    let words: Vec<_> = line.split_whitespace().collect();
                    let command = known_command(&words);
                    let mut answer = match self.carry_out(&words) {
                        Ok(mut answer) => {
                            answer["type"] = json!("done");
                            answer
                        }
                        Err(reason) => json!({"type": "refused", "reason": reason}),
                    };
                    answer["command"] = json!(command);
                    emit(output, &answer)?;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.finish_recording(output)
    }

    /// Not during a recording, which nothing may disturb.
    fn look_for_modules(&mut self, output: &mut impl Write) -> Result<(), &'static str> {
        if self.recording.is_some()
            || self
                .looked
                .is_some_and(|at| at.elapsed() < LOOK_FOR_MODULES)
        {
            return Ok(());
        }
        let first = self.looked.replace(Instant::now()).is_none();
        let mut devices = self.hub.discover().map_err(|_| "HID scan failed")?;
        devices.retain(|d| self.hub.is_ready(&d.logical_id));
        if !first && devices == self.devices {
            return Ok(());
        }
        for device in &devices {
            if !self.seen.contains(&device.logical_id) {
                self.seen.push(device.logical_id.clone());
            }
        }
        self.devices = devices;
        emit(output, &device_line(&self.devices))
    }

    /// Fails once per loss. The frames themselves come with the raw reports.
    fn input_was_lost(&mut self) -> bool {
        let mut lost = false;
        for id in &self.seen {
            loop {
                match self.hub.poll_input(id) {
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(_) => lost = true,
                }
            }
        }
        lost
    }

    fn record(&mut self, output: &mut impl Write) -> Result<(), &'static str> {
        let raw = self.hub.take_raw();
        let Some(since) = self.recording.as_ref().map(|r| r.since) else {
            return Ok(());
        };
        let (mut reports, mut damaged) = (0, 0);
        for raw in raw.iter().filter(|raw| raw.at >= since) {
            let mut line = self.report(raw, since);
            line["type"] = json!("report");
            emit(output, &line)?;
            reports += 1;
            damaged += u64::from(raw.damaged);
        }
        let lost = self.input_was_lost();
        if let Some(recording) = &mut self.recording {
            recording.reports += reports;
            recording.damaged += damaged;
            recording.lost |= lost;
            if Instant::now() >= recording.until {
                return self.finish_recording(output);
            }
        }
        Ok(())
    }

    fn finish_recording(&mut self, output: &mut impl Write) -> Result<(), &'static str> {
        let Some(recording) = self.recording.take() else {
            return Ok(());
        };
        emit(
            output,
            &json!({
                "type": "recorded",
                "reports": recording.reports,
                "damaged": recording.damaged,
                "lost": recording.lost,
            }),
        )
    }

    fn report(&self, raw: &RawReport, since: Instant) -> Value {
        let id = self
            .hasher
            .logical_id(&ModuleModel::Unknown("probe".into()), &raw.logical_id);
        // A report the SDK understood is numbers only. Any other may carry text.
        let (safe, redacted) = if raw.frames.is_empty() {
            redact_text(&raw.bytes)
        } else {
            (raw.bytes.clone(), false)
        };
        let frames: Vec<&[u8]> = raw.frames.iter().map(|f| f.as_slice()).collect();
        let semantic = match self.registry.get(&raw.model) {
            _ if redacted && !raw.damaged => json!({"status": "redacted", "events": []}),
            Some(codec) => decode(codec, &id, &frames),
            None => json!({"status": "unsupported", "events": []}),
        };
        let mut semantic = semantic;
        if raw.damaged {
            // Said as it is: what is missing here was spoiled on the way, not hidden by us.
            semantic["status"] = json!("damaged");
        }
        let elapsed = raw.at.saturating_duration_since(since);
        event_line(&raw.model, &id, &safe, redacted, semantic, elapsed)
    }

    fn find(&self, model: &str) -> Result<(String, ModuleModel), &'static str> {
        self.devices
            .iter()
            .find(|d| safe_model(&d.model) == model)
            .map(|d| (d.logical_id.clone(), d.model.clone()))
            .ok_or("this module is not connected")
    }

    fn send(&mut self, id: &str, command: &DeviceCommand) -> Result<(), &'static str> {
        self.hub.send_command(id, command).map_err(reason)
    }

    fn carry_out(&mut self, words: &[&str]) -> Result<Value, &'static str> {
        match *words {
            ["record", model, seconds] => {
                let seconds = number(seconds, 1, LONGEST_RECORDING)?;
                if self.recording.is_some() {
                    return Err("already recording");
                }
                let (_, model) = self.find(model)?;
                self.hub.take_raw();
                self.input_was_lost();
                let since = Instant::now();
                self.recording = Some(Recording {
                    since,
                    until: since + Duration::from_secs(seconds),
                    reports: 0,
                    damaged: 0,
                    lost: false,
                });
                if let Some((_, module)) = self.practice.iter().find(|(m, _)| *m == model) {
                    play(module);
                }
                Ok(json!({}))
            }
            ["stop"] => {
                let recording = self.recording.as_mut().ok_or("not recording")?;
                recording.until = Instant::now();
                Ok(json!({}))
            }
            ["status", model] => {
                let (id, _) = self.find(model)?;
                let status = self.hub.status(&id).map_err(reason)?;
                let plain = |c: char| c.is_ascii_alphanumeric() || c == '.';
                let readable = status.firmware.len() <= 32 && status.firmware.chars().all(plain);
                Ok(json!({
                    "model": model,
                    "firmware": readable.then_some(status.firmware),
                    "backlight": status.backlight,
                }))
            }
            ["picture", model, slot, pattern] => {
                let (id, model) = self.find(model)?;
                let (slots, side) = display_size(&model).ok_or("this module has no screen")?;
                let pattern = match pattern {
                    "numbers" => Pattern::Numbers,
                    "colors" => Pattern::Colors,
                    "black" => Pattern::Black,
                    _ => return Err("unknown pattern"),
                };
                for slot in one_or_all(slot, slots)? {
                    let jpeg = picture(pattern, slot, slots, side).ok_or("no such picture")?;
                    self.send(&id, &DeviceCommand::ShowImage { slot, jpeg })?;
                }
                Ok(json!({}))
            }
            ["backlight", model, percent] => {
                let percent = number(percent, 1, 100)? as u8;
                let (id, _) = self.find(model)?;
                if !self.backlights.iter().any(|(known, _)| *known == id) {
                    let before = self.hub.status(&id).map_err(reason)?.backlight;
                    let before = before.ok_or("this module has no screen")?;
                    self.backlights.push((id.clone(), before.clamp(1, 100)));
                }
                self.send(&id, &DeviceCommand::SetBacklight { percent })?;
                Ok(json!({}))
            }
            ["light", model, zone, effect, ref rest @ ..] => {
                let (id, model) = self.find(model)?;
                let zones = one_or_all(zone, light_zones(&model))?;
                let effect = light_effect(effect)?;
                let (color, percent) = match *rest {
                    [] => (None, None),
                    [color] => (Some(rgb(color)?), None),
                    [color, percent] => (Some(rgb(color)?), Some(number(percent, 0, 100)? as u8)),
                    _ => return Err("unknown instruction"),
                };
                if !self.lit.iter().any(|(known, _)| *known == id) {
                    self.lit.push((id.clone(), model));
                }
                for zone in zones {
                    self.send(&id, &DeviceCommand::SetLightEffect { zone, effect })?;
                    if let Some([r, g, b]) = color {
                        self.send(&id, &DeviceCommand::SetLightColor { zone, r, g, b })?;
                    }
                    if let Some(percent) = percent {
                        self.send(&id, &DeviceCommand::SetLightBrightness { zone, percent })?;
                    }
                }
                Ok(json!({}))
            }
            _ => Err("unknown instruction"),
        }
    }

    /// Back to the backlight that was read, and to the lights a module starts with.
    fn restore_settings(&mut self) {
        for (id, percent) in std::mem::take(&mut self.backlights) {
            let _ = self.send(&id, &DeviceCommand::SetBacklight { percent });
        }
        for (id, model) in std::mem::take(&mut self.lit) {
            for zone in 0..light_zones(&model) {
                let effect = LightEffect::Rainbow;
                let percent = 100;
                let _ = self.send(&id, &DeviceCommand::SetLightEffect { zone, effect });
                let _ = self.send(&id, &DeviceCommand::SetLightBrightness { zone, percent });
            }
        }
    }
}

/// Sent again when a module comes, goes or turns out to sit somewhere else.
fn device_line(devices: &[DeviceDescriptor]) -> Value {
    let models: Vec<_> = devices.iter().map(|d| safe_model(&d.model)).collect();
    // Null while the SDK does not know the place.
    let placements: serde_json::Map<_, _> = devices
        .iter()
        .map(|d| (safe_model(&d.model).to_owned(), json!(d.placement)))
        .collect();
    json!({"type": "devices", "models": models, "placements": placements})
}

/// What was typed is never repeated, only words from here.
fn known_command(words: &[&str]) -> &'static str {
    ["record", "stop", "status", "picture", "backlight", "light"]
        .into_iter()
        .find(|known| words.first() == Some(known))
        .unwrap_or("unknown")
}

fn reason(error: HalError) -> &'static str {
    match error {
        HalError::CommandRefused(why) => why,
        _ => "the module is not connected or did not answer",
    }
}

fn number(text: &str, min: u64, max: u64) -> Result<u64, &'static str> {
    let number = text.parse().ok().filter(|n| (min..=max).contains(n));
    number.ok_or("number out of range")
}

fn one_or_all(text: &str, count: u8) -> Result<std::ops::Range<u8>, &'static str> {
    if count == 0 {
        return Err("this module has nothing to set there");
    }
    if text == "all" {
        return Ok(0..count);
    }
    let one = number(text, 0, u64::from(count) - 1)? as u8;
    Ok(one..one + 1)
}

fn rgb(text: &str) -> Result<[u8; 3], &'static str> {
    let valid = text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let value = u32::from_str_radix(text, 16).ok().filter(|_| valid);
    let [_, r, g, b] = value.ok_or("not a colour")?.to_be_bytes();
    Ok([r, g, b])
}

fn light_effect(text: &str) -> Result<LightEffect, &'static str> {
    Ok(match text {
        "off" => LightEffect::Off,
        "static" => LightEffect::Static,
        "breathing" => LightEffect::Breathing,
        "rainbow" => LightEffect::Rainbow,
        _ => return Err("unknown effect"),
    })
}

/// Stands in for the user of a simulated module: every control once.
fn play(module: &SimulatedModule) {
    let kind = module.kind();
    let press = |index| {
        module.press(index);
        module.release(index);
    };
    match kind {
        ModuleKind::Keys15 => (0..15).for_each(press),
        ModuleKind::Knobs3 => {
            for index in 0..3 {
                module.turn(index, 1);
                module.turn(index, -1);
                press(index);
            }
        }
        ModuleKind::Rollers2 => {
            module.turn(0, 1);
            module.turn(1, -1);
        }
        ModuleKind::DialDisplay => {
            module.turn(0, 1);
            press(0);
        }
        ModuleKind::Faders5 => {
            for index in 0..5 {
                module.move_fader(index, 100);
                module.move_fader(index, 0);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let (hub, practice) = practice().unwrap();
        let mut session = Session::new(hub, practice);
        let started = Instant::now();
        while session.devices.len() < 6 {
            assert!(started.elapsed() < Duration::from_secs(10));
            session.looked = None;
            session.look_for_modules(&mut Vec::new()).unwrap();
            std::thread::sleep(TICK);
        }
        session
    }

    fn module(practice: &Practice, model: ModuleModel) -> &SimulatedModule {
        &practice.iter().find(|(m, _)| *m == model).unwrap().1
    }

    fn try_line(session: &mut Session, line: &str) -> Result<Value, &'static str> {
        session.carry_out(&line.split_whitespace().collect::<Vec<_>>())
    }

    #[test]
    fn the_place_of_a_module_is_shown_when_it_is_known() {
        let mut devices = crate::demo().unwrap().discover().unwrap();
        devices.retain(|d| matches!(d.model, ModuleModel::M003K | ModuleModel::M032LE));
        let knobs = devices.iter_mut().find(|d| d.model == ModuleModel::M003K);
        knobs.unwrap().placement = Some(hub_hal::ModulePlacement {
            column: 5,
            row: -1,
            columns: 2,
            rows: 2,
            rotation_degrees: 90,
            standing: None,
        });
        let line = device_line(&devices);
        let place = &line["placements"]["M003K"];
        assert_eq!((&place["column"], &place["row"]), (&json!(5), &json!(-1)));
        assert_eq!(place["rotation_degrees"], 90);
        assert!(line["placements"]["M032LE"].is_null());
        assert_eq!(line["models"].as_array().unwrap().len(), 2);
        assert!(!line.to_string().contains("sim-"));
    }

    /// What went wrong on a real key panel: every list of the devices asked it for its name, and
    /// the key report it was about to send was gone. While recording that happened all the time.
    #[test]
    fn nothing_is_listed_while_keys_are_recorded_so_none_is_lost() {
        use std::sync::atomic::AtomicUsize;
        use std::sync::Arc;
        let (bus, lists) = (Simulator::new(), Arc::new(AtomicUsize::new(0)));
        let keys = bus.plug(ModuleKind::Keys15, "keys");
        let counted = Arc::clone(&lists);
        let list = move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(Vec::new())
        };
        let hub = CmhTransport::simulated_with_list(bus, || false, OPTIONS, list).unwrap();
        let mut session = Session::new(hub, Vec::new());
        let started = Instant::now();
        while session.devices.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(10));
            session.looked = None;
            session.look_for_modules(&mut Vec::new()).unwrap();
            std::thread::sleep(TICK);
        }
        try_line(&mut session, "record M4315 60").unwrap();

        let done = AtomicBool::new(false);
        let mut output = Vec::new();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                // The panel sends nothing if it was asked for its name in the meantime.
                let send = |report: &dyn Fn()| {
                    let before = lists.load(Ordering::SeqCst);
                    std::thread::sleep(TICK * 2);
                    if lists.load(Ordering::SeqCst) == before {
                        report();
                    }
                };
                for key in 0..15 {
                    send(&|| keys.press(key));
                    send(&|| keys.release(key));
                }
                std::thread::sleep(TICK * 5);
                done.store(true, Ordering::SeqCst);
            });
            while !done.load(Ordering::SeqCst) {
                session.look_for_modules(&mut output).unwrap();
                session.record(&mut output).unwrap();
                std::thread::sleep(TICK);
            }
        });
        session.finish_recording(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        for event in ["KeyPress", "KeyRelease"] {
            assert_eq!(text.matches(event).count(), 15, "{event}");
        }
        assert!(text.contains(r#""reports":30"#) && text.contains(r#""lost":false"#));
    }

    #[test]
    fn a_spoiled_report_is_called_that_and_its_text_stays_hidden() {
        let session = Session::new(practice().unwrap().0, Vec::new());
        let mut bytes = vec![0; 64];
        bytes[..7].copy_from_slice(&[1, 0x34, 17, 0, 2, 15, 1]);
        bytes[30..32].copy_from_slice(&[0x26, 3]);
        for (index, letter) in "SYNTHETIC".bytes().enumerate() {
            bytes[32 + 2 * index] = letter;
        }
        let since = Instant::now();
        let mut raw = RawReport {
            logical_id: "any".into(),
            model: ModuleModel::M4315,
            at: since,
            bytes,
            frames: Vec::new(),
            damaged: true,
        };
        let line = session.report(&raw, since);
        assert_eq!(line["semantic"]["status"], "damaged");
        assert_eq!(line["payload_redacted"], true);
        assert!(!line["hex"].as_str().unwrap().contains("53"));
        // The keys in front of it could still be read.
        raw.frames.push([1, 0, 1]);
        let line = session.report(&raw, since);
        assert_eq!(line["semantic"]["status"], "damaged");
        assert_eq!(line["semantic"]["events"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn nothing_off_the_list_is_carried_out() {
        let mut session = session();
        for line in [
            "",
            "firmware M4315",
            "update M4315",
            "reset M4315",
            "raw M4315 03 3a 01",
            "store M003K",
            "picture M4315 15 numbers",
            "picture M4315 0 C:/file.jpg",
            "picture M003K 0 numbers",
            "picture M9999 0 numbers",
            "backlight M4315 0",
            "backlight M4315 101",
            "backlight M4315 -1",
            "backlight M003K 50",
            "light M4315 all static ff0000",
            "light M032LE all static ff0000",
            "light M003K 3 static ff0000",
            "light M003K all static red",
            "light M003K all static +f0000",
            "light M003K all static ff0000 101",
            "light M003K all static ff0000 50 save",
            "light M003K all store ff0000",
            "record M4315 0",
            "record M4315 601",
            "stop",
        ] {
            assert!(try_line(&mut session, line).is_err(), "{line}");
        }
        for (_, module) in &session.practice {
            assert!(module.pictures().is_empty() && module.led_commands().is_empty());
        }
    }

    #[test]
    fn settings_go_back_to_what_they_were_and_the_screens_too() {
        let mut session = session();
        let practice = std::mem::take(&mut session.practice);
        let keys = module(&practice, ModuleModel::M4315);
        let knobs = module(&practice, ModuleModel::M003K);
        let backlight =
            |session: &mut Session| try_line(session, "status M4315").unwrap()["backlight"].clone();
        let before = backlight(&mut session);
        for line in ["backlight M4315 20", "backlight M4315 10"] {
            try_line(&mut session, line).unwrap();
        }
        assert_eq!(backlight(&mut session), 10);
        assert_eq!(before, 50);
        try_line(&mut session, "picture M4315 all numbers").unwrap();
        assert_eq!(keys.pictures().len(), 15);
        try_line(&mut session, "light M003K all static ff0000 40").unwrap();
        assert_eq!(knobs.led_commands().len(), 9);

        session.restore_settings();
        assert_eq!(backlight(&mut session), before);
        assert_eq!(knobs.led_commands().len(), 9 + 6);
        assert!(knobs.led_commands().iter().all(|c| !c.persist));
        assert!(keys.in_software_mode());
        // The caller is gone: nothing can be printed any more, and stdin has ended.
        struct Gone;
        impl Write for Gone {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let (_, lines) = std::sync::mpsc::channel();
        let file = std::env::temp_dir().join(format!("hub-probe-ended-{}", std::process::id()));
        let result = session.run(&lines, &mut Gone, Some(&file), &AtomicBool::new(false));
        assert!(result.is_err());
        let ended: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(ended["restored"].as_array().unwrap().len(), 2);
        assert!(ended["failed"].as_array().unwrap().is_empty());
        assert!(!keys.in_software_mode());
    }
}
