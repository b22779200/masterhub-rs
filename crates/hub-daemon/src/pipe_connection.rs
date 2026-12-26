//! Discord and Streamlabs on this computer, kept apart from shareable profiles and the HTTP
//! thread like [`crate::obs_connection`].
use hub_actions::{ActionError, ActionOutcome};
use hub_integrations::{
    ActionResult, ConnectionError, ConnectionState, DiscordPipeRunner, IntegrationAction,
    IntegrationError, LocalPipes, PipeConnector, PipeStream, PipeTimeouts, Secret, SecretKey,
    SecretStore, SecretStoreError, StreamlabsPipeRunner,
};
use serde_json::{json, Value};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

type ApiResult = Result<Value, (u16, &'static str)>;
type Outcome = Result<&'static str, &'static str>;

/// Makes the way to the desktop apps. Called for every new connection.
pub type PipeFactory = Arc<dyn Fn() -> Box<dyn PipeConnector> + Send + Sync>;

/// How long to leave an app alone that is not running or went away.
pub(crate) const RETRY: Duration = Duration::from_secs(10);
/// A key press that waited longer is dropped rather than done when nobody expects it.
const QUEUE_LIMIT: Duration = Duration::from_secs(1);
/// Two requests of one action and the time in the queue fit in.
const ANSWER_LIMIT: Duration = Duration::from_secs(4);
const TIMEOUTS: PipeTimeouts = PipeTimeouts {
    connect: Duration::from_secs(3),
    reply: Duration::from_millis(1500),
    background: Duration::from_secs(1),
};

pub(crate) fn local_pipes() -> PipeFactory {
    Arc::new(|| Box::new(LocalPipes))
}

/// For callers that must not get near the real apps.
pub(crate) fn no_pipes() -> PipeFactory {
    struct Nobody;
    impl PipeConnector for Nobody {
        fn open(&mut self, _: &str) -> io::Result<Box<dyn PipeStream>> {
            Err(io::ErrorKind::NotFound.into())
        }
    }
    Arc::new(|| Box::new(Nobody))
}

/// One credential vault for all connections.
#[derive(Debug, Clone)]
pub(crate) struct SharedStore(Arc<Mutex<Box<dyn SecretStore>>>);

impl SharedStore {
    pub(crate) fn new(store: Box<dyn SecretStore>) -> Self {
        Self(Arc::new(Mutex::new(store)))
    }
    fn with<T>(&self, run: impl FnOnce(&mut dyn SecretStore) -> T) -> T {
        run(self.0.lock().unwrap_or_else(|e| e.into_inner()).as_mut())
    }
}

impl SecretStore for SharedStore {
    fn read(&self, key: SecretKey) -> Result<Option<Secret>, SecretStoreError> {
        self.with(|store| store.read(key))
    }
    fn write(&mut self, key: SecretKey, secret: Secret) -> Result<(), SecretStoreError> {
        self.with(|store| store.write(key, secret))
    }
    fn delete(&mut self, key: SecretKey) -> Result<bool, SecretStoreError> {
        self.with(|store| store.delete(key))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum App {
    Discord,
    Streamlabs,
}

/// What a runner does, whichever app it talks to.
trait Runner: Send {
    fn connect(&mut self) -> Result<(), ConnectionError>;
    fn disconnect(&mut self);
    fn state(&self) -> ConnectionState;
    fn poll(&mut self) -> Result<(), ConnectionError>;
    fn next_result(&mut self) -> Option<ActionResult>;
    fn run(&mut self, action: &IntegrationAction) -> Result<(), ConnectionError>;
}

macro_rules! runner {
    ($name:ident) => {
        impl Runner for $name {
            fn connect(&mut self) -> Result<(), ConnectionError> {
                self.connect()
            }
            fn disconnect(&mut self) {
                self.disconnect();
            }
            fn state(&self) -> ConnectionState {
                self.state()
            }
            fn poll(&mut self) -> Result<(), ConnectionError> {
                self.poll(Duration::ZERO)
            }
            fn next_result(&mut self) -> Option<ActionResult> {
                self.next_result()
            }
            fn run(&mut self, action: &IntegrationAction) -> Result<(), ConnectionError> {
                self.run(action)
            }
        }
    };
}
runner!(DiscordPipeRunner);
runner!(StreamlabsPipeRunner);

impl App {
    fn key(self) -> SecretKey {
        match self {
            Self::Discord => SecretKey::DiscordToken,
            Self::Streamlabs => SecretKey::StreamlabsToken,
        }
    }

    fn runner(self, setup: Setup, pipes: &PipeFactory) -> Option<Box<dyn Runner>> {
        Some(match self {
            Self::Discord => Box::new(
                DiscordPipeRunner::new(&setup.application_id?, setup.token)
                    .ok()?
                    .with_timeouts(TIMEOUTS)
                    .with_connector(pipes()),
            ),
            Self::Streamlabs => Box::new(
                StreamlabsPipeRunner::new(setup.token)
                    .with_timeouts(TIMEOUTS)
                    .with_connector(pipes()),
            ),
        })
    }

    /// Shown to the user as it is. Holds nothing that came from the app.
    fn explain(self, error: &ConnectionError) -> &'static str {
        use ConnectionError::{Network, NotRunning, Service, TimedOut};
        match (self, error) {
            (Self::Discord, NotRunning) => "找不到執行中的 Discord，請開啟桌面版，稍後會自動再試。",
            (Self::Streamlabs, NotRunning) => {
                "找不到執行中的 Streamlabs Desktop，請先開啟它，稍後會自動再試。"
            }
            (Self::Discord, Service(IntegrationError::AuthFailed)) => {
                "Discord 不接受這組應用程式編號或權杖。權杖可能已過期，請換一組再保存。"
            }
            (Self::Streamlabs, Service(IntegrationError::AuthFailed)) => {
                "Streamlabs 不接受這個權杖。同一台電腦通常不需要權杖，可以清除後再保存。"
            }
            // Codes of Discord for a missing permission.
            (Self::Discord, Service(IntegrationError::Rejected(4006))) => {
                "這組權杖沒有控制語音的權限，Discord 沒有照做。"
            }
            (_, Service(IntegrationError::NotFound(_))) => {
                "Streamlabs 裡找不到這個名稱，請確認場景或聲音來源的名稱完全相同。"
            }
            (_, Network(io::ErrorKind::Unsupported)) => "這項連線只支援 Windows。",
            (_, Network(io::ErrorKind::PermissionDenied)) => {
                "Windows 不允許連線，請用一般方式開啟兩邊的程式，不要用系統管理員身分。"
            }
            (_, TimedOut) => "對方沒有及時回應，請看看它是否有等待確認的視窗。",
            (_, Service(IntegrationError::Rejected(_) | IntegrationError::RpcRejected(_))) => {
                "對方拒絕了這個操作。"
            }
            _ => "連線中斷，稍後會自動再試。",
        }
    }

    fn done(self) -> &'static str {
        match self {
            Self::Discord => "已完成 Discord 操作",
            Self::Streamlabs => "已完成 Streamlabs 操作",
        }
    }

    fn not_ready(self) -> &'static str {
        match self {
            Self::Discord => "Discord 尚未連線，請確認連線設定",
            Self::Streamlabs => "Streamlabs 尚未連線，請確認連線設定",
        }
    }
}

