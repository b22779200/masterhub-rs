use crate::accounts::Accounts;
use crate::activity::{self, Activity};
use crate::alerts::Alerts;
use crate::audio_devices::{self, AudioLister, VolumeReader};
use crate::autostart::{self, Autostart, AutostartFactory};
use crate::backlight::Backlight;
use crate::backup;
use crate::console_window::ClosingChoice;
use crate::display::{self, SharedDisplay};
use crate::foreground_watcher::ForegroundWatcher;
use crate::gauges::Gauges;
use crate::history::History;
use crate::language::{self, Language};
use crate::native_hid_loop::NativeHidLoop;
use crate::now_playing::NowPlayingReader;
use crate::obs_connection::{ObsConnection, ObsSender};
use crate::pictures::{self, Extras, PictureStore, Pictures};
use crate::pipe_connection::{self, App, PipeConnection, PipeFactory, PipeSender, SharedStore};
use crate::player::{self, Recording};
use crate::skins::Skins;
use crate::timers::{lock_timers, SharedTimers, TimerKey};
use crate::video::Converter;
use crate::wall::Wall;
use crate::weather::WeatherReader;
use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome, AudioOp, InputStep};
use hub_autostart::{DiagnosticReport, InstanceError, SingleInstanceGuard, DAEMON_INSTANCE_NAME};
use hub_flow::{AppConfig, AtomicProfileStore, DispatchMode, FlowDispatcher};
use hub_hal::{DeviceDescriptor, HidTransport, ModuleModel, NoHardware, VirtualHubTransport};
use hub_integrations::{IntegrationAction, IntegrationError, OsSecretStore, SecretStore};
use hub_macros::SequenceStep;
use hub_modules::{ModuleCodec, StandardModuleCodec};
use hub_profiles::{ConflictPolicy, ConsentDecision, PendingImport, ProfileImportInspector};
use hub_tray::{TrayCommand, TrayController, TrayEngine, TrayMenuItem, TrayProfile, TrayState};
use hub_win32::OfficialSoftwareProbe;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{self, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

const MAX_BODY: usize = 262_144;
/// Open connections, and how long one may stay without a request. A browser has up to six for each window.
const MAX_VISITORS: usize = 64;
const VISIT: Duration = Duration::from_secs(60);
pub(crate) type ApiResult = Result<Value, (u16, &'static str)>;

/// Native action backend with a constant-space virtual sink for simulation.
#[derive(Default)]
struct DaemonBackend {
    released_key_count: u64,
    native: bool,
    obs: Option<ObsSender>,
    discord: Option<PipeSender>,
    streamlabs: Option<PipeSender>,
    timers: SharedTimers,
    backlight: Option<Arc<Backlight>>,
    active_control: Option<(ModuleModel, u8)>,
    /// Which of two outputs the simulated computer uses.
    swapped: bool,
}
impl DaemonBackend {
    /// `None` for an action that belongs to Windows and not to another app.
    fn run_in_app(&self, action: &ActionKind) -> Option<Result<ActionOutcome, ActionError>> {
        let app = connected_app(action)?;
        let failed = |text: String| ActionError::Told(text);
        let action = match IntegrationAction::from_action_kind(action) {
            Ok(action) => action,
            Err(_) => return Some(Err(failed(hub_lang::fill("無法辨識 {0} 動作", &[&app])))),
        };
        let missing = || Err(failed(hub_lang::fill("{0} 尚未設定", &[&app])));
        Some(match &action {
            IntegrationAction::Obs(_) => match &self.obs {
                Some(obs) => obs.run(action),
                None => missing(),
            },
            IntegrationAction::Discord(_) => match &self.discord {
                Some(discord) => discord.run(action),
                None => missing(),
            },
            IntegrationAction::Streamlabs(_) => match &self.streamlabs {
                Some(streamlabs) => streamlabs.run(action),
                None => missing(),
            },
            IntegrationAction::Twitch(_) => missing(),
        })
    }
}
impl ActionBackend for DaemonBackend {
    fn set_active_control(&mut self, model: &str, control_index: u8) {
        let parsed = match model {
            "M4315" => ModuleModel::M4315,
            "M003K" => ModuleModel::M003K,
            "M032LE" => ModuleModel::M032LE,
            "M131E" => ModuleModel::M131E,
            "M005S" => ModuleModel::M005S,
            "M0064" => ModuleModel::M0064,
            _ => ModuleModel::Unknown(model.to_string()),
        };
        self.active_control = Some((parsed, control_index));
    }
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        if let (ActionKind::ScreensOff, Some(backlight)) = (action, &self.backlight) {
            backlight.switch_off();
            return Ok(ActionOutcome {
                executed: true,
                summary: hub_lang::tr("裝置的螢幕和燈關了，碰一下就回來").into(),
            });
        }
        if let ActionKind::Timer {
            seconds,
            mode,
            flash_seconds,
        } = action
        {
            let (model, control_index) = self
                .active_control
                .clone()
                .unwrap_or((ModuleModel::M4315, 0));
            let summary = lock_timers(&self.timers).toggle(
                TimerKey {
                    model,
                    control_index,
                },
                *seconds,
                *mode,
                *flash_seconds,
                Instant::now(),
            );
            return Ok(ActionOutcome {
                executed: true,
                summary,
            });
        }
        if self.native {
            if let Some(outcome) = self.run_in_app(action) {
                return outcome;
            }
            return hub_win32::Win32ActionBackend.execute(action);
        }
        if let Some(app) = connected_app(action) {
            IntegrationAction::from_action_kind(action)
                .and_then(|a| a.validate())
                .map_err(|_| ActionError::ExecutionFailed(format!("invalid {app} action")))?;
            return Ok(ActionOutcome {
                executed: true,
                summary: hub_lang::fill("已模擬派送 {0} 動作", &[&app]),
            });
        }
        Ok(ActionOutcome {
            executed: true,
            summary: match action {
                ActionKind::Hotkey { .. } => hub_lang::tr("快捷鍵已模擬"),
                ActionKind::Media { .. } => hub_lang::tr("媒體控制已模擬"),
                ActionKind::Audio {
                    op: AudioOp::SwitchDefaultOutput(name),
                    ..
                } => return Ok(simulated_switch(name)),
                ActionKind::Audio {
                    op: AudioOp::SwapDefaultOutput(first, second),
                    ..
                } => {
                    self.swapped = !self.swapped;
                    let name = if self.swapped { first } else { second };
                    return Ok(simulated_switch(name));
                }
                ActionKind::Audio { .. } => hub_lang::tr("音量調整已模擬"),
                ActionKind::OpenUrl { .. } => hub_lang::tr("開啟網頁已模擬"),
                _ => hub_lang::tr("動作已模擬"),
            }
            .into(),
        })
    }
    fn input(&mut self, step: &InputStep) -> Result<(), ActionError> {
        if self.native {
            return hub_win32::Win32ActionBackend.input(step);
        }
        Ok(())
    }
    fn release_held_keys(&mut self, keys: &[String]) {
        if self.native {
            hub_win32::Win32ActionBackend.release_held_keys(keys);
        }
        self.released_key_count = self.released_key_count.saturating_add(keys.len() as u64);
    }
}

/// All models there are, so that a page can show the missing ones too. None has to be there.
fn connected_modules(devices: &[DeviceDescriptor]) -> Value {
    ["M0064", "M4315", "M003K", "M032LE", "M131E", "M005S"]
        .iter()
        .map(|model| {
            let count = devices.iter().filter(|d| d.model.as_code() == *model);
            let count = count.count();
            json!({"model":model, "connected":count > 0, "count":count})
        })
        .collect()
}

fn simulated_switch(name: &str) -> ActionOutcome {
    ActionOutcome {
        executed: true,
        summary: hub_lang::fill("已模擬切換預設輸出到「{0}」", &[&name]),
    }
}

/// Opens the connected devices, once for polling and once for requests. All transports of one
/// factory must give a device the same logical ID.
pub type HidFactory = Box<dyn Fn() -> Box<dyn HidTransport>>;

/// Set to 1, native mode leaves the modules of this computer alone. For tests of the whole
/// program: they must never send anything to a real module.
pub const NO_HARDWARE: &str = "MASTERHUB_NO_HARDWARE";

/// Opens the modules, and takes control of them, when it is called for the first time. Virtual
/// mode never calls it.
fn hid_of_this_computer() -> HidFactory {
    #[cfg(windows)]
    if std::env::var_os(NO_HARDWARE).is_none_or(|value| value != "1") {
        let shared = std::cell::OnceCell::new();
        return Box::new(move || {
            let modules = shared.get_or_init(|| {
                hub_cmh::CmhTransport::open(hub_cmh::Options {
                    take_control: true,
                    raw_reports: false,
                })
            });
            match modules {
                Ok(modules) => Box::new(modules.clone()),
                Err(_) => Box::new(NoHardware),
            }
        });
    }
    no_hid()
}

fn no_hid() -> HidFactory {
    Box::new(|| Box::new(NoHardware))
}

/// Everything that belongs to the signed-in user. Tests bring their own.
pub struct UserServices {
    pub secrets: Box<dyn SecretStore>,
    pub autostart: AutostartFactory,
    pub pipes: PipeFactory,
    pub audio: AudioLister,
    /// Used in native mode only.
    pub volume: VolumeReader,
    /// Used in native mode only.
    pub hid: HidFactory,
    /// Whether native mode may ask this computer for its temperatures, screens and programs.
    pub computer: bool,
    /// The language of this computer, such as `de-AT`.
    pub language: Option<String>,
}

impl UserServices {
    fn of_this_user() -> Self {
        Self {
            secrets: Box::new(OsSecretStore::new()),
            autostart: Box::new(autostart::of_this_user),
            pipes: pipe_connection::local_pipes(),
            audio: audio_devices::of_this_computer(),
            volume: audio_devices::volume_of_this_computer(),
            hid: hid_of_this_computer(),
            computer: true,
            language: language::of_this_computer(),
        }
    }

    /// Autostart reports "unsupported", no desktop app is ever running, no sound device can be
    /// listed and native mode finds no module.
    pub fn detached(secrets: Box<dyn SecretStore>) -> Self {
        Self {
            secrets,
            autostart: Box::new(autostart::unsupported),
            pipes: pipe_connection::no_pipes(),
            audio: audio_devices::none(),
            volume: Box::new(|| None),
            hid: no_hid(),
            computer: false,
            language: None,
        }
    }
}

pub struct Server {
    listener: TcpListener,
    native: bool,
    config_dir: PathBuf,
    store: AtomicProfileStore,
    config: AppConfig,
    dispatcher: Arc<Mutex<FlowDispatcher<DaemonBackend>>>,
    foreground_watcher: Option<ForegroundWatcher>,
    native_hid_loop: Option<NativeHidLoop>,
    input_enabled: Arc<AtomicBool>,
    playback_control: hub_flow::PlaybackControl,
    native_tray: Option<hub_win32::tray_win32::NativeTray>,
    preview: bool,
    native_transport: Box<dyn HidTransport>,
    /// The same modules once more, for giving them back while the server is busy.
    release_transport: Option<Box<dyn HidTransport>>,
    display: SharedDisplay,
    store_of_pictures: Arc<Mutex<PictureStore>>,
    pictures: Option<Pictures>,
    wall: Arc<Wall>,
    gauges: Arc<Gauges>,
    backlight: Arc<Backlight>,
    alerts: Arc<Alerts>,
    weather: Arc<WeatherReader>,
    accounts: Arc<Accounts>,
    history: History,
    _away: Option<hub_win32::away::AwayWatcher>,
    timers: SharedTimers,
    now_playing: Arc<NowPlayingReader>,
    computer: bool,
    language: Language,
    closing: ClosingChoice,
    converter: Converter,
    tray: TrayController,
    paused: bool,
    exit_requested: bool,
    obs: ObsConnection,
    discord: PipeConnection,
    streamlabs: PipeConnection,
    autostart: Autostart,
    audio: AudioLister,
    volume: Arc<VolumeReader>,
    activity: Activity,
    recording: Recording,
    pending_imports: HashMap<String, (Instant, PendingImport)>,
    next_review: u64,
}

impl Server {
    /// Always binds IPv4 loopback; port zero is supported for integration tests.
    pub fn bind(port: u16, native: bool, path: PathBuf) -> io::Result<Self> {
        Self::bind_with(port, native, path, UserServices::of_this_user())
    }

    /// Test callers must inject MemorySecretStore to avoid the real user's credential vault.
    pub fn bind_with_secret_store(
        port: u16,
        native: bool,
        path: PathBuf,
        secrets: Box<dyn SecretStore>,
    ) -> io::Result<Self> {
        Self::bind_with(port, native, path, UserServices::detached(secrets))
    }

    pub fn bind_with(
        port: u16,
        native: bool,
        path: PathBuf,
        services: UserServices,
    ) -> io::Result<Self> {
        // Windows starts programs in a folder of its own choice, so autostart needs all of it.
        let path = path::absolute(path)?;
        // Before anything has something to say.
        let language = Language::open(&path, services.language);
        let closing = ClosingChoice::open(&path);
        let autostart = Autostart::new(services.autostart, &path);
        let secrets = SharedStore::new(services.secrets);
        let obs = ObsConnection::new(
            path.with_file_name("obs-local.json"),
            Box::new(secrets.clone()),
        )?;
        let connect = |app, file: &str| {
            PipeConnection::new(
                app,
                path.with_file_name(file),
                secrets.clone(),
                Arc::clone(&services.pipes),
                pipe_connection::RETRY,
            )
        };
        let discord = connect(App::Discord, "discord-local.json")?;
        let streamlabs = connect(App::Streamlabs, "streamlabs-local.json")?;
        let store = AtomicProfileStore::new(path.clone());
        let config_dir = path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let timers = SharedTimers::default();
        let now_playing = Arc::new(NowPlayingReader::new(!native));
        let config = store.load_or_recover().map_err(io::Error::other)?;
        validate_config(&config).map_err(|_| io::Error::other("invalid stored configuration"))?;
        let backlight = Arc::new(Backlight::open(&path));
        let alerts = Arc::new(Alerts::open(&path));
        let backend = || DaemonBackend {
            backlight: Some(Arc::clone(&backlight)),
            native,
            obs: Some(obs.sender()),
            discord: Some(discord.sender()),
            streamlabs: Some(streamlabs.sender()),
            timers: Arc::clone(&timers),
            ..Default::default()
        };
        let dispatcher = FlowDispatcher::new(config.clone(), backend());
        let dispatcher = Arc::new(Mutex::new(dispatcher));
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))?;
        let foreground_watcher = if native && cfg!(windows) {
            Some(start_foreground_watcher(
                Arc::clone(&dispatcher),
                hub_win32::foreground::foreground_process_name,
            )?)
        } else {
            None
        };
        let input_enabled = Arc::new(AtomicBool::new(true));
        let playback_control = dispatcher
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .playback_control();
        let play = player::player(backend(), &dispatcher, playback_control.clone());
        dispatcher
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_player(play);
        let display = SharedDisplay::default();
        let activity = Activity::default();
        let native_hid_loop = if native {
            Some(NativeHidLoop::start_with_timers(
                (services.hid)(),
                Arc::clone(&dispatcher),
                Arc::clone(&input_enabled),
                Arc::clone(&display),
                Arc::clone(&activity),
                Arc::clone(&timers),
            )?)
        } else {
            None
        };
        // Only once the port is ours: another copy could be using the same folder.
        let store_of_pictures = Arc::new(Mutex::new(PictureStore::open(&path, &config)));
        let wall = Arc::new(Wall::open(&path));
        let volume = Arc::new(services.volume);
        let history = History::open(&path);
        let weather = Arc::new(WeatherReader::open(&path, !native, services.computer));
        let accounts = Arc::new(Accounts::open(&path, !native, services.computer));
        let gauges = Gauges::new(
            !native,
            services.computer,
            Arc::clone(&volume),
            Arc::clone(&weather),
            Arc::clone(&accounts),
        );
        let gauges = gauges.with_skins(Arc::new(Skins::open(&path)));
        let gauges = Arc::new(gauges);
        let (transport, official): (Box<dyn HidTransport>, Box<dyn Fn() -> bool + Send>) = if native
        {
            let official = || OfficialSoftwareProbe::scan().official_running;
            ((services.hid)(), Box::new(official))
        } else {
            (Box::new(pictures::Simulated), Box::new(|| false))
        };
        let pictures = Pictures::start(
            transport,
            Arc::clone(&dispatcher),
            Arc::clone(&display),
            Arc::clone(&store_of_pictures),
            Extras {
                wall: Arc::clone(&wall),
                gauges: Arc::clone(&gauges),
                backlight: Arc::clone(&backlight),
                alerts: Arc::clone(&alerts),
                timers: Arc::clone(&timers),
                now_playing: Arc::clone(&now_playing),
            },
            official,
        )?;
        {
            let mut log = activity.lock().unwrap_or_else(|e| e.into_inner());
            (log.first, log.after) = (Some(pictures.first()), Some(pictures.after()));
        }
        let away = if native && services.computer {
            let (backlight, tell) = (Arc::clone(&backlight), pictures.teller());
            hub_win32::away::AwayWatcher::start(move |away| {
                backlight.set_away(away);
                tell(away);
                // Windows waits a moment for this before the computer sleeps.
                let started = Instant::now();
                while away
                    && backlight.is_dark()
                    && !backlight.has_settled()
                    && started.elapsed() < Duration::from_millis(1500)
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
            })
        } else {
            None
        };
        let converter = Converter::new(&path);
        Ok(Self {
            listener,
            native,
            config_dir,
            store,
            dispatcher,
            foreground_watcher,
            native_hid_loop,
            input_enabled,
            playback_control,
            native_tray: None,
            config,
            preview: false,
            native_transport: (services.hid)(),
            release_transport: native.then(|| (services.hid)()),
            display,
            store_of_pictures,
            pictures: Some(pictures),
            wall,
            gauges,
            backlight,
            alerts,
            weather,
            accounts,
            history,
            _away: away,
            timers,
            now_playing,
            computer: services.computer,
            language,
            closing,
            converter,
            tray: TrayController::new(TrayState::default()),
            paused: false,
            exit_requested: false,
            obs,
            discord,
            streamlabs,
            autostart,
            audio: services.audio,
            volume,
            activity,
            recording: Recording::default(),
            pending_imports: HashMap::new(),
            next_review: 0,
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Whether a native foreground polling thread is running.
    pub fn foreground_watcher_active(&self) -> bool {
        self.foreground_watcher
            .as_ref()
            .is_some_and(ForegroundWatcher::is_active)
    }

    /// Stop polling, join its thread, and release any keys retained by the dispatcher.
    pub fn shutdown(&mut self) {
        self.paused = true;
        self.suspend_input();
        if let Some(pictures) = &self.pictures {
            pictures.stop_flag().store(true, Ordering::Release);
        }
        // First, because an action that is still running can hold up everything below. Switches
        // the screens back to the built-in mode.
        self.native_transport.release();
        self.native_transport = Box::new(NoHardware);
        self.recording = Recording::default();
        // It lets go of the keys that it holds.
        self.playback_control.stop_playing();
        let asked = Instant::now();
        while self.playback_control.playing().is_some() && asked.elapsed() < Duration::from_secs(2)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.dispatcher
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_mode(DispatchMode::EditingPreview);
        self.pictures.take();
        self.native_hid_loop.take();
        self.foreground_watcher.take();
        self.dispatcher
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .release_all_held();
        self.native_tray.take();
        self.obs.shutdown();
        self.discord.shutdown();
        self.streamlabs.shutdown();
    }

    fn suspend_input(&self) {
        self.input_enabled.store(false, Ordering::Release);
        self.playback_control.set_mode(DispatchMode::EditingPreview);
        if let Some(worker) = &self.native_hid_loop {
            worker.invalidate_pending();
        }
    }

    /// Serve until the caller requests shutdown; idle listeners are checked every 20ms.
    ///
    /// A slow request can keep the server from noticing for seconds, and Windows gives little
    /// time at the end of a session. So another thread gives the modules back and lets go of the
    /// held keys at once.
    pub fn serve_until(&mut self, stop: &AtomicBool) -> io::Result<()> {
        let mut modules = self.release_transport.take();
        let dispatcher = Arc::clone(&self.dispatcher);
        let input_enabled = Arc::clone(&self.input_enabled);
        let playback = self.playback_control.clone();
        let pictures = self.pictures.as_ref().map(Pictures::stop_flag);
        let (served, serving) = std::sync::mpsc::channel::<()>();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    // Disconnected as soon as the server has ended in another way.
                    if serving.recv_timeout(Duration::from_millis(20))
                        != Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                    {
                        return;
                    }
                }
                input_enabled.store(false, Ordering::Release);
                playback.set_mode(DispatchMode::EditingPreview);
                if let Some(pictures) = pictures {
                    pictures.store(true, Ordering::Release);
                }
                if let Some(modules) = &mut modules {
                    modules.release();
                }
                let mut dispatcher = dispatcher.lock().unwrap_or_else(|e| e.into_inner());
                dispatcher.set_mode(DispatchMode::EditingPreview);
                dispatcher.release_all_held();
            });
            // Dropped at the end of this block, also on an error or a panic.
            let _served = served;
            self.serve_loop(stop)
        })
    }

    fn serve_loop(&mut self, stop: &AtomicBool) -> io::Result<()> {
        self.listener.set_nonblocking(true)?;
        let mut refresh = Instant::now();
        let mut visitors = Vec::new();
        while !stop.load(Ordering::Acquire) && !self.exit_requested {
            if self.native_tray.is_some() {
                if Instant::now() >= refresh {
                    let _ = self.tray_state();
                    refresh = Instant::now() + Duration::from_secs(2);
                }
                let view = self.tray.view();
                let command = self.native_tray.as_mut().unwrap().pump(&view)?;
                if let Some(command) = command {
                    if let TrayCommand::OpenConsole { .. } = command {
                        if let Some(TrayCommand::OpenConsole { url }) = self.tray.activate(&command)
                        {
                            let port = self.local_addr()?.port();
                            if hub_win32::console_window::open(port).is_err() {
                                let url = ActionKind::OpenUrl { url };
                                let _ = hub_win32::Win32ActionBackend.execute(&url);
                            }
                        }
                    } else {
                        let _ = self.tray_command(command_json(&command).to_string().as_bytes());
                    }
                }
            }
            if !self.serve_visitors(&mut visitors) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        if let Ok(address) = self.local_addr() {
            hub_win32::console_window::close(address.port());
        }
        self.shutdown();
        Ok(())
    }

    /// Answers at most one request of every open connection. Returns whether there was any.
    ///
    /// Connections stay open. A browser that has to make a new one for each request fails now and
    /// then, because Windows does not answer the attempt. One that says nothing holds up nobody.
    fn serve_visitors(&mut self, visitors: &mut Vec<(TcpStream, Instant)>) -> bool {
        while let Ok((stream, _)) = self.listener.accept() {
            if visitors.len() >= MAX_VISITORS {
                visitors.remove(0);
            }
            visitors.push((stream, Instant::now()));
        }
        let mut served = false;
        // The one that waited longest is at the front.
        for (mut stream, since) in std::mem::take(visitors) {
            let said = stream
                .set_nonblocking(true)
                .and_then(|()| stream.peek(&mut [0]));
            match said {
                Ok(0) => (),
                Ok(_) => {
                    served = true;
                    match self.answer(&mut stream, true) {
                        Ok(true) => visitors.push((stream, Instant::now())),
                        Ok(false) => (),
                        // A client disconnect must not terminate the settings service.
                        Err(e) => eprintln!("connection failed: {}", e.kind()),
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if since.elapsed() < VISIT {
                        visitors.push((stream, since));
                    }
                }
                Err(_) => (),
            }
        }
        visitors.sort_by_key(|(_, since)| *since);
        served
    }

    /// Processes one connection; dispatcher changes are serialized with foreground polling.
    pub fn serve_one(&mut self) -> io::Result<()> {
        let (mut stream, _) = self.listener.accept()?;
        self.answer(&mut stream, false).map(|_| ())
    }

    /// Answers one request. Returns whether the connection stays open for another one.
    fn answer(&mut self, stream: &mut TcpStream, keep: bool) -> io::Result<bool> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let request = match read_request(stream) {
            Ok(request) => request,
            Err((status, message)) => {
                let body = json!({"error":hub_lang::tr(message)}).to_string();
                let kind = "application/json";
                respond(stream, status, kind, body.as_bytes(), None, false)?;
                hang_up(stream);
                return Ok(false);
            }
        };
        let keep = keep && request.keep;
        self.reply(stream, &request, keep).map(|()| keep)
    }

    fn reply(&mut self, stream: &mut TcpStream, request: &Request, keep: bool) -> io::Result<()> {
        let port = self.local_addr()?.port();
        let allowed_host = |value: &str| {
            value == format!("localhost:{port}")
                || value == format!("127.0.0.1:{port}")
                || (port == 80 && matches!(value, "localhost" | "127.0.0.1"))
        };
        if !allowed_host(&request.host)
            || request
                .origin
                .as_deref()
                .is_some_and(|o| !o.strip_prefix("http://").is_some_and(allowed_host))
        {
            return respond(
                stream,
                403,
                "application/json",
                b"{\"error\":\"local origin required\"}",
                None,
                keep,
            );
        }
        let origin = request.origin.as_deref();
        if request.method == "OPTIONS" {
            return respond(stream, 204, "application/json", b"", origin, keep);
        }
        if request.method == "GET" {
            if let Some((kind, body)) = asset(&request.path) {
                return respond(stream, 200, kind, body, origin, keep);
            }
            let film = request.path.strip_prefix(PIECES);
            if let Some(id) = film.and_then(|path| path.strip_suffix("/film")) {
                if let Ok(film) = self.converter.film(id) {
                    return respond(stream, 200, "video/mp4", &film, origin, keep);
                }
            }
        }
        // Another website cannot send this kind either without asking first.
        let piece = request.method == "PUT" && request.path.starts_with(PIECES);
        let expected = if piece {
            "application/octet-stream"
        } else {
            "application/json"
        };
        let result = if matches!(request.method.as_str(), "POST" | "PUT")
            && request.content_type.split(';').next() != Some(expected)
        {
            Err((415, "another content type is required"))
        } else {
            self.route(request)
        };
        let (status, body) = match result {
            Ok(value) => (200, value),
            Err((status, error)) => (status, json!({"error":hub_lang::tr(error)})),
        };
        respond(
            stream,
            status,
            "application/json; charset=utf-8",
            body.to_string().as_bytes(),
            origin,
            keep,
        )
    }

    fn route(&mut self, req: &Request) -> ApiResult {
        match (req.method.as_str(), req.path.as_str()) {
            ("POST", "/api/profiles/import/inspect") => return self.inspect_import(&req.body),
            ("POST", "/api/profiles/import/commit") => return self.commit_import(&req.body),
            ("GET", "/api/integrations/status") => return self.integrations(),
            ("PUT", "/api/integrations/discord/config") => {
                return self.discord.configure(&req.body)
            }
            ("PUT", "/api/integrations/streamlabs/config") => {
                return self.streamlabs.configure(&req.body)
            }
            ("GET", "/api/integrations/obs/status") => return self.obs.status(),
            ("PUT", "/api/integrations/obs/config") => return self.obs.configure(&req.body),
            ("GET", "/api/integrations/obs/names") => return Ok(self.obs.names()),
            ("GET", "/api/alerts") => return Ok(self.alerts.describe()),
            ("PUT", "/api/alerts") => return self.alerts.put(&req.body),
            ("POST", "/api/alerts/try") => {
                let result = self.alerts.try_out(&req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("GET", "/api/language") => return Ok(self.language.describe()),
            ("PUT", "/api/language") => return self.choose_language(&req.body),
            ("GET", "/api/window") => return Ok(self.closing.describe()),
            ("PUT", "/api/window") => return self.closing.put(&req.body),
            ("GET", path) if path.starts_with(LANGUAGE) => {
                return language::texts(&path[LANGUAGE.len()..])
            }
            ("GET", "/api/autostart/status") => return self.autostart.status(),
            ("PUT", "/api/autostart") => return self.autostart.configure(&req.body),
            ("GET", "/api/audio/endpoints") => {
                return audio_devices::describe(self.native, &self.audio)
                    .map_err(|_| (503, "暫時讀不到這台電腦的音訊裝置"))
            }
            ("GET", "/api/diagnostics/bundle") => return self.diagnostics(),
            ("POST", "/api/display/preview") => return crate::preview::preview(&req.body),
            ("POST", "/api/display/apply") => return self.apply_display(&req.body),
            ("GET", "/api/activity") => return Ok(self.recent_activity()),
            ("GET", "/api/pictures") => {
                let mut list = self.lock_pictures().list();
                list["panels"] = self.panels();
                return Ok(list);
            }
            ("PUT", "/api/pictures") => {
                let result = self.lock_pictures().put(&req.body, &self.config)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("POST", "/api/pictures/resend") => {
                if let Some(pictures) = &self.pictures {
                    pictures.send_again();
                }
                return Ok(json!({"requested": true}));
            }
            ("GET", path) if path.starts_with("/api/pictures/") => {
                return self.lock_pictures().get(&path["/api/pictures/".len()..]);
            }
            // What the page draws once for each style; `skins.rs` says what it is.
            ("GET", path) if path.starts_with(SKINS) => {
                return self.gauges.skins().describe(&path[SKINS.len()..]);
            }
            ("PUT", path) if path.starts_with(SKINS) => {
                let result = (self.gauges.skins()).put(&path[SKINS.len()..], &req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("GET", path) if path.starts_with("/api/dial-words/") => {
                return self.gauges.dial_words(&path["/api/dial-words/".len()..]);
            }
            ("GET", "/api/wall") => return Ok(self.wall.describe()),
            ("GET", path) if path.starts_with("/api/wall/cover/") => {
                return self.wall.cover(&path["/api/wall/cover/".len()..]);
            }
            ("GET", "/api/brightness") => return Ok(self.brightness()),
            ("PUT", "/api/brightness/modules") => {
                let result = self.backlight.put(&req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("GET", "/api/ai") => return Ok(self.accounts.describe()),
            ("PUT", "/api/ai") => {
                let result = self.accounts.configure(&req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("POST", "/api/ai/refresh") => return self.accounts.refresh(),
            ("POST", "/api/ai/accounts") => return self.accounts.add(&req.body),
            ("POST", "/api/ai/accounts/name") => return self.accounts.rename(&req.body),
            ("POST", "/api/ai/accounts/sign-in") => return self.accounts.sign_in(&req.body),
            ("POST", "/api/ai/accounts/remove") => {
                let result = self.accounts.remove(&req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("GET", "/api/weather") => return Ok(json!({"place": self.weather.place()})),
            ("PUT", "/api/weather") => {
                let result = self.weather.choose(&req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("POST", "/api/weather/search") => return self.weather.search(&req.body),
            ("PUT", "/api/brightness/away") => {
                let result = self.backlight.follow(&req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("POST", "/api/brightness/computer") => return self.set_brightness(&req.body),
            ("POST", "/api/record/start") => {
                // Otherwise a sequence and the user would type at the same time.
                self.playback_control.stop_playing();
                return self.recording.start(self.native, &req.body);
            }
            ("GET", "/api/pointer") => {
                let (x, y) = if self.native {
                    hub_win32::input::pointer().ok_or((503, "no pointer"))?
                } else {
                    (640, 360)
                };
                return Ok(json!({"x": x, "y": y}));
            }
            ("GET", "/api/record") => return Ok(self.recording.look()),
            ("POST", "/api/record/stop") => return self.recording.stop(),
            ("POST", "/api/play/stop") => {
                return Ok(json!({"stopped": self.playback_control.stop_playing()}));
            }
            ("GET", "/api/apps") => return Ok(self.apps()),
            ("POST", "/api/apps/icon") => return self.app_icon(&req.body),
            ("GET", "/api/media/now-playing") => return Ok(self.now_playing.to_json()),
            ("GET", path) if path.starts_with("/api/media/now-playing/face/") => {
                return self.now_playing.face(
                    &path["/api/media/now-playing/face/".len()..],
                    Some(self.gauges.skins()),
                );
            }
            ("GET", path) if path.starts_with("/api/key-faces/") => {
                return self.gauges.key_faces(&path["/api/key-faces/".len()..]);
            }
            ("GET", "/api/live-state") => return Ok(self.live_state()),
            ("POST", "/api/timers/toggle") => return self.toggle_timer(&req.body),
            ("POST", "/api/timers/reset") => return self.reset_timer(&req.body),
            ("GET", "/api/backup/export") => {
                return backup::export_bundle(&self.config, &self.config_dir)
            }
            ("GET", "/api/history") => return self.history.list(&self.config),
            ("POST", "/api/history/restore") => return self.restore_state(&req.body),
            ("POST", "/api/backup/restore") => return self.restore_backup(&req.body),
            ("GET", "/api/audio/programs") => {
                let programs = match (self.native, self.computer) {
                    (false, _) => vec!["chrome.exe".into(), "spotify.exe".into()],
                    (true, true) => std::thread::spawn(hub_win32::audio::programs_with_sound)
                        .join()
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                return Ok(json!({"programs": programs}));
            }
            ("POST", "/api/wall/source") => return self.converter.begin(&req.body),
            ("POST", "/api/wall/source/done") => {
                self.converter.clear();
                return Ok(json!({"done": true}));
            }
            ("PUT", path) if path.starts_with(PIECES) => {
                return self.converter.piece(&path[PIECES.len()..], &req.body);
            }
            ("GET", path) if path.starts_with(PIECES) => {
                return self.converter.state(&path[PIECES.len()..]);
            }
            ("POST", path) if path.starts_with("/api/wall/") => {
                let result = self.wall.post(&path["/api/wall/".len()..], &req.body)?;
                self.look_at_pictures();
                return Ok(result);
            }
            ("POST", "/api/plugins/inspect") => return crate::plugin_inspect::inspect(&req.body),
            ("GET", "/api/tray/state") => return self.tray_state(),
            ("POST", "/api/tray/command") => return self.tray_command(&req.body),
            _ => (),
        }
        if req.method == "POST" && req.path == "/api/simulate/event" {
            return self.simulate(&req.body);
        }
        if req.method == "GET" {
            // A sleeping macro must not freeze health checks or the tray message pump.
            if let Ok(dispatcher) = self.dispatcher.try_lock() {
                self.config.active_profile_id = dispatcher.active_profile_id().into();
            }
            return match req.path.as_str() {
                "/api/health" => Ok(json!({"version":env!("CARGO_PKG_VERSION"),
                    "mode":if self.native {"native"} else {"virtual"},
                    "dispatch_mode":if self.preview || self.paused {"editing_preview"} else {"active"},
                    "official_software":OfficialSoftwareProbe::scan(),
                    "active_profile_id":self.config.active_profile_id,
                    "native_input_available":self.native_hid_loop.as_ref().is_some_and(NativeHidLoop::is_active),
                    "tray_active":self.native_tray.is_some(),
                    "foreground_watcher_active":self.foreground_watcher_active()})),
                "/api/devices" => {
                    let devices = if self.native {
                        self.native_transport.discover()
                    } else {
                        VirtualHubTransport::full_six_module_kit().discover()
                    }
                    .map_err(|_| (503, "device discovery unavailable"))?;
                    Ok(json!({"modules":connected_modules(&devices), "devices":devices}))
                }
                "/api/config" => Ok(json!(self.config)),
                "/api/config/export" => {
                    let exported = hub_profiles::export_verified_clean(&self.config)
                        .map_err(|_| (422, "無法確認設定檔已清理完成，請先檢查內容"))?;
                    let config: Value = serde_json::from_str(&exported.json)
                        .map_err(|_| (500, "無法產生乾淨設定檔"))?;
                    Ok(
                        json!({"config":config, "cleaned_count":exported.cleanup.by_sanitizers + exported.cleanup.by_final_scan.total()}),
                    )
                }
                _ => Err((404, "route not found")),
            };
        }
        if req.method == "POST"
            && req.path == "/api/mode"
            && serde_json::from_slice::<Value>(&req.body)
                .is_ok_and(|body| body["mode"] == "editing_preview")
        {
            self.suspend_input();
        }
        let shared = Arc::clone(&self.dispatcher);
        let mut dispatcher = shared.lock().unwrap_or_else(|e| e.into_inner());
        self.config.active_profile_id = dispatcher.active_profile_id().into();
        match (req.method.as_str(), req.path.as_str()) {
            ("PUT", "/api/config") | ("POST", "/api/config/import") => {
                let mut config: AppConfig = if req.path.ends_with("/import") {
                    let raw = std::str::from_utf8(&req.body).map_err(|_| (400, "invalid JSON"))?;
                    let mut imported = AppConfig::import_json(raw)
                        .map_err(|_| (400, "invalid configuration JSON"))?;
                    imported.revision = self.config.revision;
                    imported
                } else {
                    serde_json::from_slice(&req.body)
                        .map_err(|_| (400, "invalid configuration JSON"))?
                };
                validate_config(&config)?;
                if config.revision != self.config.revision {
                    return Err((409, "configuration changed; reload before saving"));
                }
                config.revision = config
                    .revision
                    .checked_add(1)
                    .ok_or((400, "revision overflow"))?;
                self.history.before(&self.config, &config);
                self.store
                    .save(&config)
                    .map_err(|_| (500, "configuration could not be saved"))?;
                let manual_selection = req.path.ends_with("/import")
                    || serde_json::from_slice::<Value>(&req.body)
                        .ok()
                        .is_some_and(|body| body["manual_profile_selection"] == true);
                dispatcher.replace_config(config.clone(), manual_selection);
                if let Some(worker) = &self.native_hid_loop {
                    worker.invalidate_pending();
                }
                dispatcher.set_mode(if self.preview || self.paused {
                    DispatchMode::EditingPreview
                } else {
                    DispatchMode::Active
                });
                self.config = config;
                // Whoever changes a key wants to see it.
                self.wall.touch();
                self.look_at_pictures();
                Ok(json!(self.config))
            }
            ("POST", "/api/dial-page") => {
                let body: Value =
                    serde_json::from_slice(&req.body).map_err(|_| (400, "invalid JSON"))?;
                let at = body["page"]
                    .as_u64()
                    .and_then(|at| usize::try_from(at).ok());
                if !at.is_some_and(|at| dispatcher.show_dial_page(at)) {
                    return Err((404, "螢幕旋鈕沒有這個畫面"));
                }
                self.look_at_pictures();
                Ok(json!({"page": at}))
            }
            ("POST", "/api/knob-mode") => {
                let body: Value =
                    serde_json::from_slice(&req.body).map_err(|_| (400, "invalid JSON"))?;
                let model: Option<ModuleModel> = serde_json::from_value(body["model"].clone()).ok();
                let number = |name: &str| body[name].as_u64().and_then(|n| u8::try_from(n).ok());
                let (Some(model), Some(index), Some(mode)) =
                    (model, number("control_index"), number("mode"))
                else {
                    return Err((400, "invalid knob"));
                };
                if !dispatcher.set_mode_of(&model, index, mode) {
                    return Err((404, "這顆旋鈕沒有這種用途"));
                }
                self.look_at_pictures();
                Ok(json!({"mode": mode}))
            }
            ("POST", "/api/mode") => {
                let body: Value =
                    serde_json::from_slice(&req.body).map_err(|_| (400, "invalid JSON"))?;
                self.preview = match body["mode"].as_str() {
                    Some("active") => false,
                    Some("editing_preview") => true,
                    _ => return Err((400, "invalid mode")),
                };
                self.input_enabled
                    .store(!self.preview && !self.paused, Ordering::Release);
                dispatcher.set_mode(if self.preview || self.paused {
                    DispatchMode::EditingPreview
                } else {
                    DispatchMode::Active
                });
                Ok(
                    json!({"mode":if self.preview {"editing_preview"} else {"active"},"held_keys_released":true}),
                )
            }
            ("POST", "/api/simulate/foreground") => {
                if self.native {
                    return Err((409, "simulation is available only in virtual mode"));
                }
                let body: Value =
                    serde_json::from_slice(&req.body).map_err(|_| (400, "invalid JSON"))?;
                let process = if body.is_null() {
                    None
                } else if body.is_object() {
                    match body.get("process_name") {
                        Some(Value::String(name)) => Some(name.as_str()),
                        Some(Value::Null) => None,
                        _ => return Err((400, "process_name must be a string or null")),
                    }
                } else {
                    return Err((400, "expected object or null"));
                };
                let switched = dispatcher.on_foreground_process_changed(process);
                self.config.active_profile_id = dispatcher.active_profile_id().into();
                Ok(
                    json!({"active_profile_id":dispatcher.active_profile_id(), "switched":switched.is_some()}),
                )
            }
            _ => Err((404, "route not found")),
        }
    }

    fn lock_pictures(&self) -> std::sync::MutexGuard<'_, PictureStore> {
        let store = self.store_of_pictures.lock();
        store.unwrap_or_else(|e| e.into_inner())
    }

    fn look_at_pictures(&self) {
        if let Some(pictures) = &self.pictures {
            pictures.look();
        }
    }

    /// Asked for about once a second while the page is in view, so it waits for nothing.
    fn recent_activity(&self) -> Value {
        let volume = self.native.then(|| (self.volume)()).flatten();
        let volume = volume.map(|(percent, muted)| json!({"percent": percent, "muted": muted}));
        let (at, pages) = self.dial_shows();
        let shown = pages.get(at.unwrap_or(0)).copied();
        let all = (pages.len() > 1).then(|| -> Vec<_> {
            let all = pages.iter();
            all.map(|shown| self.gauges.describe(Some(*shown)))
                .collect()
        });
        json!({"events": activity::describe(&self.activity), "volume": volume,
            "readings": self.gauges.describe(shown), "dial_page": at, "dial_readings": all, "panels": self.panels(),
            "notice": self.alerts.now(),
            "dark": self.backlight.is_dark(), "resting": self.wall.is_resting(), "active_profile_id": self.active_now(),
            "knob_modes": self.knob_modes(), "playing": self.playing(),
            "ended": self.playback_control.ended()})
    }

    /// The sequence that runs on its own, and the key that has started it.
    fn playing(&self) -> Value {
        let playing = self.playback_control.playing();
        playing.map_or(Value::Null, |(control, name)| {
            json!({"name": name, "model": control.model, "control_index": control.index})
        })
    }

    /// The page that is in use, as far as it is known without waiting for a macro.
    fn active_now(&self) -> String {
        let dispatcher = self.dispatcher.try_lock();
        dispatcher.map_or_else(
            |_| self.config.active_profile_id.clone(),
            |now| now.active_profile_id().to_owned(),
        )
    }

    /// `null` while a macro runs.
    fn knob_modes(&self) -> Value {
        let Ok(dispatcher) = self.dispatcher.try_lock() else {
            return Value::Null;
        };
        (dispatcher.knob_modes().iter())
            .map(|(model, index, mode)| {
                json!({"model": model.as_code(), "control_index": index, "mode": mode})
            })
            .collect()
    }

    /// What the screen dial shows by itself, and which of it now: `null` while a macro runs.
    fn dial_shows(&self) -> (Option<usize>, Vec<hub_flow::Shown>) {
        let now = self.dispatcher.try_lock().ok();
        let at = now.map(|now| now.dial_page(std::time::Instant::now()));
        let id = &self.config.active_profile_id;
        let page = self.config.profiles.iter().find(|p| p.id == *id);
        (at, page.map(|p| p.dial_pages()).unwrap_or_default())
    }

    /// `computer`: the level of every screen that can be changed.
    fn brightness(&self) -> Value {
        let computer = match (self.native, self.computer) {
            (false, _) => vec![50],
            (true, true) => hub_win32::brightness::levels(),
            _ => Vec::new(),
        };
        json!({"modules": self.backlight.describe(), "computer": computer,
            "dark_when_away": self.backlight.follows()})
    }

    fn set_brightness(&self, raw: &[u8]) -> ApiResult {
        const WRONG: (u16, &str) = (400, "亮度請填 0 到 100");
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let level = body["level"].as_u64().filter(|n| *n <= 100).ok_or(WRONG)? as u8;
        if self.native {
            let to = hub_win32::brightness::Change::To(level);
            let done = self.computer && hub_win32::brightness::change(to).is_ok();
            if !done {
                return Err((422, "這台電腦的螢幕不讓程式調亮度，請用螢幕上的按鈕"));
            }
        }
        Ok(json!({"level": level}))
    }

    /// Everything that a key can open.
    fn apps(&self) -> Value {
        if !self.native {
            let sample = |name: &str, id: &str| json!({"name": name, "program": format!("shell:AppsFolder\\{id}")});
            return json!({"apps": [sample(hub_lang::tr("小算盤（模擬）"), "sample.calculator"), sample(hub_lang::tr("記事本（模擬）"), "sample.notepad")]});
        }
        let apps = if self.computer {
            hub_win32::apps::installed()
        } else {
            Vec::new()
        };
        let apps = apps.iter();
        let apps = apps.map(|app| json!({"name": app.name, "program": app.program}));
        json!({"apps": apps.collect::<Vec<_>>()})
    }

    /// Extracts the real Windows icon of a program as a PNG (base64) for key faces.
    fn app_icon(&self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "格式不正確"))?;
        let program = body["program"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or((400, "請先選擇一個程式"))?;
        let side = body["side"].as_u64().unwrap_or(72).clamp(16, 240) as u32;

        let rgba = if self.native && self.computer {
            hub_win32::apps::icon_rgba(program, side)
        } else {
            // Virtual mode: return a clean synthetic demo badge PNG so the UI flow can be tested.
            let mut pixels = vec![0u8; (side * side * 4) as usize];
            for y in 0..side {
                for x in 0..side {
                    let at = ((y * side + x) * 4) as usize;
                    let border = x < 6 || y < 6 || x + 6 >= side || y + 6 >= side;
                    pixels[at] = if border { 64 } else { 36 };
                    pixels[at + 1] = if border { 156 } else { 88 };
                    pixels[at + 2] = if border { 255 } else { 210 };
                    pixels[at + 3] = 255;
                }
            }
            Some((side, side, pixels))
        };

        let Some((w, h, pixels)) = rgba else {
            return Ok(json!({"available": false, "png": null}));
        };
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|_| (500, "圖示編碼失敗"))?;
            writer
                .write_image_data(&pixels)
                .map_err(|_| (500, "圖示編碼失敗"))?;
        }
        Ok(json!({
            "available": true,
            "width": w,
            "height": h,
            "png": crate::preview::encode_base64(&png_bytes),
        }))
    }

    /// Live desktop & timer state for real-time console indicators (muted red, countdown MM:SS).
    fn live_state(&self) -> Value {
        let (volume_percent, muted) = self.gauges.volume_state();
        let temperature_c = self.gauges.temperature_peak();
        let timers = lock_timers(&self.timers).snapshot(Instant::now());
        json!({
            "muted": muted,
            "volume_percent": volume_percent,
            "temperature_c": temperature_c,
            "timers": timers["timers"],
            "flashing": timers["flashing"],
            "now_playing": self.now_playing.state(),
        })
    }

    fn toggle_timer(&self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "格式不正確"))?;
        let model: ModuleModel =
            serde_json::from_value(body["model"].clone()).unwrap_or(ModuleModel::M4315);
        let index = body["control_index"].as_u64().unwrap_or(0).min(255) as u8;
        let seconds = body["seconds"].as_u64().unwrap_or(300).clamp(5, 86_400) as u32;
        let mode = match body["mode"].as_str() {
            Some("pomodoro") => hub_actions::TimerMode::Pomodoro,
            Some("stopwatch") => hub_actions::TimerMode::Stopwatch,
            _ => hub_actions::TimerMode::Countdown,
        };
        let flash_seconds = body["flash_seconds"].as_u64().unwrap_or(6).clamp(1, 30) as u8;
        let summary = lock_timers(&self.timers).toggle(
            TimerKey {
                model,
                control_index: index,
            },
            seconds,
            mode,
            flash_seconds,
            Instant::now(),
        );
        self.look_at_pictures();
        Ok(json!({
            "summary": summary,
            "state": lock_timers(&self.timers).snapshot(Instant::now()),
        }))
    }

    fn reset_timer(&self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "格式不正確"))?;
        let model: ModuleModel =
            serde_json::from_value(body["model"].clone()).unwrap_or(ModuleModel::M4315);
        let index = body["control_index"].as_u64().unwrap_or(0).min(255) as u8;
        lock_timers(&self.timers).reset(&TimerKey {
            model,
            control_index: index,
        });
        self.look_at_pictures();
        Ok(json!({"reset": true}))
    }

    fn restore_backup(&mut self, raw: &[u8]) -> ApiResult {
        let (config, summary) = backup::restore_bundle(raw, &self.config_dir, &self.store)?;
        self.replace_all(config)?;
        Ok(json!({
            "summary": summary,
            "config": self.config,
        }))
    }

    /// Back to a state that was kept. The present one is kept too, so this can be taken back.
    fn restore_state(&mut self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "invalid JSON"))?;
        let config = body["time"]
            .as_u64()
            .and_then(|time| self.history.read(time));
        self.replace_all(config.ok_or((404, "找不到那一次的設定，請重新整理清單"))?)?;
        Ok(json!({ "config": self.config }))
    }

    fn replace_all(&mut self, mut config: AppConfig) -> Result<(), (u16, &'static str)> {
        validate_config(&config)?;
        self.history.forget_sitting();
        self.history.before(&self.config, &config);
        config.revision = self.config.revision.saturating_add(1);
        self.store
            .save(&config)
            .map_err(|_| (500, "還原後寫入設定檔失敗"))?;
        self.config = config.clone();
        self.dispatcher
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace_config(config, true);
        self.look_at_pictures();
        Ok(())
    }

    /// The names that the program gave the keys go along, and the pictures with them.
    fn choose_language(&mut self, raw: &[u8]) -> ApiResult {
        let before = self.language.put(raw)?;
        if before != hub_lang::current() {
            let mut config = self.config.clone();
            if language::rename(&mut config, before) {
                self.replace_all(config)?;
            }
            if let Some(pictures) = &self.pictures {
                pictures.send_again();
            }
        }
        Ok(self.language.describe())
    }

    /// The panels that show pictures, and whether they got them.
    fn panels(&self) -> Value {
        self.pictures.as_ref().map_or(json!([]), Pictures::panels)
    }

    fn apply_display(&mut self, body: &[u8]) -> ApiResult {
        // The pipeline remembers what is on the virtual screens; the reports are not kept.
        let mut simulated = VirtualHubTransport::full_six_module_kit();
        let transport: &mut dyn HidTransport = if self.native {
            &mut *self.native_transport
        } else {
            &mut simulated
        };
        let mut result = display::apply(body, &self.display, transport)?;
        if self.native {
            // A module never says whether it shows a picture.
            result["verified"] = json!(false);
            result["message"] = json!(hub_lang::tr("已送出，請看裝置確認"));
        }
        Ok(result)
    }

    /// Works without the devices too: that they cannot be listed is worth reporting.
    fn diagnostics(&self) -> ApiResult {
        let devices = if self.native {
            self.native_transport.discover()
        } else {
            VirtualHubTransport::full_six_module_kit().discover()
        };
        let report = DiagnosticReport::collect(
            devices.ok().as_deref(),
            &OfficialSoftwareProbe::scan(),
            Some(&self.config),
        );
        serde_json::from_str(&report.to_clean_json()).map_err(|_| (500, "無法產生診斷報告"))
    }

    /// Whether a password or token is there, never what it is.
    fn integrations(&self) -> ApiResult {
        let mut obs = self.obs.status()?;
        obs["token_configured"] = obs["password_configured"].clone();
        Ok(json!({
            "obs": obs,
            "discord": self.discord.status()?,
            "streamlabs": self.streamlabs.status()?,
        }))
    }

    fn inspect_import(&mut self, body: &[u8]) -> ApiResult {
        self.pending_imports
            .retain(|_, (created, _)| created.elapsed() < Duration::from_secs(600));
        if self.pending_imports.len() >= 8 {
            return Err((429, "待確認的設定檔太多，請十分鐘後再試或重新啟動"));
        }
        let raw = std::str::from_utf8(body).map_err(|_| (400, "請選擇正確的設定檔"))?;
        let pending = ProfileImportInspector::default()
            .inspect(raw)
            .map_err(|_| (400, "無法讀取設定檔，請確認格式與版本"))?;
        self.next_review = self
            .next_review
            .checked_add(1)
            .ok_or((503, "請重新啟動後再匯入"))?;
        let seed = RandomState::new();
        let review_id = format!(
            "review-{:016x}{:016x}",
            seed.hash_one((self.next_review, 0)),
            seed.hash_one((self.next_review, 1))
        );
        let response = json!({"review_id":review_id, "report":pending.report(),
            "summary":pending.report().summary().text, "expires_in_seconds":600});
        self.pending_imports
            .insert(review_id, (Instant::now(), pending));
        Ok(response)
    }

    fn commit_import(&mut self, body: &[u8]) -> ApiResult {
        let value: Value = serde_json::from_slice(body).map_err(|_| (400, "請先檢查設定檔"))?;
        let object = value.as_object().ok_or((400, "請先檢查設定檔"))?;
        if object.keys().any(|key| {
            !matches!(
                key.as_str(),
                "review_id" | "decision" | "selected_ids" | "conflict_policy"
            )
        }) {
            return Err((400, "只能確認已檢查的設定檔，不能在確認時更換內容"));
        }
        // This API intentionally never exposes ReplaceExisting.
        if object
            .get("conflict_policy")
            .is_some_and(|policy| policy != "rename_on_conflict")
        {
            return Err((400, "為保留原設定頁，同名頁面會自動更名"));
        }
        let decision = match value["decision"].as_str() {
            Some("approve_all") => ConsentDecision::ApproveAll,
            Some("safe_only") => ConsentDecision::SafeOnly,
            Some("selected_ids") => {
                let ids = value["selected_ids"]
                    .as_array()
                    .ok_or((400, "請選擇要允許的按鍵"))?
                    .iter()
                    .map(|id| {
                        id.as_u64()
                            .and_then(|n| usize::try_from(n).ok())
                            .ok_or((400, "按鍵選項無效"))
                    })
                    .collect::<Result<BTreeSet<_>, _>>()?;
                ConsentDecision::ApproveItems { ids }
            }
            _ => return Err((400, "請選擇匯入方式")),
        };
        let id = value["review_id"].as_str().ok_or((400, "請先檢查設定檔"))?;
        let (created, pending) = self
            .pending_imports
            .remove(id)
            .ok_or((409, "這份檢查已失效，請重新選擇設定檔"))?;
        if created.elapsed() >= Duration::from_secs(600) {
            return Err((409, "檢查已超過十分鐘，請重新選擇設定檔"));
        }
        let approved = pending
            .finish(&decision)
            .map_err(|_| (400, "按鍵選項不屬於這份檢查，請重新選擇設定檔"))?;
        let skipped = approved.skipped_count();
        let shared = Arc::clone(&self.dispatcher);
        let mut dispatcher = shared.lock().unwrap_or_else(|e| e.into_inner());
        let mut current = self.config.clone();
        current.active_profile_id = dispatcher.active_profile_id().into();
        let mut outcome = approved
            .merge_into(&current, ConflictPolicy::RenameOnConflict)
            .map_err(|_| (400, "無法加入設定頁，請重新檢查設定檔"))?;
        validate_config(&outcome.config)?;
        outcome.config.revision = current
            .revision
            .checked_add(1)
            .ok_or((400, "設定版本已滿"))?;
        self.store
            .save(&outcome.config)
            .map_err(|_| (500, "無法保存設定檔，原設定未變更，請重新檢查後再試"))?;
        dispatcher.replace_config(outcome.config.clone(), false);
        if let Some(worker) = &self.native_hid_loop {
            worker.invalidate_pending();
        }
        dispatcher.set_mode(if self.preview || self.paused {
            DispatchMode::EditingPreview
        } else {
            DispatchMode::Active
        });
        self.config = outcome.config;
        self.look_at_pictures();
        Ok(json!({"config":self.config, "profiles":outcome.profiles, "skipped_count":skipped}))
    }

    fn tray_state(&mut self) -> ApiResult {
        let devices = if self.native {
            self.native_transport.discover()
        } else {
            VirtualHubTransport::full_six_module_kit().discover()
        };
        // Discovery must never prevent an emergency pause or orderly shutdown.
        let device_discovery_available = devices.is_ok();
        let modules_detected = devices.map_or(0, |devices| devices.len());
        let active = self
            .dispatcher
            .try_lock()
            .map(|dispatcher| dispatcher.active_profile_id().to_string())
            .unwrap_or_else(|_| self.config.active_profile_id.clone());
        self.tray.update(TrayState {
            console_port: Some(
                self.local_addr()
                    .map_err(|_| (503, "console unavailable"))?
                    .port(),
            ),
            modules_detected,
            official_software_running: OfficialSoftwareProbe::scan().official_running,
            paused: self.paused,
            profiles: self
                .config
                .profiles
                .iter()
                .filter(|p| p.page_of.is_none())
                .map(|p| TrayProfile {
                    id: p.id.clone(),
                    // What the page calls it, too.
                    name: match p.name.as_str() {
                        "Default" => hub_lang::tr("我的日常").to_owned(),
                        name => name.to_owned(),
                    },
                })
                .collect(),
            active_profile_id: self.config.set_of(&active).to_owned(),
            language: hub_lang::current(),
        });
        let view = self.tray.view();
        let s = view.summary;
        Ok(
            json!({"summary":{"language":hub_lang::current(), "modules_detected":s.modules_detected,
            "official_software_running":s.official_software_running,"paused":s.paused,
            "profile_count":s.profile_count,"is_shutting_down":s.is_shutting_down},
            "menu":view.menu.items.iter().map(menu_json).collect::<Vec<_>>(),
            "device_discovery_available":device_discovery_available}),
        )
    }

    /// Must be called on the thread that subsequently runs the message/HTTP loop.
    pub fn enable_tray(&mut self) -> io::Result<()> {
        self.tray_state()
            .map_err(|_| io::Error::other("tray state unavailable"))?;
        self.native_tray = Some(hub_win32::tray_win32::NativeTray::new(&self.tray.view())?);
        Ok(())
    }

    fn tray_command(&mut self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "invalid JSON"))?;
        let command = match body["command"].as_str() {
            Some("pause") => TrayCommand::Pause,
            Some("resume") => TrayCommand::Resume,
            Some("shutdown") => TrayCommand::Shutdown,
            Some("select_profile") => TrayCommand::SelectProfile {
                id: body["id"]
                    .as_str()
                    .ok_or((400, "profile id required"))?
                    .into(),
            },
            _ => return Err((400, "unknown tray command")),
        };
        if matches!(command, TrayCommand::Pause | TrayCommand::Shutdown) {
            self.suspend_input();
        }
        if matches!(command, TrayCommand::Resume) {
            // Whatever else used the panel meanwhile may have left something on it.
            if let Some(pictures) = &self.pictures {
                pictures.send_again();
            }
        }
        self.tray_state()?;
        // Validate before persisting, and persist before changing the engine. A failed
        // save must never make a profile look selected when its edit was lost.
        if let TrayCommand::SelectProfile { id } = &command {
            if !self.config.profiles.iter().any(|p| p.id == *id) {
                return Err((400, "unknown profile"));
            }
            if self
                .dispatcher
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .active_profile_id()
                == id
            {
                return Err((409, "profile is already active"));
            }
            if self.tray.view().summary.is_shutting_down {
                return Err((409, "control is shutting down"));
            }
            let mut next = self.config.clone();
            next.active_profile_id.clone_from(id);
            next.revision = next
                .revision
                .checked_add(1)
                .ok_or((400, "revision overflow"))?;
            self.store
                .save(&next)
                .map_err(|_| (500, "configuration could not be saved"))?;
            self.config = next;
        }
        let Some(command) = self.tray.activate(&command) else {
            return Err((409, "tray command is no longer available"));
        };
        {
            let mut dispatcher = self.dispatcher.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(command, TrayCommand::SelectProfile { .. }) {
                if let Some(worker) = &self.native_hid_loop {
                    worker.invalidate_pending();
                }
            }
            command.run(&mut DaemonTrayEngine {
                dispatcher: &mut dispatcher,
                paused: &mut self.paused,
                preview: self.preview,
                exit_requested: &mut self.exit_requested,
            });
            self.input_enabled
                .store(!self.paused && !self.preview, Ordering::Release);
        }
        let mut result = self.tray_state()?;
        result["held_keys_released"] = json!(matches!(
            command,
            TrayCommand::Pause | TrayCommand::Shutdown | TrayCommand::SelectProfile { .. }
        ));
        Ok(result)
    }

    fn simulate(&mut self, raw: &[u8]) -> ApiResult {
        let shared = Arc::clone(&self.dispatcher);
        let mut dispatcher = shared.lock().unwrap_or_else(|e| e.into_inner());
        if self.native {
            return Err((409, "simulation is available only in virtual mode"));
        }
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "invalid JSON"))?;
        let model: ModuleModel =
            serde_json::from_value(body["model"].clone()).map_err(|_| (400, "invalid model"))?;
        let index = body["control_index"]
            .as_u64()
            .filter(|n| *n < u8::MAX as u64)
            .ok_or((400, "invalid control index"))? as u8;
        let kind = body["kind"].as_str().unwrap_or("press");
        let (opcode, value) = match (&model, kind) {
            (ModuleModel::M4315, "press") => (1, 1),
            (ModuleModel::M003K | ModuleModel::M131E, "press") => (3, 1),
            (ModuleModel::M003K | ModuleModel::M131E, "rotate")
            | (ModuleModel::M032LE, "rotate") => {
                let delta = body["value"]
                    .as_i64()
                    .filter(|v| (-127..=127).contains(v) && *v != 0)
                    .ok_or((400, "invalid rotation"))?;
                (
                    if model == ModuleModel::M032LE { 4 } else { 2 },
                    delta as i8 as u8,
                )
            }
            (ModuleModel::M005S, "move") => (
                5,
                body["value"]
                    .as_u64()
                    .filter(|n| *n <= 100)
                    .ok_or((400, "invalid fader percent"))? as u8,
            ),
            _ => return Err((400, "event does not match module")),
        };
        let device = format!("sim-{}-0", model.as_code().to_ascii_lowercase());
        let mut hub = VirtualHubTransport::full_six_module_kit();
        hub.inject_input(&device, vec![opcode, index, value])
            .map_err(|_| (400, "unknown virtual device"))?;
        let report = hub
            .poll_input(&device)
            .map_err(|_| (500, "simulation failed"))?
            .ok_or((500, "missing report"))?;
        let codec =
            StandardModuleCodec::for_model(model).map_err(|_| (400, "unsupported model"))?;
        let events = codec
            .decode_input(&device, &report)
            .map_err(|_| (400, "invalid control"))?;
        let mut outcomes = Vec::new();
        let mut steps = Vec::new();
        let mut failure = false;
        for event in events {
            match activity::handle(&mut dispatcher, &event, &self.activity) {
                Ok(Some(outcome)) => outcomes.push(outcome),
                Ok(None) => (),
                Err(_) => failure = true,
            }
            steps.extend_from_slice(dispatcher.last_steps());
        }
        // Every test is a complete gesture, including release on failed actions.
        dispatcher.release_all_held();
        if failure {
            return Err((422, "action blocked or failed; held keys released"));
        }
        self.config.active_profile_id = dispatcher.active_profile_id().into();
        Ok(
            json!({"outcomes":outcomes,"steps":steps,"preview":self.preview,"paused":self.paused,"held_keys_released":true,"released_key_count":dispatcher.backend().released_key_count,"active_profile_id":dispatcher.active_profile_id()}),
        )
    }
}

struct DaemonTrayEngine<'a> {
    dispatcher: &'a mut FlowDispatcher<DaemonBackend>,
    paused: &'a mut bool,
    preview: bool,
    exit_requested: &'a mut bool,
}

impl TrayEngine for DaemonTrayEngine<'_> {
    fn open_console(&mut self, _: &str) {}
    fn select_profile(&mut self, id: &str) {
        self.dispatcher.switch_profile(id);
    }
    fn set_paused(&mut self, paused: bool) {
        *self.paused = paused;
        self.dispatcher.set_mode(if paused || self.preview {
            DispatchMode::EditingPreview
        } else {
            DispatchMode::Active
        });
    }
    fn release_all_held(&mut self) {
        self.dispatcher.release_all_held();
    }
    fn exit(&mut self) {
        *self.exit_requested = true;
    }
}

