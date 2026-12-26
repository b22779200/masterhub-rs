//! Local OBS connection, kept apart from shareable profiles and the HTTP thread.
use hub_actions::{ActionError, ActionOutcome};
use hub_integrations::{
    ConnectionState, IntegrationAction, ObsEndpoint, ObsTimeouts, ObsWebSocketRunner, RemoteAccess,
    Secret, SecretKey, SecretStore,
};
use serde_json::{json, Value};
use std::io;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

type ApiResult = Result<Value, (u16, &'static str)>;
enum Command {
    Configure(u64, u16, Option<Secret>),
    Run(IntegrationAction, Instant, mpsc::SyncSender<bool>),
    Stop,
}

#[derive(Clone)]
pub(crate) struct ObsSender(mpsc::SyncSender<Command>);
impl ObsSender {
    pub(crate) fn run(&self, action: IntegrationAction) -> Result<ActionOutcome, ActionError> {
        let (send, receive) = mpsc::sync_channel(1);
        self.0
            .try_send(Command::Run(action, Instant::now(), send))
            .map_err(|_| ActionError::Told(hub_lang::tr("OBS 正忙碌，請稍後再試").into()))?;
        if receive
            .recv_timeout(Duration::from_secs(4))
            .unwrap_or(false)
        {
            Ok(ActionOutcome {
                executed: true,
                summary: hub_lang::tr("已完成 OBS 操作").into(),
            })
        } else {
            Err(ActionError::Told(
                hub_lang::tr("OBS 尚未連線或未完成操作，請確認連線設定").into(),
            ))
        }
    }
}

pub(crate) struct ObsConnection {
    store: Box<dyn SecretStore>,
    path: PathBuf,
    port: u16,
    sender: ObsSender,
    status: Arc<Mutex<Snapshot>>,
    generation: u64,
    worker: Option<JoinHandle<()>>,
}
struct Snapshot {
    generation: u64,
    value: Value,
}

fn publish(status: &Mutex<Snapshot>, generation: u64, value: Value) {
    let mut snapshot = status.lock().unwrap_or_else(|e| e.into_inner());
    if snapshot.generation == generation {
        snapshot.value = value;
    }
}

impl ObsConnection {
    pub(crate) fn new(path: PathBuf, store: Box<dyn SecretStore>) -> io::Result<Self> {
        let port = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|value| value["port"].as_u64())
                .and_then(|port| u16::try_from(port).ok())
                .filter(|port| *port > 0)
                .ok_or_else(|| io::Error::other("invalid local OBS port"))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => 4455,
            Err(error) => return Err(error),
        };
        let (send, receive) = mpsc::sync_channel(8);
        let status = Arc::new(Mutex::new(Snapshot {
            generation: 0,
            value: json!({"state":"disconnected", "last_error":null}),
        }));
        let shared = Arc::clone(&status);
        let worker = thread::Builder::new().name("local-obs".into()).spawn(move || {
            let mut runner: Option<ObsWebSocketRunner> = None;
            let mut generation = 0;
            loop {
                match receive.recv_timeout(Duration::from_millis(50)) {
                    Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Ok(Command::Configure(next_generation, port, password)) => {
                        if shared.lock().unwrap_or_else(|e| e.into_inner()).generation != next_generation { continue; }
                        generation = next_generation;
                        if let Some(mut previous) = runner.take() { previous.disconnect(); }
                        publish(&shared, generation, json!({"state":"connecting", "last_error":null}));
                        let endpoint = ObsEndpoint::new("127.0.0.1", port, RemoteAccess::Deny)
                            .expect("validated nonzero local port");
                        let mut next = ObsWebSocketRunner::new(endpoint, password).with_timeouts(ObsTimeouts {
                            connect: Duration::from_secs(2), reply: Duration::from_secs(2),
                        });
                        let _ = next.connect();
                        runner = Some(next);
                    }
                    Ok(Command::Run(action, queued, result)) => {
                        let success = runner.as_mut().is_some_and(|runner| {
                            queued.elapsed() < Duration::from_secs(2)
                                && runner.state() == ConnectionState::Ready && runner.run(&action).is_ok()
                        });
                        let _ = result.send(success);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                if let Some(runner) = &mut runner {
                    if runner.state() == ConnectionState::Ready { let _ = runner.poll(Duration::ZERO); }
                    let diagnostics = runner.diagnostics();
                    publish(&shared, generation, json!({
                        "state":diagnostics.state,
                        "last_error":diagnostics.last_error.map(|_| hub_lang::tr("無法連接 OBS，請確認 OBS 已開啟、連接埠與密碼正確"))
                    }));
                }
            }
            if let Some(mut runner) = runner { runner.disconnect(); }
        })?;
        let connection = Self {
            store,
            path,
            port,
            sender: ObsSender(send),
            status,
            generation: 0,
            worker: Some(worker),
        };
        // Only an explicitly saved local connection is opened after a restart.
        if connection.path.exists() {
            if let Ok(password) = connection.store.read(SecretKey::ObsPassword) {
                let _ = connection
                    .sender
                    .0
                    .try_send(Command::Configure(0, port, password));
            }
        }
        Ok(connection)
    }

    pub(crate) fn sender(&self) -> ObsSender {
        self.sender.clone()
    }

    pub(crate) fn status(&self) -> ApiResult {
        let configured = self
            .store
            .read(SecretKey::ObsPassword)
            .map_err(|_| (503, "無法開啟憑證保管庫，請確認系統權限"))?
            .is_some();
        let status = self.status.lock().unwrap_or_else(|e| e.into_inner());
        Ok(
            json!({"endpoint":format!("127.0.0.1:{}", self.port), "port":self.port,
            "password_configured":configured, "state":status.value["state"], "last_error":status.value["last_error"]}),
        )
    }

    pub(crate) fn configure(&mut self, body: &[u8]) -> ApiResult {
        let value: Value =
            serde_json::from_slice(body).map_err(|_| (400, "請提供正確的連線設定"))?;
        let object = value.as_object().ok_or((400, "請提供正確的連線設定"))?;
        if object
            .keys()
            .any(|key| !matches!(key.as_str(), "port" | "password" | "clear_password"))
        {
            return Err((400, "僅能設定這台電腦的 OBS 連接埠與密碼"));
        }
        let port = match object.get("port") {
            None => self.port,
            Some(port) => port
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or((400, "連接埠請填入 1 到 65535"))?,
        };
        let clear = match object.get("clear_password") {
            None => false,
            Some(value) => value.as_bool().ok_or((400, "請選擇是否清除密碼"))?,
        };
        let password = match object.get("password") {
            None => None,
            Some(value) => Some(
                value
                    .as_str()
                    .filter(|text| !text.is_empty() && text.len() <= 2560)
                    .ok_or((400, "請輸入密碼，或選擇清除已保存的密碼"))?,
            ),
        };
        if clear && password.is_some() {
            return Err((400, "請選擇保存或清除密碼其中一項"));
        }
        // Read first, so an unavailable vault cannot silently discard a saved password.
        let previous = self
            .store
            .read(SecretKey::ObsPassword)
            .map_err(|_| (503, "無法開啟憑證保管庫，設定尚未變更"))?;
        let next = if clear {
            None
        } else {
            password.map(Secret::new).or_else(|| previous.clone())
        };
        if clear {
            self.store
                .delete(SecretKey::ObsPassword)
                .map_err(|_| (503, "無法清除已保存的密碼"))?;
        } else if let Some(password) = password {
            self.store
                .write(SecretKey::ObsPassword, Secret::new(password))
                .map_err(|_| (503, "無法保存密碼，請確認憑證保管庫權限"))?;
        }
        let save = || -> io::Result<()> {
            if let Some(parent) = self.path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let temp = self.path.with_extension("tmp");
            std::fs::write(&temp, json!({"port":port}).to_string())?;
            std::fs::rename(temp, &self.path)
        };
        if save().is_err() {
            let _ = match previous {
                Some(secret) => self.store.write(SecretKey::ObsPassword, secret),
                None => self.store.delete(SecretKey::ObsPassword).map(|_| ()),
            };
            return Err((500, "無法保存連接埠，請確認設定資料夾可寫入"));
        }
        self.port = port;
        self.generation = self.generation.wrapping_add(1);
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = Snapshot {
            generation: self.generation,
            value: json!({"state":"connecting", "last_error":null}),
        };
        self.sender
            .0
            .try_send(Command::Configure(self.generation, port, next))
            .map_err(|_| {
                publish(&self.status, self.generation, json!({"state":"disconnected", "last_error":hub_lang::tr("設定已保存，連線忙碌中，請稍後再按保存")}));
                (503, "設定已保存，連線忙碌中，請稍後再按保存")
            })?;
        self.status()
    }

    pub(crate) fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = self.sender.0.send(Command::Stop);
            let _ = worker.join();
            publish(
                &self.status,
                self.generation,
                json!({"state":"disconnected", "last_error":null}),
            );
        }
    }
}
impl Drop for ObsConnection {
    fn drop(&mut self) {
        self.shutdown();
    }
}