struct Setup {
    /// Discord only: the public number of the application that the token belongs to.
    application_id: Option<String>,
    token: Option<Secret>,
}

enum Command {
    Configure(u64, Option<Setup>),
    Run(IntegrationAction, Instant, mpsc::SyncSender<Outcome>),
    Stop,
}

#[derive(Clone)]
pub(crate) struct PipeSender(mpsc::SyncSender<Command>);

impl PipeSender {
    pub(crate) fn run(&self, action: IntegrationAction) -> Result<ActionOutcome, ActionError> {
        let (send, receive) = mpsc::sync_channel(1);
        let failed = |text: &'static str| ActionError::Told(hub_lang::tr(text).into());
        self.0
            .try_send(Command::Run(action, Instant::now(), send))
            .map_err(|_| failed("連線忙碌中，請稍後再試"))?;
        match receive.recv_timeout(ANSWER_LIMIT) {
            Ok(Ok(summary)) => Ok(ActionOutcome {
                executed: true,
                summary: hub_lang::tr(summary).into(),
            }),
            Ok(Err(reason)) => Err(failed(reason)),
            Err(_) => Err(failed("對方沒有及時回應，請稍後再試")),
        }
    }
}

/// What the settings page sees. Changes of an older configuration no longer count.
struct Snapshot {
    generation: u64,
    state: ConnectionState,
    last_error: Option<&'static str>,
}