fn command_json(command: &TrayCommand) -> Value {
    match command {
        TrayCommand::OpenConsole { .. } => json!({"command":"open_console"}),
        TrayCommand::SelectProfile { id } => json!({"command":"select_profile", "id":id}),
        TrayCommand::Pause => json!({"command":"pause"}),
        TrayCommand::Resume => json!({"command":"resume"}),
        TrayCommand::Shutdown => json!({"command":"shutdown"}),
    }
}

fn menu_json(item: &TrayMenuItem) -> Value {
    match item {
        TrayMenuItem::Status { label } => json!({"type":"status", "label":label}),
        TrayMenuItem::Command {
            label,
            is_checked,
            is_enabled,
            command,
        } => {
            json!({"type":"command", "label":label,"is_checked":is_checked,"is_enabled":is_enabled,"command":command_json(command)})
        }
        TrayMenuItem::Submenu { label, items } => {
            json!({"type":"submenu","label":label,"items":items.iter().map(menu_json).collect::<Vec<_>>()})
        }
        TrayMenuItem::Separator => json!({"type":"separator"}),
    }
}

/// The app that a key controls, if this program can connect to it.
fn connected_app(action: &ActionKind) -> Option<&'static str> {
    let ActionKind::ExternalPlugin { plugin_id, .. } = action else {
        return None;
    };
    match plugin_id.as_str() {
        "obs" => Some("OBS"),
        "discord" => Some("Discord"),
        "streamlabs" => Some("Streamlabs"),
        _ => None,
    }
}

