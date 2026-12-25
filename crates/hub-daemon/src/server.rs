use hub_actions::{ActionBackend, ActionError, ActionKind, ActionOutcome};
use hub_flow::{AppConfig, AtomicProfileStore, DispatchMode, FlowDispatcher};
use hub_hal::{HidTransport, ModuleModel, VirtualHubTransport};
use hub_modules::{ModuleCodec, StandardModuleCodec};
use hub_win32::{OfficialSoftwareProbe, Win32HidTransport};
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MAX_BODY: usize = 262_144;
type ApiResult = Result<Value, (u16, &'static str)>;

/// Constant-space virtual action sink: simulation never affects the desktop.
#[derive(Default)]
struct SimulationBackend {
    released_key_count: u64,
}
impl ActionBackend for SimulationBackend {
    fn execute(&mut self, action: &ActionKind) -> Result<ActionOutcome, ActionError> {
        Ok(ActionOutcome {
            executed: true,
            summary: match action {
                ActionKind::Hotkey { .. } => "快捷鍵已模擬",
                ActionKind::Media { .. } => "媒體控制已模擬",
                ActionKind::Audio { .. } => "音量調整已模擬",
                ActionKind::OpenUrl { .. } => "開啟網頁已模擬",
                _ => "動作已模擬",
            }
            .into(),
        })
    }
    fn release_held_keys(&mut self, keys: &[String]) {
        self.released_key_count = self.released_key_count.saturating_add(keys.len() as u64);
    }
}

pub struct Server {
    listener: TcpListener,
    native: bool,
    store: AtomicProfileStore,
    config: AppConfig,
    dispatcher: FlowDispatcher<SimulationBackend>,
    preview: bool,
    native_transport: Win32HidTransport,
}

impl Server {
    /// Always binds IPv4 loopback; port zero is supported for integration tests.
    pub fn bind(port: u16, native: bool, path: PathBuf) -> io::Result<Self> {
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir()?.join(path)
        };
        let store = AtomicProfileStore::new(path);
        let config = store.load_or_recover().map_err(io::Error::other)?;
        validate_config(&config).map_err(|_| io::Error::other("invalid stored configuration"))?;
        Ok(Self {
            listener: TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))?,
            native,
            store,
            dispatcher: FlowDispatcher::new(config.clone(), SimulationBackend::default()),
            config,
            preview: false,
            native_transport: Win32HidTransport::default(),
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Processes one connection, keeping all state serialized without locks or workers.
    pub fn serve_one(&mut self) -> io::Result<()> {
        let (mut stream, _) = self.listener.accept()?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let request = match read_request(&mut stream) {
            Ok(request) => request,
            Err((status, message)) => {
                return respond(
                    &mut stream,
                    status,
                    "application/json",
                    json!({"error":message}).to_string().as_bytes(),
                    None,
                )
            }
        };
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
                .is_some_and(|o| !allowed_origin(o))
        {
            return respond(
                &mut stream,
                403,
                "application/json",
                b"{\"error\":\"local origin required\"}",
                None,
            );
        }
        let origin = request.origin.as_deref();
        if request.method == "OPTIONS" {
            return respond(&mut stream, 204, "application/json", b"", origin);
        }
        if request.method == "GET" {
            let asset = match request.path.as_str() {
                "/" | "/index.html" => Some((
                    "text/html; charset=utf-8",
                    include_str!("../../../app/index.html"),
                )),
                "/app.css" => Some((
                    "text/css; charset=utf-8",
                    include_str!("../../../app/app.css"),
                )),
                "/app.js" => Some((
                    "text/javascript; charset=utf-8",
                    include_str!("../../../app/app.js"),
                )),
                _ => None,
            };
            if let Some((kind, body)) = asset {
                return respond(&mut stream, 200, kind, body.as_bytes(), origin);
            }
        }
        let result = if matches!(request.method.as_str(), "POST" | "PUT")
            && request.content_type.split(';').next() != Some("application/json")
        {
            Err((415, "application/json required"))
        } else {
            self.route(&request)
        };
        let (status, body) = match result {
            Ok(value) => (200, value),
            Err((status, error)) => (status, json!({"error":error})),
        };
        respond(
            &mut stream,
            status,
            "application/json; charset=utf-8",
            body.to_string().as_bytes(),
            origin,
        )
    }

    fn route(&mut self, req: &Request) -> ApiResult {
        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/api/health") => Ok(
                json!({"version":env!("CARGO_PKG_VERSION"), "mode":if self.native {"native"} else {"virtual"}, "dispatch_mode":if self.preview {"editing_preview"} else {"active"}, "official_software":OfficialSoftwareProbe::scan(), "active_profile_id":self.dispatcher.active_profile_id(), "native_input_available":false}),
            ),
            ("GET", "/api/devices") => {
                let devices = if self.native {
                    self.native_transport.discover()
                } else {
                    VirtualHubTransport::full_six_module_kit().discover()
                }
                .map_err(|_| (503, "device discovery unavailable"))?;
                Ok(json!({"devices":devices}))
            }
            ("GET", "/api/config") => Ok(json!(self.config)),
            ("GET", "/api/config/export") => Ok(json!(self.config.export_sanitized())),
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
                self.store
                    .save(&config)
                    .map_err(|_| (500, "configuration could not be saved"))?;
                let manual_selection = req.path.ends_with("/import")
                    || serde_json::from_slice::<Value>(&req.body)
                        .ok()
                        .is_some_and(|body| body["manual_profile_selection"] == true);
                self.dispatcher
                    .replace_config(config.clone(), manual_selection);
                self.dispatcher.set_mode(if self.preview {
                    DispatchMode::EditingPreview
                } else {
                    DispatchMode::Active
                });
                self.config = config;
                Ok(json!(self.config))
            }
            ("POST", "/api/mode") => {
                let body: Value =
                    serde_json::from_slice(&req.body).map_err(|_| (400, "invalid JSON"))?;
                self.preview = match body["mode"].as_str() {
                    Some("active") => false,
                    Some("editing_preview") => true,
                    _ => return Err((400, "invalid mode")),
                };
                self.dispatcher.set_mode(if self.preview {
                    DispatchMode::EditingPreview
                } else {
                    DispatchMode::Active
                });
                Ok(
                    json!({"mode":if self.preview {"editing_preview"} else {"active"},"held_keys_released":true}),
                )
            }
            ("POST", "/api/simulate/event") => self.simulate(&req.body),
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
                let switched = self.dispatcher.on_foreground_process_changed(process);
                self.config.active_profile_id = self.dispatcher.active_profile_id().into();
                Ok(
                    json!({"active_profile_id":self.dispatcher.active_profile_id(), "switched":switched.is_some()}),
                )
            }
            _ => Err((404, "route not found")),
        }
    }

    fn simulate(&mut self, raw: &[u8]) -> ApiResult {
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
            match self.dispatcher.handle_event(&event) {
                Ok(Some(outcome)) => outcomes.push(outcome),
                Ok(None) => (),
                Err(_) => failure = true,
            }
            steps.extend_from_slice(self.dispatcher.last_steps());
        }
        // Every test is a complete gesture, including release on failed actions.
        self.dispatcher.release_all_held();
        if failure {
            return Err((422, "action blocked or failed; held keys released"));
        }
        self.config.active_profile_id = self.dispatcher.active_profile_id().into();
        Ok(
            json!({"outcomes":outcomes,"steps":steps,"preview":self.preview,"held_keys_released":true,"released_key_count":self.dispatcher.backend().released_key_count,"active_profile_id":self.dispatcher.active_profile_id()}),
        )
    }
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
    let mut ids = std::collections::HashSet::new();
    for profile in &config.profiles {
        if profile.id.is_empty() || !ids.insert(&profile.id) {
            return Err((400, "duplicate or empty profile id"));
        }
        let mut controls = std::collections::HashSet::new();
        for binding in &profile.bindings {
            let count = match binding.model {
                ModuleModel::M4315 => 15,
                ModuleModel::M003K => 3,
                ModuleModel::M032LE => 2,
                ModuleModel::M131E => 1,
                ModuleModel::M005S => 5,
                _ => 0,
            };
            if binding.control_index >= count
                || !controls.insert((&binding.model, binding.control_index))
            {
                return Err((400, "invalid or duplicate control binding"));
            }
        }
    }
    Ok(())
}

