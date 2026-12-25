//! The thread that owns the open modules.
use crate::transport::{
    not_ready, DeviceStatus, Options, RawReport, Released, Request, Shared, Slot, Work, MAX_FRAMES,
};
use cmh_sdk::{
    Deck, DeckEvent, DeckOptions, InputEvent, LedMode, Manager, Module, ModuleInfo, ModuleKind,
};
use hub_hal::{DeviceCommand, HalError, LightEffect, ModuleModel, ModulePlacement};
use hub_win32::Win32HidDiscovery;
use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How old the answer whether the official software runs may be.
const GATE_AGE: Duration = Duration::from_millis(500);
const POLL: Duration = Duration::from_millis(200);
const RETRY: Duration = Duration::from_secs(1);
/// The SDK reads the USB strings of every module whenever it lists them, and the key panel loses
/// input while it is asked for one. So the SDK waits for Windows to announce a change instead of
/// listing them every second, and only looks this often by itself.
const RESCAN: Duration = Duration::from_secs(60 * 60);
/// How often our own list, which asks nothing of the modules, is compared with what is open.
const COMPARE: Duration = Duration::from_secs(1);
/// How long a listed module may stay closed before Windows is taken to have announced nothing.
const OVERLOOKED: Duration = Duration::from_secs(5);

pub(crate) enum Source {
    Hardware,
    #[cfg(feature = "simulator")]
    Simulated(cmh_sdk::simulator::Simulator),
}

/// Knows whether the official software runs. Looking costs a list of all programs.
pub(crate) struct Gate {
    official: Box<dyn Fn() -> bool + Send + Sync>,
    last: Mutex<Option<(Instant, bool)>>,
}
impl Gate {
    pub fn new(official: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self {
            official: Box::new(official),
            last: Mutex::new(None),
        }
    }
    fn closed(&self, max_age: Duration) -> bool {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        match *last {
            Some((at, closed)) if at.elapsed() < max_age => closed,
            _ => {
                let closed = (self.official)();
                *last = Some((Instant::now(), closed));
                closed
            }
        }
    }
}

pub(crate) struct Worker {
    pub source: Source,
    pub gate: Arc<Gate>,
    pub options: Options,
    pub names: Win32HidDiscovery,
    pub shared: Arc<Shared>,
    pub requests: mpsc::Receiver<Request>,
}

impl Worker {
    pub fn run(self) {
        let mut patience = OVERLOOKED;
        while !self.shared.stop.load(Ordering::Acquire) {
            if self.gate.closed(GATE_AGE) {
                self.refuse_for(POLL, "the official software is running");
            } else if let Ok(deck) = self.open_deck() {
                let overlooked = Session {
                    worker: &self,
                    deck,
                    unconfirmed: Vec::new(),
                    refused: Vec::new(),
                    give_back: self.options.take_control,
                }
                .run(Overlooked::new(patience));
                // Should opening everything again not help, it is tried less and less often.
                patience = if overlooked { patience * 2 } else { OVERLOOKED };
            } else {
                self.refuse_for(RETRY, "Windows cannot list the modules");
            }
        }
    }

    fn open_deck(&self) -> cmh_sdk::Result<Deck> {
        let gate = Arc::clone(&self.gate);
        let options = deck_options(self.options)
            // Asked before every module that would be opened, so none is taken from the official
            // software that has just been started.
            .filter(move |_| !gate.closed(GATE_AGE));
        match &self.source {
            Source::Hardware => Deck::with_options(options),
            #[cfg(feature = "simulator")]
            Source::Simulated(bus) => Ok(bus.deck(options)),
        }
    }

    fn refuse_for(&self, time: Duration, why: &'static str) {
        let until = Instant::now() + time;
        while !self.shared.stop.load(Ordering::Acquire) {
            let left = until.saturating_duration_since(Instant::now());
            // Short steps, because nothing wakes this wait when the program ends.
            match self.requests.recv_timeout(left.min(POLL)) {
                Ok(request) => {
                    let _ = request.reply.send(Err(not_ready(why)));
                }
                Err(_) if left <= POLL => return,
                Err(_) => {}
            }
        }
    }

    fn id(&self, info: &ModuleInfo) -> String {
        self.id_of(&info.interface)
    }

    fn id_of(&self, interface: &cmh_sdk::HidInterface) -> String {
        let path = interface.path.to_string_lossy();
        self.names.logical_id(&model(interface.kind), &path)
    }
}