fn publish(
    status: &Mutex<Snapshot>,
    generation: u64,
    state: ConnectionState,
    last_error: Option<&'static str>,
) {
    let mut snapshot = status.lock().unwrap_or_else(|e| e.into_inner());
    if snapshot.generation == generation {
        snapshot.state = state;
        snapshot.last_error = last_error;
    }
}

/// The one thread that talks to the app.
struct Worker {
    app: App,
    pipes: PipeFactory,
    retry: Duration,
    status: Arc<Mutex<Snapshot>>,
    runner: Option<Box<dyn Runner>>,
    generation: u64,
    next_try: Instant,
    last_error: Option<&'static str>,
}

impl Worker {
    fn serve(mut self, commands: &mpsc::Receiver<Command>) {
        loop {
            match commands.recv_timeout(Duration::from_millis(50)) {
                Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(Command::Configure(generation, setup)) => {
                    let newest = self
                        .status
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .generation;
                    if generation != newest {
                        continue;
                    }
                    self.configure(generation, setup);
                }
                Ok(Command::Run(action, queued, reply)) => {
                    let _ = reply.send(self.run(&action, queued));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            self.look_after();
        }
        self.drop_runner();
    }

    fn drop_runner(&mut self) {
        if let Some(mut runner) = self.runner.take() {
            runner.disconnect();
        }
    }

    fn configure(&mut self, generation: u64, setup: Option<Setup>) {
        self.drop_runner();
        self.generation = generation;
        self.last_error = None;
        self.next_try = Instant::now();
        self.runner = setup.and_then(|setup| self.app.runner(setup, &self.pipes));
        let state = if self.runner.is_some() {
            ConnectionState::Connecting
        } else {
            ConnectionState::Disconnected
        };
        publish(&self.status, generation, state, None);
    }

    fn run(&mut self, action: &IntegrationAction, queued: Instant) -> Outcome {
        let app = self.app;
        let Some(runner) = &mut self.runner else {
            return Err(app.not_ready());
        };
        if runner.state() != ConnectionState::Ready {
            return Err(self.last_error.unwrap_or(app.not_ready()));
        }
        if queued.elapsed() >= QUEUE_LIMIT {
            return Err("連線忙碌中，請稍後再試");
        }
        match runner.run(action) {
            Ok(()) => {
                self.last_error = None;
                Ok(app.done())
            }
            // The app took it on and goes on by itself, for example with starting a stream.
            Err(ConnectionError::TimedOut) if runner.state() == ConnectionState::Ready => {
                Ok("已送出，對方正在處理")
            }
            Err(error) => {
                let reason = app.explain(&error);
                self.last_error = Some(reason);
                Err(reason)
            }
        }
    }

    fn look_after(&mut self) {
        let Some(runner) = &mut self.runner else {
            return;
        };
        let result = match runner.state() {
            ConnectionState::Ready => runner.poll(),
            // Not after a refused token: only the user can help then.
            ConnectionState::Disconnected if Instant::now() >= self.next_try => {
                let result = runner.connect();
                self.next_try = Instant::now() + self.retry;
                if result.is_ok() {
                    self.last_error = None;
                }
                result
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.last_error = Some(self.app.explain(&error));
        }
        // Ends of actions that went on after their key press was answered.
        while let Some(done) = runner.next_result() {
            if done.result.is_err() {
                self.last_error = Some("先前送出的操作沒有完成，請看看對方的畫面。");
            }
        }
        publish(
            &self.status,
            self.generation,
            runner.state(),
            self.last_error,
        );
    }
}

/// What stays on this computer, next to `profiles.json`. Never the token.
#[derive(Default)]
struct Local {
    enabled: bool,
    application_id: Option<String>,
}

impl Local {
    fn load(app: App, path: &Path) -> Result<Self, &'static str> {
        const UNREADABLE: &str = "連線設定讀不出來，請重新保存一次。";
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err(UNREADABLE),
        };
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| UNREADABLE)?;
        let application_id = match app {
            App::Discord => value["application_id"].as_str().and_then(application_id),
            App::Streamlabs => None,
        };
        Ok(Self {
            enabled: value["enabled"].as_bool().ok_or(UNREADABLE)?,
            application_id,
        })
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        let mut value = json!({ "enabled": self.enabled });
        if let Some(id) = &self.application_id {
            value["application_id"] = json!(id);
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, value.to_string())?;
        std::fs::rename(temp, path)
    }
}

