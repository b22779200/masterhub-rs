//! The whole path from a simulated module through the SDK to `HidTransport` and back.
#![cfg(windows)]
use hub_cmh::{CmhTransport, ModuleKind, Options, SimulatedModule, Simulator};
use hub_hal::{DeviceCommand, DeviceDescriptor, HalError, HidTransport, LightEffect, ModuleModel};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CONTROL: Options = Options {
    take_control: true,
    raw_reports: true,
};

struct Rig {
    bus: Simulator,
    official: Arc<AtomicBool>,
    hub: CmhTransport,
}
impl Rig {
    fn new(options: Options) -> Self {
        let (bus, official) = (Simulator::new(), Arc::new(AtomicBool::new(false)));
        let running = Arc::clone(&official);
        let answer = move || running.load(Ordering::SeqCst);
        let hub = CmhTransport::simulated(bus.clone(), answer, options).unwrap();
        Self { bus, official, hub }
    }
    fn plug(&self, kind: ModuleKind, model: ModuleModel) -> (SimulatedModule, DeviceDescriptor) {
        let module = self.bus.plug(kind, &format!("SERIAL-{}", model.as_code()));
        let find = || self.devices().into_iter().find(|d| d.model == model);
        eventually("connected", || find().is_some());
        (module, find().unwrap())
    }
    fn devices(&self) -> Vec<DeviceDescriptor> {
        self.hub.discover().unwrap()
    }
    /// Everything that arrives until nothing has come for a while.
    fn frames(&mut self, id: &str, count: usize) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        eventually("sent all frames", || {
            while let Some(frame) = self.hub.poll_input(id).unwrap() {
                frames.push(frame);
            }
            frames.len() >= count
        });
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(self.hub.poll_input(id).unwrap(), None);
        frames
    }
}

fn eventually(what: &str, mut is_so: impl FnMut() -> bool) {
    let started = Instant::now();
    while !is_so() {
        assert!(started.elapsed() < Duration::from_secs(10), "never {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn jpeg() -> Vec<u8> {
    let mut bytes = vec![
        0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0, 72, 0, 72, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1,
    ];
    bytes.resize(1000, 7);
    bytes.extend([0xff, 0xd9]);
    bytes
}

#[test]
fn every_control_arrives_as_a_frame_and_no_module_is_required() {
    let mut rig = Rig::new(CONTROL);
    assert!(rig.devices().is_empty());

    let (keys, panel) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    assert!(keys.in_software_mode());
    keys.press(14);
    keys.release(14);
    assert_eq!(rig.frames(&panel.logical_id, 2), [[1, 14, 1], [1, 14, 0]]);

    let (knobs, device) = rig.plug(ModuleKind::Knobs3, ModuleModel::M003K);
    knobs.turn(2, -1);
    knobs.press(1);
    assert_eq!(rig.frames(&device.logical_id, 2), [[2, 2, 255], [3, 1, 1]]);

    let (dial, device) = rig.plug(ModuleKind::DialDisplay, ModuleModel::M131E);
    dial.turn(0, 1);
    dial.press(0);
    assert_eq!(rig.frames(&device.logical_id, 2), [[2, 0, 1], [3, 0, 1]]);

    // The SDK counts from the right and towards the user.
    let (rollers, device) = rig.plug(ModuleKind::Rollers2, ModuleModel::M032LE);
    rollers.turn(1, -1);
    rollers.turn(0, 1);
    assert_eq!(rig.frames(&device.logical_id, 2), [[4, 0, 1], [4, 1, 255]]);

    // Five positions come with the connection. Nobody moved a fader yet.
    let (faders, device) = rig.plug(ModuleKind::Faders5, ModuleModel::M005S);
    faders.move_fader(3, 77);
    assert_eq!(rig.frames(&device.logical_id, 1), [[5, 3, 77]]);

    let (base, device) = rig.plug(ModuleKind::Base, ModuleModel::M0064);
    base.set_upright(true);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(rig.hub.poll_input(&device.logical_id).unwrap(), None);

    let raw = rig.hub.take_raw();
    let keys: Vec<_> = raw
        .iter()
        .filter(|r| r.logical_id == panel.logical_id)
        .collect();
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0].bytes[..6], [1, 0x34, 17, 0, 2, 15]);
    assert_eq!(keys[0].frames, [[1, 14, 1]]);

    for device in rig.devices() {
        assert!(!format!("{device:?}").contains("SERIAL"));
    }
}