fn deck_options(options: Options) -> DeckOptions {
    DeckOptions::default()
        .software_mode(options.take_control)
        .raw_reports(options.raw_reports)
        .device_events(true)
        .rescan_interval(RESCAN)
}

/// Notices when Windows did not announce a module.
struct Overlooked {
    patience: Duration,
    since: Option<Instant>,
}
impl Overlooked {
    fn new(patience: Duration) -> Self {
        Self {
            patience,
            since: None,
        }
    }
    /// `missing`: whether a module is listed that is neither open nor known to refuse.
    fn check(&mut self, missing: bool, now: Instant) -> bool {
        if !missing {
            self.since = None;
            return false;
        }
        now.duration_since(*self.since.get_or_insert(now)) >= self.patience
    }
}

/// The time between opening the modules and giving them back, which also happens on a panic.
struct Session<'a> {
    worker: &'a Worker,
    deck: Deck,
    /// Modules with a screen that did not confirm software control. They may have switched.
    unconfirmed: Vec<cmh_sdk::HidInterface>,
    /// Modules that could not be opened. The SDK keeps trying.
    refused: Vec<String>,
    give_back: bool,
}

impl Session<'_> {
    /// Whether it ended because a module was overlooked.
    fn run(mut self, mut overlooked: Overlooked) -> bool {
        let worker = self.worker;
        let mut compare = Instant::now();
        worker.shared.lock().waker = Some(self.deck.waker());
        while !worker.shared.stop.load(Ordering::Acquire) {
            if worker.gate.closed(GATE_AGE) {
                // The official software sets the modules up itself. A command now would undo that.
                self.give_back = false;
                return false;
            }
            if matches!(worker.source, Source::Hardware) && compare <= Instant::now() {
                compare = Instant::now() + COMPARE;
                if overlooked.check(self.misses_a_module(), Instant::now()) {
                    return true;
                }
            }
            match self.deck.poll(POLL) {
                Ok(events) => self.take(events),
                Err(_) => std::thread::sleep(POLL),
            }
            while let Ok(request) = worker.requests.try_recv() {
                let result = if request.deadline <= Instant::now() {
                    Err(not_ready("the command came too late"))
                } else if worker.gate.closed(answer_age(&request.work)) {
                    Err(not_ready("the official software is running"))
                } else {
                    self.carry_out(&request)
                };
                let _ = request.reply.send(result);
            }
        }
        false
    }

    fn misses_a_module(&self) -> bool {
        let Ok(listed) = self.worker.names.discover() else {
            return false;
        };
        let open: Vec<_> = self.deck.modules().map(|i| self.worker.id(i)).collect();
        listed.iter().any(|device| {
            !matches!(device.model, ModuleModel::Unknown(_))
                && !open.contains(&device.logical_id)
                && !self.refused.contains(&device.logical_id)
        })
    }

    fn take(&mut self, events: Vec<DeckEvent>) {
        let worker = self.worker;
        let mut state = worker.shared.lock();
        // Where the faders stand when they are connected is not something the user did.
        let mut resting: Vec<(String, u8)> = Vec::new();
        for event in events {
            match event {
                DeckEvent::Connected(info) => {
                    let id = worker.id(&info);
                    self.unconfirmed.retain(|i| i.path != info.interface.path);
                    self.refused.retain(|refused| *refused != id);
                    if info.kind == ModuleKind::Faders5 {
                        resting.push((id.clone(), 5));
                    }
                    let lost = state.slots.get(&id).is_some_and(|old| old.lost);
                    let slot = Slot {
                        model: model(info.kind),
                        placement: place(&info),
                        open: true,
                        lost,
                        frames: VecDeque::new(),
                    };
                    state.slots.insert(id, slot);
                }
                DeckEvent::Relocated(info) => {
                    if let Some(slot) = state.slots.get_mut(&worker.id(&info)) {
                        slot.placement = place(&info);
                    }
                }
                DeckEvent::Disconnected(info) => {
                    if let Some(slot) = state.slots.get_mut(&worker.id(&info)) {
                        slot.open = false;
                        slot.lost = true;
                    }
                }
                DeckEvent::RawInput {
                    id,
                    kind,
                    report,
                    at,
                    ..
                } => {
                    if let Some(info) = self.deck.info(&id) {
                        let logical_id = worker.id(info);
                        state.keep_raw(RawReport {
                            damaged: has_a_tail(&report),
                            logical_id,
                            model: model(kind),
                            at,
                            bytes: report,
                            frames: Vec::new(),
                        });
                    }
                }
                DeckEvent::Input {
                    id,
                    kind,
                    event,
                    at,
                    ..
                } => {
                    let Some(id) = self.deck.info(&id).map(|info| worker.id(info)) else {
                        continue;
                    };
                    if let InputEvent::AnalogChanged { .. } = event {
                        if let Some((_, left)) = resting.iter_mut().find(|(r, _)| *r == id) {
                            if *left > 0 {
                                *left -= 1;
                                continue;
                            }
                        }
                    }
                    if let InputEvent::OrientationChanged { upright } = event {
                        state.posture.report(upright, Instant::now());
                    }
                    let Some(frame) = frame(kind, event) else {
                        continue;
                    };
                    if let Some(raw) = state.raw.back_mut() {
                        if raw.logical_id == id && raw.at == at {
                            raw.frames.push(frame);
                        }
                    }
                    if let Some(slot) = state.slots.get_mut(&id) {
                        if slot.frames.len() < MAX_FRAMES {
                            slot.frames.push_back(frame);
                        } else {
                            slot.lost = true;
                        }
                    }
                }
                // After a loss the SDK reports what is held now, so only the wheel steps in the
                // gap are gone. An unreadable report may have been the release of a key.
                DeckEvent::Undecodable { id, at, .. } => {
                    let id = self.deck.info(&id).map(|info| worker.id(info));
                    if let Some(raw) = state.raw.back_mut() {
                        raw.damaged |= Some(&raw.logical_id) == id.as_ref() && raw.at == at;
                    }
                    if let Some(slot) = id.and_then(|id| state.slots.get_mut(&id)) {
                        slot.lost = true;
                    }
                }
                DeckEvent::OpenFailed { interface, .. } => {
                    self.refused.push(worker.id_of(&interface));
                    if interface.kind.capabilities().display.is_some() {
                        self.unconfirmed.push(interface);
                    }
                }
                DeckEvent::OpenFailedLeft { interface, .. } => {
                    let id = worker.id_of(&interface);
                    self.refused.retain(|refused| *refused != id);
                    self.unconfirmed.retain(|i| i.path != interface.path);
                }
                _ => {}
            }
        }
    }

    fn carry_out(&self, request: &Request) -> Result<Option<DeviceStatus>, HalError> {
        let module = self
            .deck
            .modules()
            .find(|info| self.worker.id(info) == request.logical_id)
            .and_then(|info| self.deck.module(&info.id))
            .ok_or_else(|| not_ready("the module is not connected"))?;
        match &request.work {
            Work::Command(command) => {
                // Checked here again: this is the last stop before the wire.
                command.check(&model(module.kind()))?;
                send(module, command).map(|()| None)
            }
            Work::Status => {
                let screen = module.kind().capabilities().display.is_some();
                Ok(Some(DeviceStatus {
                    firmware: module.firmware().map_err(failed)?.version,
                    backlight: screen
                        .then(|| module.display_brightness())
                        .transpose()
                        .map_err(failed)?,
                }))
            }
        }
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        let mut released = Released::default();
        if self.give_back && self.worker.gate.closed(Duration::ZERO) {
            released.left_to_official_software = true;
        } else if self.give_back {
            let mut note = |kind, result: cmh_sdk::Result<()>| match result {
                Ok(()) => released.restored.push(model(kind)),
                Err(_) => released.failed.push(model(kind)),
            };
            for info in self.deck.modules() {
                if info.kind.capabilities().display.is_some() {
                    if let Some(module) = self.deck.module(&info.id) {
                        note(info.kind, module.set_software_mode(false));
                    }
                }
            }
            if let (Source::Hardware, false) = (&self.worker.source, self.unconfirmed.is_empty()) {
                for interface in &self.unconfirmed {
                    let give_back = || {
                        let mut manager = Manager::new()?;
                        manager.refresh()?;
                        manager.open_interface(interface)?.set_software_mode(false)
                    };
                    note(interface.kind, give_back());
                }
            }
        } else {
            released.left_to_official_software = self.worker.options.take_control;
        }
        let mut state = self.worker.shared.lock();
        for slot in state.slots.values_mut() {
            slot.lost |= slot.open;
            slot.open = false;
        }
        state.waker = None;
        state.released = released;
    }
}