fn application_id(text: &str) -> Option<String> {
    let id = text.trim();
    let is_number =
        id.bytes().all(|b| b.is_ascii_digit()) && id.parse::<u64>().is_ok_and(|n| n > 0);
    is_number.then(|| id.to_string())
}

pub(crate) struct PipeConnection {
    app: App,
    store: SharedStore,
    path: PathBuf,
    local: Local,
    sender: PipeSender,
    status: Arc<Mutex<Snapshot>>,
    generation: u64,
    worker: Option<JoinHandle<()>>,
}

impl PipeConnection {
    pub(crate) fn new(
        app: App,
        path: PathBuf,
        store: SharedStore,
        pipes: PipeFactory,
        retry: Duration,
    ) -> io::Result<Self> {
        let (local, last_error) = match Local::load(app, &path) {
            Ok(local) => (local, None),
            Err(reason) => (Local::default(), Some(reason)),
        };
        let status = Arc::new(Mutex::new(Snapshot {
            generation: 0,
            state: ConnectionState::Disconnected,
            last_error,
        }));
        let (send, receive) = mpsc::sync_channel(8);
        let worker = Worker {
            app,
            pipes,
            retry,
            status: Arc::clone(&status),
            runner: None,
            generation: 0,
            next_try: Instant::now(),
            last_error: None,
        };
        let worker = thread::Builder::new()
            .name("local-app".into())
            .spawn(move || worker.serve(&receive))?;
        let mut connection = Self {
            app,
            store,
            path,
            local,
            sender: PipeSender(send),
            status,
            generation: 0,
            worker: Some(worker),
        };
        // Only a connection that the user saved is opened after a restart.
        if connection.local.enabled {
            if let Ok(token) = connection.store.read(app.key()) {
                let _ = connection.apply(token);
            }
        }
        Ok(connection)
    }

    pub(crate) fn sender(&self) -> PipeSender {
        self.sender.clone()
    }

    pub(crate) fn status(&self) -> ApiResult {
        let configured = self
            .store
            .read(self.app.key())
            .map_err(|_| (503, "無法開啟憑證保管庫，請確認系統權限"))?
            .is_some();
        let snapshot = self.status.lock().unwrap_or_else(|e| e.into_inner());
        let mut status = json!({
            "enabled": self.local.enabled,
            "token_configured": configured,
            "state": snapshot.state,
            "last_error": snapshot.last_error.map(hub_lang::tr),
        });
        if self.app == App::Discord {
            status["application_id"] = json!(self.local.application_id);
        }
        Ok(status)
    }