fn validate_app_action(action: &ActionKind) -> Result<(), (u16, &'static str)> {
    if matches!(action, ActionKind::Alternate { .. }) {
        return Err((400, "actions in turn are for a single control"));
    }
    let error = match connected_app(action) {
        None => return Ok(()),
        Some("Discord") => (400, "invalid Discord action"),
        Some("Streamlabs") => (400, "invalid Streamlabs action"),
        Some(_) => (400, "invalid OBS action"),
    };
    match IntegrationAction::from_action_kind(action).and_then(|a| a.validate()) {
        // A clean export takes the channel out. The key says so until one is chosen.
        Ok(()) | Err(IntegrationError::MissingField("channel_id")) => Ok(()),
        Err(_) => Err(error),
    }
}

/// Most parts in the library of the user.
const MAX_PARTS: usize = 100;

fn validate_steps(steps: &[SequenceStep]) -> Result<(), (u16, &'static str)> {
    for step in steps {
        match step {
            SequenceStep::Action(action) => validate_app_action(action)?,
            SequenceStep::Input(InputStep::KeyDown(key) | InputStep::KeyUp(key))
                if hub_win32::keys::key_name_to_vk(key).is_none() =>
            {
                return Err((400, "unknown key"));
            }
            _ => {}
        }
    }
    Ok(())
}