fn allowed_origin(origin: &str) -> bool {
    let Some(authority) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    let (host, port) = authority
        .split_once(':')
        .map_or((authority, None), |(h, p)| (h, Some(p)));
    matches!(host, "localhost" | "127.0.0.1")
        && port.is_none_or(|p| p.parse::<u16>().is_ok_and(|n| n > 0))
}

struct Request {
    method: String,
    path: String,
    host: String,
    origin: Option<String>,
    content_type: String,
    body: Vec<u8>,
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
            "content-length" => {
                length = value
                    .parse::<usize>()
                    .map_err(|_| (400, "invalid length"))?
            }
            "transfer-encoding" => return Err((400, "transfer encoding unsupported")),
            _ => (),
        }
    }
    if length > MAX_BODY {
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
) -> io::Result<()> {
    let cors = origin.map(|o| format!("Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, PUT, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\n")).unwrap_or_default();
    write!(stream,"HTTP/1.1 {status} Response\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; connect-src 'self' http://localhost:* http://127.0.0.1:*; style-src 'self'; script-src 'self'; frame-ancestors 'none'\r\n{cors}\r\n",body.len())?;
    stream.write_all(body)
}

pub fn serve_args(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let mut port = 17890;
    let mut native = false;
    let mut path = PathBuf::from("profiles.json");
    let (options, remainder) = args.as_chunks::<2>();
    for pair in options {
        match pair[0].as_str() {
            "--port" => port = pair[1].parse()?,
            "--mode" => {
                native = match pair[1].as_str() {
                    "native" => true,
                    "virtual" => false,
                    _ => return Err("mode must be virtual or native".into()),
                }
            }
            "--config" => path = PathBuf::from(&pair[1]),
            _ => return Err("unknown server option".into()),
        }
    }
    if !remainder.is_empty() {
        return Err("server option requires a value".into());
    }
    let mut server = Server::bind(port, native, path)?;
    println!("Settings: http://{}", server.local_addr()?);
    loop {
        if let Err(error) = server.serve_one() {
            eprintln!("connection failed: {}", error.kind());
        }
    }
}