/// The only place where something is sent to a module on request.
/// How old the answer whether the official software runs may be for this. A film sends
/// pictures many times a second, and looking each time takes longer than sending them.
fn answer_age(work: &Work) -> Duration {
    match work {
        Work::Command(DeviceCommand::ShowImage { .. }) => GATE_AGE,
        _ => Duration::ZERO,
    }
}

fn send(module: &Module, command: &DeviceCommand) -> Result<(), HalError> {
    match command {
        DeviceCommand::ShowImage { slot, jpeg } => module.set_image(*slot, jpeg),
        DeviceCommand::SetBacklight { percent } => module.set_display_brightness(*percent),
        DeviceCommand::SetLightEffect { zone, effect } => module.set_led_mode(*zone, led(*effect)),
        DeviceCommand::SetLightColor { zone, r, g, b } => module.set_led_color(*zone, *r, *g, *b),
        DeviceCommand::SetLightBrightness { zone, percent } => {
            module.set_led_brightness(*zone, *percent)
        }
    }
    .map_err(failed)
}

/// Fixed texts only: the texts of the SDK can name a device.
fn failed(error: cmh_sdk::Error) -> HalError {
    match error {
        cmh_sdk::Error::InvalidArgument(_) | cmh_sdk::Error::Unsupported { .. } => {
            HalError::CommandRefused("the module cannot take this")
        }
        _ => not_ready("the module did not take the command"),
    }
}