fn validate_config(config: &AppConfig) -> Result<(), (u16, &'static str)> {
    if config.schema_version != 1
        || config.profiles.is_empty()
        || !config
            .profiles
            .iter()
            .any(|p| p.id == config.active_profile_id)
    {
        return Err((400, "invalid schema or active profile"));
    }
    if !config.pages_fit() {
        return Err((400, "a set of keys has at most ten pages"));
    }
    let mut turned = std::collections::HashSet::new();
    let fits =
        |one: &hub_flow::PictureTurn| one.turns < 4 && hub_hal::display_size(&one.model).is_some();
    if !(config.picture_turns.iter()).all(|one| fits(one) && turned.insert(&one.model)) {
        return Err((400, "invalid direction of the pictures"));
    }
    let mut parts = std::collections::HashSet::new();
    for part in &config.snippets {
        if !part.is_possible() || !parts.insert(&part.id) || parts.len() > MAX_PARTS {
            return Err((400, "invalid or duplicate part of a sequence"));
        }
        validate_steps(&part.steps)?;
    }
    let mut ids = std::collections::HashSet::new();
    for profile in &config.profiles {
        if profile.id.is_empty() || !ids.insert(&profile.id) {
            return Err((400, "duplicate or empty profile id"));
        }
        if !hub_flow::Light::all_exist(&profile.lights) {
            return Err((400, "invalid or duplicate light"));
        }
        if !hub_flow::KeyFace::all_exist(&profile.key_faces)
            || (profile.resting.as_ref()).is_some_and(|resting| !resting.is_possible())
        {
            return Err((400, "invalid or duplicate key value"));
        }
        if !profile.dial_is_possible() {
            return Err((400, "invalid values of the screen dial"));
        }
        validate_bindings(&profile.bindings, config)?;
    }
    let mut panels = std::collections::HashSet::new();
    for panel in &config.panels {
        if !panel.is_possible()
            || !panels.insert(&panel.id)
            || panels.len() > hub_flow::KeyPanel::MOST
        {
            return Err((400, "invalid or duplicate panel of the user"));
        }
        validate_bindings(&panel.bindings, config)?;
    }
    let mut boards = std::collections::HashSet::new();
    if !(config.boards.iter()).all(|board| board.is_possible() && boards.insert(&board.id))
        || boards.len() > hub_flow::Board::MOST
    {
        return Err((400, "invalid or duplicate arrangement of the user"));
    }
    let art = config.key_art.as_bytes();
    if art.len() > 16 || !art.iter().all(u8::is_ascii_lowercase) {
        return Err((400, "invalid style of the icons"));
    }
    let figure = |(service, own): (&String, &String)| {
        ["claude", "codex", "antigravity"].contains(&service.as_str())
            && (own == "none" || pictures::is_name(own))
    };
    if !config.ai_figures.iter().all(figure) {
        return Err((400, "invalid picture"));
    }
    let ports = &hub_modules::device_spec::spec().usb_ports;
    if (config.usb_port.as_ref()).is_some_and(|id| ports.iter().all(|port| port.id != *id)) {
        return Err((400, "no such port on the base"));
    }
    Ok(())
}