#[test]
fn a_module_that_leaves_fails_once_and_comes_back_under_control() {
    let mut rig = Rig::new(CONTROL);
    let (keys, device) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    let id = &device.logical_id;
    keys.press(0);
    assert_eq!(rig.frames(id, 1), [[1, 0, 1]]);
    rig.bus.unplug("SERIAL-M4315");
    eventually("gone from the list", || rig.devices().is_empty());
    // Whoever holds the key learns that no release will come.
    assert!(rig.hub.poll_input(id).is_err());
    assert_eq!(rig.hub.poll_input(id).unwrap(), None);
    let show = DeviceCommand::SetBacklight { percent: 50 };
    assert!(rig.hub.send_command(id, &show).is_err());

    let (keys, again) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    assert_eq!(again.logical_id, *id);
    assert!(keys.in_software_mode());
    keys.press(1);
    assert_eq!(rig.frames(id, 1), [[1, 1, 1]]);
}

#[test]
fn a_replug_that_nobody_noticed_is_still_reported() {
    let mut rig = Rig::new(CONTROL);
    let (keys, device) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    keys.press(0);
    assert_eq!(rig.frames(&device.logical_id, 1).len(), 1);
    rig.bus.unplug("SERIAL-M4315");
    eventually("gone", || rig.devices().is_empty());
    rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    assert!(rig.hub.poll_input(&device.logical_id).is_err());
    assert_eq!(rig.hub.poll_input(&device.logical_id).unwrap(), None);
}

#[test]
fn a_reader_that_is_too_slow_gets_an_error_and_never_a_gap() {
    let mut rig = Rig::new(CONTROL);
    let (keys, device) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    // In parts, because the SDK keeps 256 reports and leaves out the middle of a longer rush.
    // The raw reports tell when a part has arrived, without reading the input.
    for _ in 0..6 {
        for _ in 0..50 {
            keys.press(0);
            keys.release(0);
        }
        let mut arrived = 0;
        eventually("taken all input", || {
            let raw = rig.hub.take_raw();
            arrived += raw.iter().map(|r| r.frames.len()).sum::<usize>();
            arrived >= 100
        });
    }
    assert!(rig.hub.poll_input(&device.logical_id).is_err());
    assert_eq!(rig.hub.poll_input(&device.logical_id).unwrap(), None);
    keys.press(3);
    assert_eq!(rig.frames(&device.logical_id, 1), [[1, 3, 1]]);
}

#[test]
fn commands_reach_the_module_as_asked_and_the_rest_is_refused() {
    let mut rig = Rig::new(CONTROL);
    let (keys, panel) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    let (knobs, lights) = rig.plug(ModuleKind::Knobs3, ModuleModel::M003K);
    let (panel, lights) = (panel.logical_id, lights.logical_id);
    let mut send = |id: &str, command| rig.hub.send_command(id, &command);

    let image = |slot, jpeg| DeviceCommand::ShowImage { slot, jpeg };
    send(&panel, image(4, jpeg())).unwrap();
    assert_eq!(keys.pictures(), [(4, jpeg())]);
    send(&panel, DeviceCommand::SetBacklight { percent: 1 }).unwrap();
    let effect = LightEffect::Breathing;
    send(&lights, DeviceCommand::SetLightEffect { zone: 2, effect }).unwrap();
    let (r, g, b) = (1, 2, 3);
    send(&lights, DeviceCommand::SetLightColor { zone: 1, r, g, b }).unwrap();
    let percent = 40;
    send(
        &lights,
        DeviceCommand::SetLightBrightness { zone: 0, percent },
    )
    .unwrap();
    let sent = knobs.led_commands();
    assert_eq!(sent.len(), 3);
    assert!(sent.iter().all(|command| !command.persist));

    for (id, command) in [
        (&panel, image(15, jpeg())),
        (&panel, image(0, vec![0xff, 0xd8, 0xff, 0xd9])),
        (&panel, image(0, b"not a picture".to_vec())),
        (&panel, DeviceCommand::SetBacklight { percent: 0 }),
        (&panel, DeviceCommand::SetBacklight { percent: 101 }),
        (&panel, DeviceCommand::SetLightColor { zone: 0, r, g, b }),
        (&lights, image(0, jpeg())),
        (&lights, DeviceCommand::SetBacklight { percent: 50 }),
        (&lights, DeviceCommand::SetLightEffect { zone: 3, effect }),
    ] {
        let error = send(id, command).unwrap_err();
        assert!(matches!(error, HalError::CommandRefused(_)), "{error}");
    }
    assert_eq!(keys.pictures().len(), 1);
    assert_eq!(knobs.led_commands().len(), 3);

    let status = rig.hub.status(&panel).unwrap();
    assert_eq!(
        (status.firmware.as_str(), status.backlight),
        ("02.00.01.00", Some(1))
    );
}