pub(crate) fn led(effect: LightEffect) -> LedMode {
    match effect {
        LightEffect::Off => LedMode::Off,
        LightEffect::Static => LedMode::Static,
        LightEffect::Breathing => LedMode::Breathing,
        LightEffect::Strobe => LedMode::Strobe,
        LightEffect::Cycling => LedMode::Cycling,
        LightEffect::Random => LedMode::Random,
        LightEffect::Wave => LedMode::Wave,
        LightEffect::Water => LedMode::Water,
        LightEffect::Rainbow => LedMode::Rainbow,
    }
}

pub(crate) fn model(kind: ModuleKind) -> ModuleModel {
    Win32HidDiscovery::classify_product_id(kind.product_id())
}

/// Whether anything follows the payload, whose length is in the third and fourth byte. Modules fill
/// their reports with zeros.
fn has_a_tail(report: &[u8]) -> bool {
    let [_, _, low, high, rest @ ..] = report else {
        return false;
    };
    let length = usize::from(u16::from_le_bytes([*low, *high]));
    rest.iter().skip(length).any(|byte| *byte != 0)
}

fn place(info: &ModuleInfo) -> Option<ModulePlacement> {
    info.placement.map(|p| ModulePlacement {
        column: p.column,
        row: p.row,
        columns: p.columns,
        rows: p.rows,
        rotation_degrees: p.rotation.degrees(),
        standing: None,
    })
}