    pub(crate) fn configure(&mut self, body: &[u8]) -> ApiResult {
        let value: Value =
            serde_json::from_slice(body).map_err(|_| (400, "請提供正確的連線設定"))?;
        let object = value.as_object().ok_or((400, "請提供正確的連線設定"))?;
        let is_discord = self.app == App::Discord;
        if !object.keys().all(|key| match key.as_str() {
            "enabled" | "token" | "clear_token" => true,
            "application_id" => is_discord,
            _ => false,
        }) {
            return Err((400, "連線設定裡有不認得的欄位"));
        }
        let switch = |name: &str, default: bool| match object.get(name) {
            None => Ok(default),
            Some(value) => value.as_bool().ok_or((400, "請選擇是或否")),
        };
        let clear = switch("clear_token", false)?;
        let enabled = switch("enabled", true)?;
        let application_id = match object.get("application_id") {
            None => self.local.application_id.clone(),
            Some(value) => Some(
                value
                    .as_str()
                    .and_then(application_id)
                    .ok_or((400, "應用程式編號只有數字，請從 Discord 開發者網站複製"))?,
            ),
        };
        let token = match object.get("token") {
            None => None,
            Some(value) => Some(
                value
                    .as_str()
                    .map(str::trim)
                    // The longest that the vault of Windows takes.
                    .filter(|text| (1..=2560).contains(&text.len()))
                    .filter(|text| !text.contains(char::is_control))
                    .ok_or((400, "請輸入權杖，或選擇清除已保存的權杖"))?,
            ),
        };
        if clear && token.is_some() {
            return Err((400, "請選擇保存或清除權杖其中一項"));
        }
        if is_discord && enabled && !clear && application_id.is_none() {
            return Err((400, "請填入 Discord 應用程式編號"));
        }

        // Read first, so an unavailable vault cannot silently discard a saved token.
        let key = self.app.key();
        let previous = self
            .store
            .read(key)
            .map_err(|_| (503, "無法開啟憑證保管庫，設定尚未變更"))?;
        let next = if clear {
            self.store
                .delete(key)
                .map_err(|_| (503, "無法清除已保存的權杖"))?;
            None
        } else if let Some(token) = token {
            self.store
                .write(key, Secret::new(token))
                .map_err(|_| (503, "無法保存權杖，請確認憑證保管庫權限"))?;
            Some(Secret::new(token))
        } else {
            previous.clone()
        };
        let local = Local {
            enabled,
            application_id,
        };
        if local.save(&self.path).is_err() {
            let _ = match previous {
                Some(secret) => self.store.write(key, secret),
                None => self.store.delete(key).map(drop),
            };
            return Err((500, "無法保存連線設定，請確認設定資料夾可寫入"));
        }
        self.local = local;
        self.apply(next)?;
        self.status()
    }

    /// Hands the saved settings to the worker.
    fn apply(&mut self, token: Option<Secret>) -> Result<(), (u16, &'static str)> {
        // Discord never lets anybody in without a token, so do not knock.
        let is_complete =
            self.app == App::Streamlabs || (token.is_some() && self.local.application_id.is_some());
        let setup = (self.local.enabled && is_complete).then(|| Setup {
            application_id: self.local.application_id.clone(),
            token,
        });
        self.generation = self.generation.wrapping_add(1);
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = Snapshot {
            generation: self.generation,
            state: if setup.is_some() {
                ConnectionState::Connecting
            } else {
                ConnectionState::Disconnected
            },
            last_error: None,
        };
        self.sender
            .0
            .try_send(Command::Configure(self.generation, setup))
            .map_err(|_| {
                let busy = "設定已保存，但連線忙碌中，請稍後再按保存";
                publish(
                    &self.status,
                    self.generation,
                    ConnectionState::Disconnected,
                    Some(busy),
                );
                (503, busy)
            })
    }

    pub(crate) fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = self.sender.0.send(Command::Stop);
            let _ = worker.join();
            publish(
                &self.status,
                self.generation,
                ConnectionState::Disconnected,
                None,
            );
        }
    }
}

impl Drop for PipeConnection {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
#[path = "../tests/common/apps.rs"]
pub(crate) mod apps;

#[cfg(test)]
mod tests {
    use super::apps::{FakeApps, APP_ID, TOKEN};
    use super::*;
    use hub_integrations::{DiscordAction, MemorySecretStore, StreamlabsAction};

    fn connection(app: App, apps: &FakeApps) -> PipeConnection {
        let path = std::env::temp_dir().join(format!(
            "masterhub-pipe-{app:?}-{}-{:?}/local.json",
            std::process::id(),
            thread::current().id()
        ));
        let store = SharedStore::new(Box::new(MemorySecretStore::new()));
        PipeConnection::new(app, path, store, apps.pipes(), Duration::from_millis(20)).unwrap()
    }

