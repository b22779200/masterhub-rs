use crate::worker::{self, Gate, Source};
use cmh_sdk::DeckWaker;
use hub_hal::{
    display_size, DeviceCommand, DeviceDescriptor, HalError, HidCapabilities, HidTransport,
    ModuleModel, ModulePlacement,
};
use hub_win32::{OfficialSoftwareProbe, Win32HidDiscovery};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Longer than the slowest command, a backlight that has to be sent several times.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(3);
/// Frames of one module that may wait for [`HidTransport::poll_input`].
pub(crate) const MAX_FRAMES: usize = 512;
const MAX_RAW: usize = 20_000;

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Switch the key panel and the dial to software control. Without it they send no input, and
    /// every command is refused.
    pub take_control: bool,
    /// Keep the reports as they came, for [`CmhTransport::take_raw`].
    pub raw_reports: bool,
}

/// One report as the module sent it, with the frames it was decoded to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawReport {
    pub logical_id: String,
    pub model: ModuleModel,
    pub at: Instant,
    pub bytes: Vec<u8>,
    pub frames: Vec<[u8; 3]>,
    /// The module sent something that does not belong there.
    pub damaged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceStatus {
    pub firmware: String,
    /// `None` for a module without a screen.
    pub backlight: Option<u8>,
}

/// Which modules with a screen were given back to their built-in mode.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Released {
    pub restored: Vec<ModuleModel>,
    pub failed: Vec<ModuleModel>,
    /// The official software was running, so nothing was sent.
    pub left_to_official_software: bool,
}

pub(crate) struct Slot {
    pub model: ModuleModel,
    pub placement: Option<ModulePlacement>,
    pub open: bool,
    /// Input may be missing, so whatever is held has to be let go of.
    pub lost: bool,
    pub frames: VecDeque<[u8; 3]>,
}

/// How long the base has to stay the way it is. It flickers while somebody handles it.
const STEADY: Duration = Duration::from_millis(1500);

/// Whether the base stands or lies.
#[derive(Default)]
pub(crate) struct Posture {
    settled: Option<bool>,
    latest: Option<(bool, Instant)>,
}
impl Posture {
    pub fn report(&mut self, standing: bool, now: Instant) {
        self.settled = Some(self.standing(now).unwrap_or(standing));
        if self.latest.map(|(latest, _)| latest) != Some(standing) {
            self.latest = Some((standing, now));
        }
    }
    pub fn standing(&self, now: Instant) -> Option<bool> {
        let steady = |(_, since): &(bool, Instant)| now.duration_since(*since) >= STEADY;
        let latest = self.latest.filter(steady).map(|(standing, _)| standing);
        latest.or(self.settled)
    }
}

#[derive(Default)]
pub(crate) struct State {
    pub posture: Posture,
    pub slots: HashMap<String, Slot>,
    pub raw: VecDeque<RawReport>,
    pub waker: Option<DeckWaker>,
    pub released: Released,
}

#[derive(Default)]
pub(crate) struct Shared {
    state: Mutex<State>,
    pub stop: AtomicBool,
}
impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
impl State {
    pub fn keep_raw(&mut self, report: RawReport) {
        if self.raw.len() < MAX_RAW {
            self.raw.push_back(report);
        }
    }
}

pub(crate) enum Work {
    Command(DeviceCommand),
    Status,
}
pub(crate) struct Request {
    pub logical_id: String,
    pub work: Work,
    /// The caller has given up after this, so nothing may happen any more.
    pub deadline: Instant,
    pub reply: mpsc::SyncSender<Result<Option<DeviceStatus>, HalError>>,
}

/// Clones share the open modules. The modules are given back when the last clone is dropped, or
/// by [`close`](Self::close).
#[derive(Clone)]
pub struct CmhTransport(Arc<Inner>);

type List = dyn Fn() -> Result<Vec<DeviceDescriptor>, HalError> + Send + Sync;