#[test]
fn closing_gives_the_screens_back() {
    let rig = Rig::new(CONTROL);
    let (keys, _) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    let (dial, _) = rig.plug(ModuleKind::DialDisplay, ModuleModel::M131E);
    rig.plug(ModuleKind::Knobs3, ModuleModel::M003K);
    assert!(keys.in_software_mode() && dial.in_software_mode());
    let mut clone = rig.hub.clone();
    let mut released = rig.hub.close();
    released
        .restored
        .sort_by_key(|model| model.as_code().to_owned());
    assert_eq!(released.restored, [ModuleModel::M131E, ModuleModel::M4315]);
    assert!(released.failed.is_empty() && !released.left_to_official_software);
    assert!(!keys.in_software_mode() && !dial.in_software_mode());
    assert_eq!(rig.hub.close().restored.len(), 2);
    let command = DeviceCommand::SetBacklight { percent: 50 };
    assert!(clone.send_command("any", &command).is_err());
}

#[test]
fn dropping_the_last_clone_gives_the_screens_back() {
    let rig = Rig::new(CONTROL);
    let (keys, _) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    let clone = rig.hub.clone();
    drop(rig);
    assert!(keys.in_software_mode());
    drop(clone);
    assert!(!keys.in_software_mode());
}

#[test]
fn the_official_software_is_never_interfered_with() {
    let mut rig = Rig::new(CONTROL);
    rig.official.store(true, Ordering::SeqCst);
    // Whatever was found out before is out of date by now.
    std::thread::sleep(Duration::from_millis(800));
    let keys = rig.bus.plug(ModuleKind::Keys15, "SERIAL-M4315");
    std::thread::sleep(Duration::from_millis(800));
    assert!(!keys.in_software_mode() && rig.devices().is_empty());

    rig.official.store(false, Ordering::SeqCst);
    eventually("under control", || !rig.devices().is_empty());
    assert!(keys.in_software_mode());
    let id = rig.devices()[0].logical_id.clone();
    keys.press(0);
    assert_eq!(rig.frames(&id, 1).len(), 1);

    // It starts while we have the modules: let go, but do not switch them back.
    rig.official.store(true, Ordering::SeqCst);
    let command = DeviceCommand::SetBacklight { percent: 50 };
    assert!(rig.hub.send_command(&id, &command).is_err());
    eventually("let go of", || rig.devices().is_empty());
    assert!(rig.hub.poll_input(&id).is_err());
    assert!(keys.in_software_mode());
    assert!(rig.hub.close().left_to_official_software);
    assert!(keys.in_software_mode());
}

/// Looking for the official software lists all programs, which takes about 10 ms. Done for every
/// picture it held a film at half its speed and one core busy.
#[test]
fn a_film_does_not_look_for_the_official_software_before_every_picture() {
    let (bus, looks) = (Simulator::new(), Arc::new(AtomicUsize::new(0)));
    let counted = Arc::clone(&looks);
    let answer = move || {
        counted.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(10));
        false
    };
    let mut hub = CmhTransport::simulated(bus.clone(), answer, CONTROL).unwrap();
    let _keys = bus.plug(ModuleKind::Keys15, "SERIAL-M4315");
    eventually("connected", || !hub.discover().unwrap().is_empty());
    let id = hub.discover().unwrap()[0].logical_id.clone();

    let (before, started) = (looks.load(Ordering::SeqCst), Instant::now());
    for tile in 0..300u16 {
        let slot = (tile % 15) as u8;
        let command = DeviceCommand::ShowImage { slot, jpeg: jpeg() };
        hub.send_command(&id, &command).unwrap();
    }
    let took = started.elapsed();
    let pictures = looks.load(Ordering::SeqCst) - before;
    // Once in half a second, and some room for a busy computer.
    let expected = took.as_millis() as usize / 500 + 2;
    assert!(pictures <= expected, "looked {pictures} times in {took:?}");

    // Every other command still asks each time.
    let before = looks.load(Ordering::SeqCst);
    for percent in [40, 50, 60] {
        let command = DeviceCommand::SetBacklight { percent };
        hub.send_command(&id, &command).unwrap();
    }
    assert!(looks.load(Ordering::SeqCst) - before >= 3);
}

#[test]
fn listening_only_sends_nothing() {
    let mut rig = Rig::new(Options {
        take_control: false,
        raw_reports: false,
    });
    let (keys, device) = rig.plug(ModuleKind::Keys15, ModuleModel::M4315);
    assert!(!keys.in_software_mode());
    let command = DeviceCommand::SetBacklight { percent: 50 };
    let error = rig.hub.send_command(&device.logical_id, &command);
    assert!(matches!(error, Err(HalError::CommandRefused(_))));
    assert!(rig.hub.status(&device.logical_id).is_err());
    let released = rig.hub.close();
    assert_eq!(released, Default::default());
}