fn validate_bindings(
    bindings: &[hub_flow::Binding],
    config: &AppConfig,
) -> Result<(), (u16, &'static str)> {
    let mut controls = std::collections::HashSet::new();
    for binding in bindings {
        if !binding
            .style
            .as_ref()
            .is_none_or(hub_flow::FaceStyle::is_possible)
        {
            return Err((400, "invalid look of a key"));
        }
        match &binding.action {
            hub_flow::BindingAction::Single(ActionKind::Alternate { first, second }) => {
                validate_app_action(first)?;
                validate_app_action(second)?;
            }
            hub_flow::BindingAction::Single(action) => validate_app_action(action)?,
            hub_flow::BindingAction::Sequence(sequence) => {
                validate_steps(sequence.steps())?;
                if sequence.with_parts(&config.snippets).is_err() {
                    return Err((400, "a part of a sequence is missing or it is too long"));
                }
            }
        }
        let count = match binding.model {
            ModuleModel::M4315 => 15,
            ModuleModel::M003K => 3,
            ModuleModel::M032LE => 2,
            ModuleModel::M131E => 1,
            ModuleModel::M005S => 5,
            _ => 0,
        };
        let picture = binding.picture.as_deref();
        let moved = binding.moved_picture.as_deref();
        if picture.is_some_and(|name| {
            !pictures::is_name(name) || hub_hal::display_size(&binding.model).is_none()
        }) || moved.is_some_and(|name| {
            !pictures::is_name(name)
                || binding.model != ModuleModel::M131E
                || binding.gesture.is_none()
        }) {
            return Err((400, "invalid picture"));
        }
        let gesture = binding.gesture;
        if binding.control_index >= count
            || gesture.is_some_and(|gesture| !gesture.exists_on(&binding.model))
            || binding.mode >= hub_flow::Profile::MODES
            || (binding.mode > 0
                && !(binding.turns()
                    && matches!(binding.model, ModuleModel::M003K | ModuleModel::M131E)))
            || !controls.insert((&binding.model, binding.control_index, gesture, binding.mode))
        {
            return Err((400, "invalid or duplicate control binding"));
        }
    }
    Ok(())
}