struct Inner {
    options: Options,
    /// What the system lists. Nothing for simulated modules.
    list: Box<List>,
    simulated: bool,
    shared: Arc<Shared>,
    requests: Mutex<mpsc::Sender<Request>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl CmhTransport {
    /// Opens the modules of this computer. With `take_control` this sends commands to them.
    pub fn open(options: Options) -> io::Result<Self> {
        let gate = Gate::new(|| OfficialSoftwareProbe::scan().official_running);
        let names = Win32HidDiscovery::default();
        let list = names.clone();
        let list = Box::new(move || list.discover());
        Self::start(Source::Hardware, gate, options, names, list)
    }

    /// `official_running` stands in for the official software.
    #[cfg(feature = "simulator")]
    pub fn simulated(
        bus: cmh_sdk::simulator::Simulator,
        official_running: impl Fn() -> bool + Send + Sync + 'static,
        options: Options,
    ) -> io::Result<Self> {
        Self::simulated_with_list(bus, official_running, options, || Ok(Vec::new()))
    }

    /// `list` stands in for the list of the system, to see when it is asked for.
    #[cfg(feature = "simulator")]
    pub fn simulated_with_list(
        bus: cmh_sdk::simulator::Simulator,
        official_running: impl Fn() -> bool + Send + Sync + 'static,
        options: Options,
        list: impl Fn() -> Result<Vec<DeviceDescriptor>, HalError> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let gate = Gate::new(official_running);
        let names = Win32HidDiscovery::default();
        Self::start(Source::Simulated(bus), gate, options, names, Box::new(list))
    }

    fn start(
        source: Source,
        gate: Gate,
        options: Options,
        names: Win32HidDiscovery,
        list: Box<List>,
    ) -> io::Result<Self> {
        let shared = Arc::<Shared>::default();
        let (requests, receiver) = mpsc::channel();
        let simulated = !matches!(source, Source::Hardware);
        let worker = worker::Worker {
            source,
            gate: Arc::new(gate),
            options,
            names,
            shared: Arc::clone(&shared),
            requests: receiver,
        };
        let thread = std::thread::Builder::new()
            .name("hub-cmh".into())
            .spawn(move || worker.run())?;
        Ok(Self(Arc::new(Inner {
            options,
            list,
            simulated,
            shared,
            requests: Mutex::new(requests),
            thread: Mutex::new(Some(thread)),
        })))
    }

    /// Gives the modules back and waits until that is done.
    pub fn close(&self) -> Released {
        self.0.end();
        self.0.shared.lock().released.clone()
    }

    /// The reports since the last call. Empty unless [`Options::raw_reports`] is set.
    pub fn take_raw(&self) -> Vec<RawReport> {
        self.0.shared.lock().raw.drain(..).collect()
    }

    /// Whether the module is open, so input arrives and commands are taken.
    pub fn is_ready(&self, logical_id: &str) -> bool {
        let state = self.0.shared.lock();
        state.slots.get(logical_id).is_some_and(|slot| slot.open)
    }

    /// Reads the firmware version, and the backlight of a module with a screen.
    pub fn status(&self, logical_id: &str) -> Result<DeviceStatus, HalError> {
        self.open_model(logical_id)?;
        self.ask(logical_id, Work::Status)?
            .ok_or_else(|| not_ready("the module did not answer"))
    }

    fn open_model(&self, logical_id: &str) -> Result<ModuleModel, HalError> {
        if !self.0.options.take_control {
            return Err(HalError::CommandRefused("opened for reading input only"));
        }
        match self.0.shared.lock().slots.get(logical_id) {
            Some(slot) if slot.open => Ok(slot.model.clone()),
            _ => Err(not_ready("the module is not connected or not ready")),
        }
    }

    fn ask(&self, logical_id: &str, work: Work) -> Result<Option<DeviceStatus>, HalError> {
        let ended = || not_ready("the connection to the modules has ended");
        let (reply, answer) = mpsc::sync_channel(1);
        let request = Request {
            logical_id: logical_id.into(),
            work,
            deadline: Instant::now() + COMMAND_TIMEOUT,
            reply,
        };
        let requests = self.0.requests.lock();
        requests
            .unwrap_or_else(PoisonError::into_inner)
            .send(request)
            .map_err(|_| ended())?;
        self.0.wake();
        answer.recv_timeout(COMMAND_TIMEOUT).map_err(|_| ended())?
    }
}

pub(crate) fn not_ready(why: &str) -> HalError {
    HalError::Io(io::Error::new(io::ErrorKind::NotConnected, why))
}

impl Inner {
    fn wake(&self) {
        if let Some(waker) = &self.shared.lock().waker {
            waker.wake();
        }
    }
    fn end(&self) {
        self.shared.stop.store(true, Ordering::Release);
        self.wake();
        let thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(thread) = { thread }.take() {
            let _ = thread.join();
        }
    }
}
impl Drop for Inner {
    fn drop(&mut self) {
        self.end();
    }
}

/// What every module of the model reported so far. Used only where Windows did not list it.
fn usual_capabilities(model: &ModuleModel) -> HidCapabilities {
    HidCapabilities {
        input_report_bytes: 64,
        output_report_bytes: if display_size(model).is_some() {
            320
        } else {
            64
        },
        feature_report_bytes: 32,
        usage_page: 0x0C,
        usage: 0x01,
    }
}

impl HidTransport for CmhTransport {
    fn backlight(&mut self, logical_id: &str) -> Option<u8> {
        self.status(logical_id).ok()?.backlight
    }
    /// The modules that are plugged in, also while they are left to the official software.
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        let mut listed = (self.0.list)()?;
        let state = self.0.shared.lock();
        let standing = state.posture.standing(Instant::now());
        let open = |id: &str| state.slots.get(id).filter(|slot| slot.open);
        let missing: Vec<_> = state
            .slots
            .iter()
            .filter(|(id, slot)| slot.open && !listed.iter().any(|d| d.logical_id == **id))
            .map(|(id, slot)| DeviceDescriptor {
                logical_id: id.clone(),
                model: slot.model.clone(),
                display_name: format!("MasterHUB {}", slot.model.as_code()),
                capabilities: usual_capabilities(&slot.model),
                simulated: self.0.simulated,
                placement: None,
            })
            .collect();
        // The same module must not show up twice should Windows ever name it differently.
        listed.retain(|device| {
            open(&device.logical_id).is_some() || !missing.iter().any(|m| m.model == device.model)
        });
        listed.extend(missing);
        for device in &mut listed {
            let placement = open(&device.logical_id).and_then(|slot| slot.placement);
            device.placement = placement.map(|p| ModulePlacement { standing, ..p });
        }
        listed.sort_by(|a, b| a.logical_id.cmp(&b.logical_id));
        Ok(listed)
    }