/// The normalized frame `[event, control, value]` of `hub-modules`.
///
/// The SDK counts the rollers from the right and turns them positive towards the user. Here the
/// left one comes first, like every other control, and up is positive.
fn frame(kind: ModuleKind, event: InputEvent) -> Option<[u8; 3]> {
    let button = if kind == ModuleKind::Keys15 { 1 } else { 3 };
    Some(match event {
        InputEvent::ButtonDown { index } => [button, index, 1],
        InputEvent::ButtonUp { index } => [button, index, 0],
        InputEvent::EncoderDelta { index, delta } if kind == ModuleKind::Rollers2 => {
            [4, 1u8.checked_sub(index)?, delta.wrapping_neg() as u8]
        }
        InputEvent::EncoderDelta { index, delta } => [2, index, delta as u8],
        InputEvent::AnalogChanged { index, value } => [5, index, value],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmh_sdk::protocol::{feature, image, led as light};
    use cmh_sdk::Capabilities;

    /// Report type, report ID and command byte of everything that may be written, per family.
    fn allowed(kind: ModuleKind) -> &'static [(char, u8, u8)] {
        match kind {
            ModuleKind::Keys15 => &[('f', 3, 0x3a), ('f', 3, 0x34), ('o', 2, 0x36)],
            ModuleKind::DialDisplay => &[('f', 3, 0x49), ('f', 3, 0x44), ('o', 2, 0x45)],
            ModuleKind::Base | ModuleKind::Knobs3 | ModuleKind::Faders5 => {
                &[('o', 2, 0x2c), ('o', 2, 0x2d), ('o', 2, 0x2e)]
            }
            _ => &[],
        }
    }

    /// What `docs/protocol/README.md` of the SDK lists as firmware, factory and storage commands.
    fn destructive(kind: ModuleKind) -> &'static [(char, u8, u8)] {
        match kind {
            ModuleKind::Keys15 => &[
                ('o', 2, 0x34),
                ('o', 2, 0x38),
                ('f', 3, 0x35),
                ('f', 3, 0x39),
                ('f', 3, 0x3c),
                ('f', 3, 0x3d),
                ('f', 3, 0x3e),
            ],
            // The dial numbers its commands on its own; every one that is not allowed counts.
            ModuleKind::DialDisplay => &[],
            _ => &[
                ('o', 2, 0x2a),
                ('o', 2, 0x2b),
                ('o', 2, 0x31),
                ('o', 2, 0x49),
                ('o', 2, 0x4a),
            ],
        }
    }

    const EFFECTS: [LightEffect; 9] = [
        LightEffect::Off,
        LightEffect::Static,
        LightEffect::Breathing,
        LightEffect::Strobe,
        LightEffect::Cycling,
        LightEffect::Random,
        LightEffect::Wave,
        LightEffect::Water,
        LightEffect::Rainbow,
    ];

    fn jpeg(side: u16) -> Vec<u8> {
        let [high, low] = side.to_be_bytes();
        let mut bytes = vec![0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, high, low, high, low, 3];
        bytes.extend([1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]);
        bytes.resize(5000, 0);
        bytes.extend([0xff, 0xd9]);
        bytes
    }

    /// The bytes that the SDK writes for every command and every value of it.
    fn everything_that_can_be_written(kind: ModuleKind) -> Vec<(char, Vec<u8>)> {
        let mut out = Vec::new();
        for on in [true, false] {
            out.extend(feature::software_mode_report(kind, on).map(|r| ('f', r.to_vec())));
        }
        let model = model(kind);
        for n in 0..=u8::MAX {
            let mut commands = vec![
                DeviceCommand::SetBacklight { percent: n },
                DeviceCommand::ShowImage {
                    slot: n,
                    jpeg: jpeg(if kind == ModuleKind::DialDisplay {
                        240
                    } else {
                        72
                    }),
                },
                DeviceCommand::SetLightColor {
                    zone: n,
                    r: 255,
                    g: n,
                    b: 1,
                },
            ];
            for zone in 0..6 {
                commands.push(DeviceCommand::SetLightBrightness { zone, percent: n });
            }
            commands
                .extend(EFFECTS.map(|effect| DeviceCommand::SetLightEffect { zone: n, effect }));
            for command in commands {
                if command.check(&model).is_err() {
                    continue;
                }
                match command {
                    DeviceCommand::SetBacklight { percent } => {
                        let report = feature::display_brightness_report(kind, percent).unwrap();
                        assert_ne!(report[2], 0);
                        out.push(('f', report.to_vec()));
                    }
                    DeviceCommand::ShowImage { slot, jpeg } => {
                        let reports = image::image_reports(kind, slot, &jpeg).unwrap();
                        out.extend(reports.map(|r| ('o', r.to_vec())));
                    }
                    DeviceCommand::SetLightEffect { zone, effect } => {
                        let command = light::LedCommand::Mode(led(effect));
                        out.push((
                            'o',
                            light::led_report(kind, zone, command).unwrap().to_vec(),
                        ));
                    }
                    DeviceCommand::SetLightColor { zone, r, g, b } => {
                        let command = light::LedCommand::Color { r, g, b };
                        let report = light::led_report(kind, zone, command).unwrap();
                        // This byte would store the colour in the module.
                        assert_eq!(report[7], 0);
                        out.push(('o', report.to_vec()));
                    }
                    DeviceCommand::SetLightBrightness { zone, percent } => {
                        let command = light::LedCommand::Brightness(percent);
                        out.push((
                            'o',
                            light::led_report(kind, zone, command).unwrap().to_vec(),
                        ));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn nothing_but_the_allowed_commands_can_reach_the_wire() {
        for kind in ModuleKind::ALL {
            let written: std::collections::BTreeSet<_> = everything_that_can_be_written(kind)
                .iter()
                .map(|(channel, bytes)| (*channel, bytes[0], bytes[1]))
                .collect();
            let expected: std::collections::BTreeSet<_> = allowed(kind).iter().copied().collect();
            assert_eq!(written, expected, "{kind}");
            for bad in destructive(kind) {
                assert!(!written.contains(bad), "{kind}");
            }
        }
    }

    /// Every listing by the SDK asks each module for three strings, during which the key panel loses
    /// input. By default the SDK does that once a second on Windows.
    #[test]
    fn modules_are_not_listed_on_a_timer() {
        let options = format!(
            "{:?}",
            deck_options(Options {
                take_control: true,
                raw_reports: false,
            })
        );
        assert!(options.contains("device_events: true"), "{options}");
        assert!(options.contains("rescan: Some(3600s)"), "{options}");
    }

    #[test]
    fn a_module_that_windows_did_not_announce_is_noticed_after_a_while() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut overlooked = Overlooked::new(OVERLOOKED);
        assert!(!overlooked.check(true, after(0)));
        assert!(!overlooked.check(true, after(4)));
        // It was only slow to open.
        assert!(!overlooked.check(false, after(5)));
        assert!(!overlooked.check(true, after(6)));
        assert!(!overlooked.check(true, after(10)));
        assert!(overlooked.check(true, after(11)));
    }

    #[test]
    fn foreign_bytes_after_a_report_are_noticed() {
        let mut report = [0; 64];
        report[..7].copy_from_slice(&[1, 0x34, 17, 0, 2, 15, 1]);
        assert!(!has_a_tail(&report));
        report[20] = 1;
        assert!(!has_a_tail(&report), "the last key");
        // The start of a USB string: its length, its type and its first letter.
        report[60..].copy_from_slice(&[0x26, 3, 0x31, 0]);
        assert!(has_a_tail(&report));
        assert!(!has_a_tail(&[1, 2]));
    }

    /// The SDK has to know the same modules as `hub-hal`, or a check there would mean nothing.
    #[test]
    fn both_sides_agree_on_what_the_modules_have() {
        for kind in ModuleKind::ALL {
            let model = model(kind);
            assert!(!matches!(model, ModuleModel::Unknown(_)));
            let Capabilities { leds, display, .. } = kind.capabilities();
            assert_eq!(hub_hal::light_zones(&model), leds);
            let screen = display.map(|d| (d.images, u32::from(d.width)));
            assert_eq!(hub_hal::display_size(&model), screen);
        }
        assert_eq!(hub_hal::MAX_IMAGE_BYTES, image::MAX_IMAGE_LEN);
        assert_eq!(hub_hal::IMAGE_BYTES_PER_REPORT, image::IMAGE_CHUNK_LEN);
    }

    /// Reports can only be written through the SDK, which offers no way to send raw ones.
    #[test]
    fn no_other_code_of_the_project_talks_to_hid_devices() {
        fn visit(folder: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs" || e == "toml") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let own = path.components().any(|c| c.as_os_str() == "hub-cmh");
                    // Asking for a string costs input, see `hub_win32::hid`.
                    let words = [
                        "HidD_Set",
                        "HidD_GetFeature",
                        "HidD_GetInput",
                        "HidD_GetProductString",
                        "HidD_GetManufacturerString",
                        "HidD_GetSerialNumberString",
                        "HidD_GetIndexedString",
                        "hidapi",
                    ];
                    let sdk = !own && text.contains(concat!("cmh", "-sdk ="))
                        || text.contains("cmh_sdk::") && !own;
                    if sdk || (!own && words.iter().any(|word| text.contains(word))) {
                        found.push(path.display().to_string());
                    }
                }
            }
        }
        // Not `hub-cmh/..`, or every file would count as one of this crate.
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let crates = crates.parent().unwrap();
        let mut found = Vec::new();
        visit(crates, &mut found);
        assert!(found.is_empty(), "{found:?}");
        let lock = std::fs::read_to_string(crates.join("../Cargo.lock")).unwrap();
        let reviewed = "name = \"cmh-sdk\"\nversion = \"0.1.1\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"a950fd618328cfb7e76df37d3e62657be9d2f001b58edbeec8e96561526b1c31\"";
        assert!(lock.replace('\r', "").contains(reviewed));
    }
}