/// The texts of one language.
const LANGUAGE: &str = "/api/language/";

/// Where a film that the browser cannot play is handed over.
const PIECES: &str = "/api/wall/source/";

/// The pictures of a style of the icons.
const SKINS: &str = "/api/skins/";

/// The console and what it shows, built into the program.
fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    const SCRIPT: &str = "text/javascript; charset=utf-8";
    Some(match path.split_once('?').map_or(path, |(path, _)| path) {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../../../app/index.html"),
        ),
        "/app.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../../../app/app.css"),
        ),
        "/logo.svg" => ("image/svg+xml", include_bytes!("../../../app/logo.svg")),
        "/lang.js" => (SCRIPT, include_bytes!("../../../app/lang.js")),
        "/app.js" => (SCRIPT, include_bytes!("../../../app/app.js")),
        "/device-spec.json" => (
            "application/json",
            include_bytes!("../../../app/device-spec.json"),
        ),
        "/device-svg.js" => (SCRIPT, include_bytes!("../../../app/device-svg.js")),
        "/deck.js" => (SCRIPT, include_bytes!("../../../app/deck.js")),
        "/model.js" => (SCRIPT, include_bytes!("../../../app/model.js")),
        "/mount.js" => (SCRIPT, include_bytes!("../../../app/mount.js")),
        "/key-art.js" => (SCRIPT, include_bytes!("../../../app/key-art.js")),
        "/dial-art.js" => (SCRIPT, include_bytes!("../../../app/dial-art.js")),
        "/motion-art.js" => (SCRIPT, include_bytes!("../../../app/motion-art.js")),
        "/skins.js" => (SCRIPT, include_bytes!("../../../app/skins.js")),
        "/boards.js" => (SCRIPT, include_bytes!("../../../app/boards.js")),
        "/pictures.js" => (SCRIPT, include_bytes!("../../../app/pictures.js")),
        "/steps.js" => (SCRIPT, include_bytes!("../../../app/steps.js")),
        "/song.js" => (SCRIPT, include_bytes!("../../../app/song.js")),
        "/wall.js" => (SCRIPT, include_bytes!("../../../app/wall.js")),
        "/icons.js" => (SCRIPT, include_bytes!("../../../app/icons.js")),
        "/ai-art/claude-240.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/claude-240.webp"),
        ),
        "/ai-art/claude-144.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/claude-144.webp"),
        ),
        "/ai-art/claude-night-144.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/claude-night-144.webp"),
        ),
        "/ai-art/codex-240.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/codex-240.webp"),
        ),
        "/ai-art/codex-144.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/codex-144.webp"),
        ),
        "/ai-art/codex-night-144.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/codex-night-144.webp"),
        ),
        "/ai-art/antigravity-240.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/antigravity-240.webp"),
        ),
        "/ai-art/antigravity-144.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/antigravity-144.webp"),
        ),
        "/ai-art/antigravity-night-144.webp" => (
            "image/webp",
            include_bytes!("../../../app/ai-art/antigravity-night-144.webp"),
        ),
        "/notice.txt" => (
            "text/plain; charset=utf-8",
            include_bytes!("../../../THIRD_PARTY_NOTICES.md"),
        ),
        _ => return None,
    })
}