    /// Fails once after input may have been lost or the module went away.
    fn poll_input(&mut self, logical_id: &str) -> Result<Option<Vec<u8>>, HalError> {
        let mut state = self.0.shared.lock();
        let Some(slot) = state.slots.get_mut(logical_id) else {
            return Ok(None);
        };
        if std::mem::take(&mut slot.lost) {
            slot.frames.clear();
            if !slot.open {
                state.slots.remove(logical_id);
            }
            return Err(not_ready("the module was disconnected or lost input"));
        }
        Ok(slot.frames.pop_front().map(Vec::from))
    }

    fn send_command(&mut self, logical_id: &str, command: &DeviceCommand) -> Result<(), HalError> {
        command.check(&self.open_model(logical_id)?)?;
        self.ask(logical_id, Work::Command(command.clone()))
            .map(drop)
    }

    fn release(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_base_that_is_only_handled_does_not_stand_up() {
        let (mut posture, start) = (Posture::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(posture.standing(at(0)), None);
        posture.report(false, at(0));
        assert_eq!(posture.standing(at(0)), Some(false));
        // Flickers.
        posture.report(true, at(5000));
        posture.report(false, at(5300));
        posture.report(true, at(5600));
        assert_eq!(posture.standing(at(6900)), Some(false));
        // Stays, also when it is only looked at much later.
        assert_eq!(posture.standing(at(7200)), Some(true));
        posture.report(false, at(9000));
        assert_eq!(posture.standing(at(9100)), Some(true));
        assert_eq!(posture.standing(at(10600)), Some(false));
    }
}