    fn wait_for(connection: &PipeConnection, what: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let status = connection.status().unwrap();
            if what(&status) {
                return status;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "{status}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn save(connection: &mut PipeConnection, body: Value) {
        connection.configure(body.to_string().as_bytes()).unwrap();
        let folder = connection.path.parent().unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn reason(result: Result<ActionOutcome, ActionError>) -> String {
        match result.unwrap_err() {
            ActionError::Told(reason) => reason,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_connection_comes_back_when_the_app_does() {
        let apps = FakeApps::default();
        let mut streamlabs = connection(App::Streamlabs, &apps);
        let sender = streamlabs.sender();
        let mute = || {
            IntegrationAction::Streamlabs(StreamlabsAction::ToggleSourceMute {
                source: "麥克風".into(),
            })
        };
        assert!(reason(sender.run(mute())).contains("尚未連線"));
        save(&mut streamlabs, json!({}));
        let status = wait_for(&streamlabs, |status| status["last_error"].is_string());
        assert_eq!(status["state"], "disconnected");
        let hint = reason(sender.run(mute()));
        assert!(hint.contains("找不到執行中的 Streamlabs"), "{hint}");

        apps.set_running(true);
        wait_for(&streamlabs, |status| status["state"] == "ready");
        assert_eq!(
            sender.run(mute()).unwrap().summary,
            "已完成 Streamlabs 操作"
        );
        apps.set_running(false);
        wait_for(&streamlabs, |status| status["state"] == "disconnected");
        apps.set_running(true);
        let status = wait_for(&streamlabs, |status| status["state"] == "ready");
        assert_eq!(status["last_error"], Value::Null);
        sender.run(mute()).unwrap();
        assert_eq!(apps.log(), ["setMuted true", "setMuted false"]);
    }

    #[test]
    fn streamlabs_actions_end_with_a_plain_sentence() {
        let apps = FakeApps::default();
        apps.set_running(true);
        let mut streamlabs = connection(App::Streamlabs, &apps);
        save(&mut streamlabs, json!({}));
        wait_for(&streamlabs, |status| status["state"] == "ready");
        let run = |action| {
            streamlabs
                .sender()
                .run(IntegrationAction::Streamlabs(action))
        };
        let scene = |scene: &str| StreamlabsAction::SwitchScene {
            scene: scene.into(),
        };
        run(scene("直播場景")).unwrap();
        assert!(reason(run(scene("沒有這個"))).contains("找不到這個名稱"));
        // The stream takes longer than anybody holds a key.
        let started = run(StreamlabsAction::ToggleStream).unwrap();
        assert!(started.summary.contains("正在處理"), "{}", started.summary);
        run(StreamlabsAction::ToggleRecord).unwrap();
        assert_eq!(
            apps.log(),
            [
                r#"makeSceneActive "scene_1""#,
                "toggleStreaming",
                "toggleRecording"
            ]
        );
    }

    #[test]
    fn a_refused_token_is_not_tried_again_until_a_new_one_is_saved() {
        let apps = FakeApps::default();
        apps.set_running(true);
        let mut discord = connection(App::Discord, &apps);
        save(
            &mut discord,
            json!({"application_id": APP_ID, "token": "outdated"}),
        );
        let status = wait_for(&discord, |status| status["state"] == "auth_failed");
        assert!(status["last_error"].as_str().unwrap().contains("過期"));
        thread::sleep(Duration::from_millis(200));
        assert_eq!(apps.log(), ["refused"]);
        let toggle = || IntegrationAction::Discord(DiscordAction::ToggleMute);
        assert!(reason(discord.sender().run(toggle())).contains("過期"));

        save(&mut discord, json!({ "token": TOKEN }));
        wait_for(&discord, |status| status["state"] == "ready");
        for action in [
            DiscordAction::ToggleMute,
            DiscordAction::ToggleDeafen,
            DiscordAction::ToggleVoiceMode,
        ] {
            let done = discord.sender().run(IntegrationAction::Discord(action));
            assert_eq!(done.unwrap().summary, "已完成 Discord 操作");
        }
        assert_eq!(
            apps.log()[1..],
            [
                r#"{"mute":true}"#,
                r#"{"deaf":true}"#,
                r#"{"mode":{"type":"PUSH_TO_TALK"}}"#
            ]
        );
    }
}