struct Request {
    method: String,
    path: String,
    host: String,
    origin: Option<String>,
    content_type: String,
    body: Vec<u8>,
    /// Whether the connection may stay open afterwards.
    keep: bool,
}
fn read_request(stream: &mut TcpStream) -> Result<Request, (u16, &'static str)> {
    let start = Instant::now();
    let mut bytes = Vec::new();
    let end = loop {
        if start.elapsed() > Duration::from_secs(3) {
            return Err((408, "request timeout"));
        }
        let mut chunk = [0; 1024];
        let n = stream
            .read(&mut chunk)
            .map_err(|_| (408, "request timeout"))?;
        if n == 0 {
            return Err((400, "incomplete request"));
        }
        bytes.extend_from_slice(&chunk[..n]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            if end > 16_384 {
                return Err((431, "headers too large"));
            }
            break end + 4;
        }
        if bytes.len() > 16_384 {
            return Err((431, "headers too large"));
        }
    };
    let head = std::str::from_utf8(&bytes[..end]).map_err(|_| (400, "invalid headers"))?;
    let mut lines = head.split("\r\n");
    let parts: Vec<_> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    if parts.len() != 3 || parts[2] != "HTTP/1.1" {
        return Err((400, "HTTP/1.1 required"));
    }
    let mut request = Request {
        method: parts[0].into(),
        path: parts[1].into(),
        host: String::new(),
        origin: None,
        content_type: String::new(),
        body: Vec::new(),
        keep: true,
    };
    let mut headers = std::collections::HashSet::new();
    let mut length = 0;
    for line in lines.filter(|l| !l.is_empty()) {
        let (name, value) = line.split_once(':').ok_or((400, "invalid header"))?;
        let name = name.to_ascii_lowercase();
        if !headers.insert(name.clone()) {
            return Err((400, "duplicate header"));
        }
        let value = value.trim();
        match name.as_str() {
            "host" => request.host = value.into(),
            "origin" => request.origin = Some(value.into()),
            "content-type" => request.content_type = value.into(),
            "connection" => request.keep = !value.eq_ignore_ascii_case("close"),
            "content-length" => {
                length = value
                    .parse::<usize>()
                    .map_err(|_| (400, "invalid length"))?
            }
            "transfer-encoding" => return Err((400, "transfer encoding unsupported")),
            _ => (),
        }
    }
    let limit = match request.path.as_str() {
        "/api/display/preview" | "/api/display/apply" => crate::preview::MAX_PREVIEW_BODY,
        "/api/plugins/inspect" => hub_plugins::MAX_MANIFEST_BYTES,
        "/api/pictures" => 2 * 1024 * 1024,
        "/api/backup/restore" => 36 * 1024 * 1024,
        path if path.starts_with(PIECES) => crate::video::MAX_PIECE,
        path if path.starts_with(SKINS) => crate::skins::MAX_BODY,
        _ => MAX_BODY,
    };
    if length > limit {
        return Err((413, "body too large"));
    }
    request
        .body
        .extend_from_slice(&bytes[end..bytes.len().min(end + length)]);
    while request.body.len() < length {
        if start.elapsed() > Duration::from_secs(3) {
            return Err((408, "request timeout"));
        }
        let mut chunk = [0; 4096];
        let remaining = (length - request.body.len()).min(chunk.len());
        let n = stream
            .read(&mut chunk[..remaining])
            .map_err(|_| (408, "request timeout"))?;
        if n == 0 {
            return Err((400, "incomplete body"));
        }
        request.body.extend_from_slice(&chunk[..n]);
    }
    Ok(request)
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    kind: &str,
    body: &[u8],
    origin: Option<&str>,
    keep: bool,
) -> io::Result<()> {
    let connection = if keep { "keep-alive" } else { "close" };
    let cors = origin.map(|o| format!("Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, PUT, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\n")).unwrap_or_default();
    // In one piece, so that the end does not wait for the other side to confirm the beginning.
    let mut answer = format!("HTTP/1.1 {status} Response\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: {connection}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; connect-src 'self'; style-src 'self'; script-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; frame-ancestors 'none'\r\n{cors}\r\n",body.len()).into_bytes();
    answer.extend_from_slice(body);
    stream.write_all(&answer)
}

/// Lets the other side finish what it is sending. Closing at once would take the answer from it.
fn hang_up(stream: &mut TcpStream) {
    let end = Instant::now() + Duration::from_secs(1);
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let mut rest = [0; 65_536];
    while Instant::now() < end && stream.read(&mut rest).is_ok_and(|n| n > 0) {}
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn start_foreground_watcher(
    dispatcher: Arc<Mutex<FlowDispatcher<DaemonBackend>>>,
    probe: impl FnMut() -> Option<String> + Send + 'static,
) -> io::Result<ForegroundWatcher> {
    ForegroundWatcher::start(probe, move |process| {
        dispatcher
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_foreground_process_changed(process);
    })
}

/// Validated command-line options; native mode enables polling automatically on Windows.
#[derive(Debug, PartialEq, Eq)]
pub struct ServeOptions {
    pub port: u16,
    pub native: bool,
    pub tray: bool,
    /// For tests and for running a second copy on purpose.
    pub allow_multiple_instances: bool,
    pub path: PathBuf,
}
impl ServeOptions {
    pub fn parse(args: &[String]) -> Result<Self, Box<dyn std::error::Error>> {
        let mut options = Self {
            port: 17890,
            native: false,
            tray: false,
            allow_multiple_instances: false,
            path: PathBuf::from("profiles.json"),
        };
        let mut args = args.iter();
        while let Some(key) = args.next() {
            if key == "--tray" {
                options.tray = true;
                continue;
            }
            if key == "--allow-multiple-instances" {
                options.allow_multiple_instances = true;
                continue;
            }
            let value = args.next().ok_or("server option requires a value")?;
            match key.as_str() {
                "--port" => options.port = value.parse()?,
                "--mode" => {
                    options.native = match value.as_str() {
                        "native" => true,
                        "virtual" => false,
                        _ => return Err("mode must be virtual or native".into()),
                    }
                }
                "--config" => options.path = PathBuf::from(value),
                _ => return Err("unknown server option".into()),
            }
        }
        Ok(options)
    }
}

fn claim_instance(name: &str) -> Result<SingleInstanceGuard, &'static str> {
    SingleInstanceGuard::acquire_named(name).map_err(|error| {
        hub_lang::tr(match error {
            InstanceError::AlreadyRunning => {
                "Starlatch 已經在執行，這次不再多開一份，以免兩份程式同時控制裝置。\
             請使用原本那一份；想重新啟動，請先結束它。"
            }
            InstanceError::InvalidName | InstanceError::Unavailable => {
                "無法確認 Starlatch 是否已經在執行，為了保護裝置先不啟動。請重新登入電腦後再試。"
            }
        })
    })
}

pub fn serve_args(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let options = ServeOptions::parse(args)?;
    let _ = Language::open(&options.path, language::of_this_computer());
    // Before anything opens a device or a file, and until everything is closed again.
    let _instance = if options.allow_multiple_instances {
        None
    } else {
        Some(claim_instance(DAEMON_INSTANCE_NAME)?)
    };
    // Dropped last, so that closing the window waits until the modules are given back.
    let console = hub_win32::console::ConsoleGuard::install()?;
    let mut server = Server::bind(options.port, options.native, options.path)?;
    if options.tray {
        server.enable_tray()?;
    }
    println!("Settings: http://{}", server.local_addr()?);
    server.serve_until(console.stop())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_flow::{Binding, Profile};
    use hub_modules::{ControlEvent, ControlId};

    #[test]
    fn tray_commands_release_real_held_keys_before_pause_and_exit() {
        for command in ["pause", "shutdown", "session end"] {
            let path = std::env::temp_dir()
                .join(format!("masterhub-tray-{command}-{}", std::process::id()))
                .join("profiles.json");
            let mut server = Server::bind_with_secret_store(
                0,
                false,
                path.clone(),
                Box::new(hub_integrations::MemorySecretStore::new()),
            )
            .unwrap();
            let mut config = AppConfig::default_starter();
            config.profiles[0].bindings.push(Binding {
                model: ModuleModel::M4315,
                control_index: 0,
                label: "held chord".into(),
                action: ActionKind::Hotkey {
                    keys: vec!["Ctrl".into(), "M".into()],
                }
                .into(),
                awaiting_import_consent: false,
                picture: None,
                hide_name: false,
                style: None,
                gesture: None,
                moved_picture: None,
                active_picture: None,
                mode: 0,
            });
            server.config = config.clone();
            {
                let mut dispatcher = server.dispatcher.lock().unwrap();
                dispatcher.replace_config(config, true);
                dispatcher
                    .handle_event(&ControlEvent::KeyPress(ControlId {
                        device_id: "test".into(),
                        model: ModuleModel::M4315,
                        index: 0,
                    }))
                    .unwrap();
                assert_eq!(dispatcher.backend().released_key_count, 0);
            }
            if command == "session end" {
                server.serve_until(&AtomicBool::new(true)).unwrap();
            } else {
                server
                    .tray_command(json!({"command":command}).to_string().as_bytes())
                    .unwrap();
            }
            assert!(server.paused);
            assert_eq!(server.exit_requested, command == "shutdown");
            assert_eq!(
                server
                    .dispatcher
                    .lock()
                    .unwrap()
                    .backend()
                    .released_key_count,
                2
            );
            server.shutdown();
            assert_eq!(
                server
                    .dispatcher
                    .lock()
                    .unwrap()
                    .backend()
                    .released_key_count,
                2
            );
            let _ = std::fs::remove_dir_all(path.parent().unwrap());
        }
    }

    #[test]
    fn watcher_switches_idle_dispatcher_and_shutdown_releases_held_keys() {
        let path = std::env::temp_dir()
            .join(format!("masterhub-watcher-{}", std::process::id()))
            .join("profiles.json");
        let mut server = Server::bind_with_secret_store(
            0,
            false,
            path.clone(),
            Box::new(hub_integrations::MemorySecretStore::new()),
        )
        .unwrap();
        let mut config = AppConfig::default_starter();
        config.profiles[0].bindings = vec![Binding {
            model: ModuleModel::M4315,
            control_index: 0,
            label: "test".into(),
            action: ActionKind::Hotkey {
                keys: vec!["CTRL".into()],
            }
            .into(),
            awaiting_import_consent: false,
            picture: None,
            hide_name: false,
            style: None,
            gesture: None,
            moved_picture: None,
            active_picture: None,
            mode: 0,
        }];
        config.profiles.push(Profile {
            id: "test-app".into(),
            name: "Test App".into(),
            match_process: Some("test-app.exe".into()),
            bindings: config.profiles[0].bindings.clone(),
            lights: Vec::new(),
            dial: None,
            dial_account: None,
            dial_more: Vec::new(),
            dial_seconds: None,
            marquee_speed: None,
            key_faces: Vec::new(),
            resting: None,
            page_of: None,
            back_to_first: false,
        });
        server
            .dispatcher
            .lock()
            .unwrap()
            .replace_config(config, true);
        let (send, receive) = std::sync::mpsc::channel();
        server.foreground_watcher = Some(
            start_foreground_watcher(Arc::clone(&server.dispatcher), move || {
                send.send(()).unwrap();
                Some("test-app.exe".into())
            })
            .unwrap(),
        );
        receive.recv_timeout(Duration::from_secs(3)).unwrap();
        // The next probe proves the prior callback finished while no HTTP requests arrived.
        receive.recv_timeout(Duration::from_secs(3)).unwrap();
        {
            let mut dispatcher = server.dispatcher.lock().unwrap();
            assert_eq!(dispatcher.active_profile_id(), "test-app");
            dispatcher
                .handle_event(&ControlEvent::KeyPress(ControlId {
                    device_id: "test-device".into(),
                    model: ModuleModel::M4315,
                    index: 0,
                }))
                .unwrap();
            assert_eq!(dispatcher.backend().released_key_count, 0);
        }
        server.shutdown();
        assert!(!server.foreground_watcher_active());
        assert_eq!(
            server
                .dispatcher
                .lock()
                .unwrap()
                .backend()
                .released_key_count,
            1
        );
        server.shutdown();
        assert_eq!(
            server
                .dispatcher
                .lock()
                .unwrap()
                .backend()
                .released_key_count,
            1
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_real_key_reaches_the_app_that_it_names() {
        use crate::pipe_connection::apps::{FakeApps, APP_ID, TOKEN};
        use hub_integrations::{DiscordAction, MemorySecretStore, StreamlabsAction};
        let path = std::env::temp_dir()
            .join(format!("masterhub-app-keys-{}", std::process::id()))
            .join("profiles.json");
        let apps = FakeApps::default();
        apps.set_running(true);
        let services = UserServices {
            pipes: apps.pipes(),
            ..UserServices::detached(Box::new(MemorySecretStore::new()))
        };
        let mut server = Server::bind_with(0, false, path.clone(), services).unwrap();
        let mute = IntegrationAction::Discord(DiscordAction::ToggleMute);
        let record = IntegrationAction::Streamlabs(StreamlabsAction::ToggleRecord);
        let actions = [mute, record].map(|action| action.to_action_kind().unwrap());
        let mut unconnected = DaemonBackend {
            native: true,
            ..Default::default()
        };
        for action in &actions {
            assert!(unconnected.execute(action).is_err());
        }

        let login = json!({"application_id": APP_ID, "token": TOKEN}).to_string();
        server.discord.configure(login.as_bytes()).unwrap();
        server.streamlabs.configure(b"{}").unwrap();
        let mut backend = DaemonBackend {
            native: true,
            discord: Some(server.discord.sender()),
            streamlabs: Some(server.streamlabs.sender()),
            ..Default::default()
        };
        for action in &actions {
            let started = Instant::now();
            while let Err(error) = backend.execute(action) {
                assert!(started.elapsed() < Duration::from_secs(10), "{error}");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert_eq!(apps.log(), [r#"{"mute":true}"#, "toggleRecording"]);
        drop(server);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_second_instance_gets_a_plain_message_until_the_first_ends() {
        let name = format!("masterhub-daemon-test-{}", std::process::id());
        let first = claim_instance(&name).unwrap();
        let message = claim_instance(&name).unwrap_err();
        assert!(message.contains("已經在執行") && !message.contains("  "));
        drop(first);
        drop(claim_instance(&name).unwrap());
    }

    #[test]
    fn expired_import_review_cannot_change_configuration_or_be_replayed() {
        let path = std::env::temp_dir()
            .join(format!("masterhub-expired-review-{}", std::process::id()))
            .join("profiles.json");
        let mut server = Server::bind_with_secret_store(
            0,
            false,
            path.clone(),
            Box::new(hub_integrations::MemorySecretStore::new()),
        )
        .unwrap();
        let original = json!(server.config);
        let review = server
            .inspect_import(original.to_string().as_bytes())
            .unwrap();
        let id = review["review_id"].as_str().unwrap();
        server.pending_imports.get_mut(id).unwrap().0 = Instant::now() - Duration::from_secs(601);
        let result = server.commit_import(
            json!({"review_id":id, "decision":"approve_all"})
                .to_string()
                .as_bytes(),
        );
        assert_eq!(result.unwrap_err().0, 409);
        assert_eq!(json!(server.config), original);
        assert!(!path.exists());
        assert!(!server.pending_imports.contains_key(id));
    }
}
