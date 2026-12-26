use hub_actions::ActionError;
use hub_autostart::{
    AutostartManager, MemoryRegistry, RegistryBackend, RegistryError, SingleInstanceGuard,
    VALUE_NAME,
};
use hub_daemon::audio_devices::AudioLister;
use hub_daemon::autostart::AutostartFactory;
use hub_daemon::server::{Server, UserServices};
use hub_flow::{AppConfig, AtomicProfileStore};
use hub_hal::{DeviceCommand, DeviceDescriptor, HalError, HidTransport, VirtualHubTransport};
use hub_integrations::MemorySecretStore;
#[cfg(windows)]
use hub_win32::audio_endpoints::list_audio_endpoints;
use hub_win32::audio_endpoints::{AudioEndpoint, AudioFlow};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::new();
    for chunk in bytes.chunks(3) {
        let group = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            result.push(if i <= chunk.len() {
                char::from(ABC[((group >> (18 - i * 6)) & 63) as usize])
            } else {
                '='
            });
        }
    }
    result
}

/// Generate a real 1x1 RGBA PNG with an uncompressed DEFLATE block. No fixture,
/// binary blob, image encoder dependency, or local path is needed.
fn tiny_png() -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(name);
        out.extend(data);
        let mut crc = !0u32;
        for byte in name.iter().chain(data) {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
            }
        }
        out.extend((!crc).to_be_bytes());
    }
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend(1u32.to_be_bytes());
    header.extend(1u32.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &header);
    let pixels = [0u8, 255, 0, 0, 255];
    let mut zlib = vec![0x78, 0x01, 1, 5, 0, 0xfa, 0xff];
    zlib.extend(pixels);
    let (mut a, mut b) = (1u32, 0u32);
    for byte in pixels {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend(((b << 16) | a).to_be_bytes());
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    png
}
fn new_config_path() -> PathBuf {
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir()
        .join(format!("masterhub-ipc-{}-{number}", std::process::id()))
        .join("profiles.json")
}
struct Fixture {
    server: Server,
    path: PathBuf,
}
impl Fixture {
    fn new(native: bool) -> Self {
        Self::with_store(native, Box::new(MemorySecretStore::new()))
    }
    fn with_store(native: bool, secrets: Box<dyn hub_integrations::SecretStore>) -> Self {
        let path = new_config_path();
        Self {
            server: Server::bind_with_secret_store(0, native, path.clone(), secrets).unwrap(),
            path,
        }
    }
    fn with_autostart(autostart: AutostartFactory) -> Self {
        let path = new_config_path();
        let services = UserServices {
            autostart,
            ..UserServices::detached(Box::new(MemorySecretStore::new()))
        };
        Self {
            server: Server::bind_with(0, false, path.clone(), services).unwrap(),
            path,
        }
    }
    /// A native server that sees these sound devices and not those of the computer.
    fn with_audio(audio: AudioLister) -> Self {
        let path = new_config_path();
        let services = UserServices {
            audio,
            ..UserServices::detached(Box::new(MemorySecretStore::new()))
        };
        Self {
            server: Server::bind_with(0, true, path.clone(), services).unwrap(),
            path,
        }
    }
    fn raw(&mut self, request: String) -> String {
        String::from_utf8(self.raw_bytes(request)).unwrap()
    }
    fn raw_bytes(&mut self, request: String) -> Vec<u8> {
        let address = self.server.local_addr().unwrap();
        assert_eq!(address.ip().to_string(), "127.0.0.1");
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| self.server.serve_one().unwrap());
            let mut stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(10)))
                .unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut response = Vec::new();
            stream.read_to_end(&mut response).unwrap();
            worker.join().unwrap();
            response
        })
    }
    fn request(&mut self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let response = self.raw(format!("{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",self.server.local_addr().unwrap(),body.len()));
        (
            response.split_whitespace().nth(1).unwrap().parse().unwrap(),
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap(),
        )
    }
    fn config(&mut self) -> Value {
        self.request("GET", "/api/config", Value::Null).1
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.path.parent().unwrap());
    }
}

#[test]
fn closing_the_window_is_asked_once_and_then_remembered() {
    let mut f = Fixture::new(false);
    let asked = json!({"on_close":"ask"});
    assert_eq!(f.request("GET", "/api/window", Value::Null), (200, asked));
    let keep = json!({"on_close":"keep"});
    let answer = f.request("PUT", "/api/window", keep.clone());
    assert_eq!(answer, (200, keep.clone()));
    let wrong = f.request("PUT", "/api/window", json!({"on_close":"explode"}));
    assert_eq!(wrong.0, 400);
    assert_eq!(f.request("GET", "/api/window", Value::Null), (200, keep));
    assert!(f.path.with_file_name("window.json").is_file());
}

#[test]
fn tray_profiles_pause_resume_and_shutdown_use_live_state() {
    let mut f = Fixture::new(false);
    let (status, tray) = f.request("GET", "/api/tray/state", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(tray["summary"]["modules_detected"], 6);
    assert_eq!(tray["summary"]["paused"], false);
    assert!(tray["summary"]["official_software_running"].is_boolean());
    assert!(!tray["summary"].to_string().contains("default"));
    assert!(tray["menu"].to_string().contains("暫停控制"));
    let mut config = f.config();
    config["profiles"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"live","name":"直播頁","bindings":[]}));
    config["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":0,"label":"chord","action":{"type":"hotkey","keys":["Ctrl","M"]}}]);
    assert_eq!(f.request("PUT", "/api/config", config).0, 200);
    assert_eq!(
        f.request(
            "POST",
            "/api/tray/command",
            json!({"command":"select_profile","id":"missing"})
        )
        .0,
        400
    );
    assert_eq!(
        f.request(
            "POST",
            "/api/tray/command",
            json!({"command":"select_profile","id":"live"})
        )
        .0,
        200
    );
    let config = f.config();
    assert_eq!(config["active_profile_id"], "live");
    assert_eq!(
        AtomicProfileStore::new(&f.path)
            .load_or_recover()
            .unwrap()
            .active_profile_id,
        "live"
    );
    let (_, tray) = f.request("GET", "/api/tray/state", Value::Null);
    let profiles = tray["menu"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["type"] == "submenu")
        .unwrap()["items"]
        .as_array()
        .unwrap();
    assert_eq!(
        profiles.iter().filter(|p| p["is_checked"] == true).count(),
        1
    );
    assert_eq!(
        profiles.iter().find(|p| p["is_checked"] == true).unwrap()["command"]["id"],
        "live"
    );
    let revision = config["revision"].clone();
    assert_eq!(
        f.request(
            "POST",
            "/api/tray/command",
            json!({"command":"select_profile","id":"live"})
        )
        .0,
        409
    );
    assert_eq!(f.config()["revision"], revision);
    f.request(
        "POST",
        "/api/tray/command",
        json!({"command":"select_profile","id":"default"}),
    );
    let (status, paused) = f.request("POST", "/api/tray/command", json!({"command":"pause"}));
    assert_eq!(status, 200);
    assert_eq!(paused["summary"]["paused"], true);
    assert_eq!(paused["held_keys_released"], true);
    let cfg = f.config();
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    f.request("POST", "/api/mode", json!({"mode":"active"}));
    let (_, event) = f.request(
        "POST",
        "/api/simulate/event",
        json!({"model":"M4315","control_index":0}),
    );
    assert_eq!(event["paused"], true);
    assert_eq!(event["released_key_count"], 0);
    assert!(event["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|o| o["executed"] == false));
    assert_eq!(
        f.request("POST", "/api/tray/command", json!({"command":"resume"}))
            .0,
        200
    );
    let (_, event) = f.request(
        "POST",
        "/api/simulate/event",
        json!({"model":"M4315","control_index":0}),
    );
    assert_eq!(event["released_key_count"], 2);
    let (_, end) = f.request("POST", "/api/tray/command", json!({"command":"shutdown"}));
    assert_eq!(end["summary"]["is_shutting_down"], true);
    assert_eq!(end["held_keys_released"], true);
    assert_eq!(
        f.request("POST", "/api/tray/command", json!({"command":"resume"}))
            .0,
        409
    );
}

#[test]
fn display_preview_renders_generated_png_and_rejects_bad_or_oversized_inputs() {
    let mut f = Fixture::new(false);
    let data = base64(&tiny_png());
    let (status, image) = f.request("POST", "/api/display/preview", json!({"data_base64":data}));
    assert_eq!(status, 200, "{image}");
    assert_eq!(image["frame_count"], 1);
    assert_eq!(image["width"], 72);
    assert_eq!(image["height"], 72);
    assert_eq!(image["cache_key_hex"].as_str().unwrap().len(), 32);
    assert_eq!(
        image["rgba_base64"],
        base64(&[255u8, 0, 0, 255].repeat(72 * 72))
    );
    assert_eq!(image.as_object().unwrap().len(), 5);
    assert!(!image.to_string().contains("path"));
    let (_, same) = f.request("POST", "/api/display/preview", json!({"data_base64":data}));
    assert_eq!(image, same);
    for body in [
        json!({"data_base64":"!!!!"}),
        json!({"data_base64":base64(b"not image")}),
        json!({"data_base64":base64(&tiny_png()[..24])}),
        json!({"data_base64":data,"width":0}),
        json!({"data_base64":data,"height":145}),
        json!({"data_base64":data,"width":1.5}),
        json!({"path":"not accepted"}),
    ] {
        assert_eq!(f.request("POST", "/api/display/preview", body).0, 400);
    }
    assert_eq!(
        f.request(
            "POST",
            "/api/display/preview",
            json!({"data_base64":base64(&vec![0;65537])})
        )
        .0,
        413
    );
    // Request limit is enforced from headers, before reading a large body.
    let response = f.raw(format!("POST /api/display/preview HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: 90001\r\n\r\n", f.server.local_addr().unwrap()));
    assert!(response.starts_with("HTTP/1.1 413"));
    let mut large = tiny_png();
    large[16..20].copy_from_slice(&257u32.to_be_bytes());
    assert_eq!(
        f.request(
            "POST",
            "/api/display/preview",
            json!({"data_base64":base64(&large)})
        )
        .0,
        400
    );
}

fn red_gif() -> Vec<u8> {
    let mut gif = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\xff\0\0\0".to_vec();
    gif.extend_from_slice(b"\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0\x3b");
    gif
}

fn apply_body(id: &str, model: &str, slot: u8, image: &[u8]) -> Value {
    json!({"logical_id":id, "model":model, "slot_index":slot, "width":72, "height":72,
        "data_base64":base64(image)})
}

#[test]
fn display_apply_sends_once_then_skips_the_unchanged_picture() {
    let mut f = Fixture::new(false);
    wait_until("the usual pictures", || panel_state(&mut f) == "sent");
    for (id, model, slot) in [
        ("sim-m4315-0", "M4315", 0),
        ("sim-m4315-0", "M4315", 14),
        ("sim-m131e-0", "M131E", 0),
    ] {
        let body = apply_body(id, model, slot, &tiny_png());
        let (status, first) = f.request("POST", "/api/display/apply", body.clone());
        assert_eq!(status, 200, "{first}");
        assert_eq!(first["status"], "synced");
        assert_eq!(first["frames"], 1);
        assert!(first["chunks_sent"].as_u64().unwrap() > 0);
        assert_eq!(first["cache_key_hex"].as_str().unwrap().len(), 32);
        assert_eq!(first.as_object().unwrap().len(), 4);
        let (status, second) = f.request("POST", "/api/display/apply", body.clone());
        assert_eq!(status, 200);
        assert_eq!(
            second,
            json!({"status":"skipped_unchanged", "frames":0, "chunks_sent":0,
                "cache_key_hex":first["cache_key_hex"]})
        );
        // The screen decides the size, not the preview.
        let mut smaller = body.clone();
        smaller["width"] = json!(8);
        let (_, same) = f.request("POST", "/api/display/apply", smaller);
        assert_eq!(same["status"], "skipped_unchanged");
        // Another picture, and going back needs a full transfer again.
        let mut other = body.clone();
        other["data_base64"] = json!(base64(&red_gif()));
        let (_, other) = f.request("POST", "/api/display/apply", other);
        assert_eq!(other["status"], "synced");
        assert_ne!(other["cache_key_hex"], first["cache_key_hex"]);
        assert_eq!(f.request("POST", "/api/display/apply", body).1, first);
    }
}

#[test]
fn display_apply_rejects_bad_pictures_targets_and_foreign_requests() {
    let mut f = Fixture::new(false);
    let good = apply_body("sim-m4315-0", "M4315", 0, &tiny_png());
    let with = |field: &str, value: Value| {
        let mut body = good.clone();
        body[field] = value;
        body
    };
    for (body, expected) in [
        (with("data_base64", json!("!!!!")), 400),
        (with("data_base64", json!(base64(b"not image"))), 400),
        (with("data_base64", json!(base64(&tiny_png()[..24]))), 400),
        (with("data_base64", json!(base64(&vec![0; 65537]))), 413),
        (with("width", json!(145)), 400),
        (with("slot_index", json!(15)), 400),
        (with("slot_index", json!(-1)), 400),
        (with("slot_index", json!(256)), 400),
        (with("slot_index", Value::Null), 400),
        (with("model", json!("M003K")), 400),
        (with("model", json!("M131E")), 400),
        (with("logical_id", Value::Null), 400),
        (with("logical_id", json!("unknown-private-id")), 404),
    ] {
        let (status, error) = f.request("POST", "/api/display/apply", body);
        assert_eq!(status, expected, "{error}");
        assert_eq!(error.as_object().unwrap().len(), 1);
        assert!(!error.to_string().contains("private"));
    }
    // None of these reached the screen.
    assert_eq!(
        f.request("POST", "/api/display/apply", good).1["status"],
        "synced"
    );
    let host = f.server.local_addr().unwrap();
    for (path, limit) in [
        ("/api/display/apply", 90_000),
        ("/api/plugins/inspect", 65_536),
    ] {
        let head = format!("POST {path} HTTP/1.1\r\nHost: {host}\r\n");
        for (rest, expected) in [
            (
                format!(
                    "Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                    limit + 1
                ),
                "413",
            ),
            ("Origin: https://evil.example\r\n\r\n".into(), "403"),
            ("Content-Type: text/plain\r\n\r\n".into(), "415"),
        ] {
            let response = f.raw(format!("{head}{rest}"));
            assert!(response.starts_with(&format!("HTTP/1.1 {expected}")));
        }
        assert_eq!(f.request("GET", path, Value::Null).0, 404);
    }
}

/// A virtual hub in the place of the Windows devices, with a plug that can be pulled.
#[derive(Clone)]
struct PluggableHub {
    hub: Arc<Mutex<VirtualHubTransport>>,
    connected: Arc<AtomicBool>,
}
impl PluggableHub {
    fn new() -> Self {
        Self {
            hub: Arc::new(Mutex::new(VirtualHubTransport::full_six_module_kit())),
            connected: Arc::new(AtomicBool::new(true)),
        }
    }
    fn pictures(&self) -> usize {
        self.hub.lock().unwrap().sent_commands("sim-m4315-0").len()
    }
}
impl HidTransport for PluggableHub {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        if self.connected.load(Ordering::SeqCst) {
            self.hub.lock().unwrap().discover()
        } else {
            Ok(vec![])
        }
    }
    fn poll_input(&mut self, id: &str) -> Result<Option<Vec<u8>>, HalError> {
        if self.connected.load(Ordering::SeqCst) {
            self.hub.lock().unwrap().poll_input(id)
        } else {
            Err(HalError::DeviceNotFound("removed".into()))
        }
    }
    fn send_command(&mut self, id: &str, command: &DeviceCommand) -> Result<(), HalError> {
        self.hub.lock().unwrap().send_command(id, command)
    }
}

/// The keys whose pictures were sent since `from`, sorted.
fn drawn(hub: &PluggableHub, from: usize) -> Vec<u8> {
    let hub = hub.hub.lock().unwrap();
    let sent = hub.sent_commands("sim-m4315-0")[from..].iter();
    let mut slots: Vec<_> = sent
        .map(|command| match command {
            DeviceCommand::ShowImage { slot, .. } => *slot,
            other => panic!("{other:?}"),
        })
        .collect();
    slots.sort();
    slots
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let started = std::time::Instant::now();
    while !done() {
        assert!(started.elapsed().as_secs() < 20, "{what}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn native_with(hub: &PluggableHub, path: &Path) -> Fixture {
    let plugged = hub.clone();
    let services = UserServices {
        hid: Box::new(move || Box::new(plugged.clone())),
        ..UserServices::detached(Box::new(MemorySecretStore::new()))
    };
    Fixture {
        server: Server::bind_with(0, true, path.into(), services).unwrap(),
        path: path.into(),
    }
}

fn panel_state(f: &mut Fixture) -> Value {
    let list = f.request("GET", "/api/pictures", Value::Null).1;
    let panels = list["panels"].as_array().unwrap();
    let panel = panels.iter().find(|p| p["model"] == "M4315");
    panel.map_or(Value::Null, |p| p["state"].clone())
}

#[test]
fn keys_show_their_pictures_by_themselves_and_again_after_every_interruption() {
    let all: Vec<u8> = (0..15).collect();
    let hub = PluggableHub::new();
    let path = new_config_path();
    let mut f = native_with(&hub, &path);
    wait_until("every key gets a picture", || hub.pictures() == 15);
    assert_eq!(drawn(&hub, 0), all);
    wait_until("it says so", || panel_state(&mut f) == "sent");
    let dial = || hub.hub.lock().unwrap().sent_commands("sim-m131e-0").len();
    wait_until("the dial as well", || dial() == 1);

    // A new action, with the picture that the page drew for it.
    let mut config = f.config();
    config["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":3,"label":"播放",
        "action":{"type":"media","command":"PlayPause"}}]);
    let (status, saved) = f.request("PUT", "/api/config", config);
    assert_eq!(status, 200, "{saved}");
    wait_until("the key changes", || hub.pictures() == 16);
    assert_eq!(drawn(&hub, 15), [3]);
    assert_eq!(dial(), 1, "nothing changed there");

    // Out and in again, noticed by whoever looks first.
    let before = hub.pictures();
    hub.connected.store(false, Ordering::SeqCst);
    wait_until("the panel is gone", || {
        let list = f.request("GET", "/api/pictures", Value::Null).1;
        list["panels"].as_array().unwrap().is_empty()
    });
    hub.connected.store(true, Ordering::SeqCst);
    wait_until("everything is there again", || {
        hub.pictures() >= before + 15
    });
    wait_until("it says so", || panel_state(&mut f) == "sent");
    assert_eq!(drawn(&hub, before)[..15].len(), 15);

    for (method, path, body) in [
        ("POST", "/api/pictures/resend", json!({})),
        ("POST", "/api/tray/command", json!({"command":"pause"})),
        ("POST", "/api/tray/command", json!({"command":"resume"})),
    ] {
        let before = hub.pictures();
        assert_eq!(f.request(method, path, body.clone()).0, 200);
        if body["command"] != "pause" {
            wait_until("drawn again", || hub.pictures() == before + 15);
            assert_eq!(drawn(&hub, before), all);
        }
    }

    // A restart, and no page is ever opened.
    f.server.shutdown();
    let before = hub.pictures();
    let mut f = native_with(&hub, &path);
    wait_until("drawn after a restart", || hub.pictures() == before + 15);
    f.server.shutdown();
    let end = hub.pictures();
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(hub.pictures(), end, "nothing is sent after the end");
}

#[test]
fn a_knob_does_something_else_for_every_movement() {
    let mut f = Fixture::new(false);
    let mut config = f.config();
    let one = |model: &str, gesture: &str, label: &str, step: i8| {
        json!({"model":model,"control_index":0,"label":label,"gesture":gesture,
            "action":{"type":"audio","target":"DefaultOutput","op":{"StepPercent":step}}})
    };
    let good = json!([
        one("M003K", "increase", "大", 5),
        one("M003K", "decrease", "小", -5)
    ]);
    config["profiles"][0]["bindings"] = good.clone();
    let (status, saved) = f.request("PUT", "/api/config", config);
    assert_eq!(status, 200, "{saved}");
    let turn = |f: &mut Fixture, kind: &str, value: i8| {
        let body = json!({"model":"M003K","control_index":0,"kind":kind,"value":value});
        let (status, result) = f.request("POST", "/api/simulate/event", body);
        assert_eq!(status, 200, "{result}");
        let done = result["outcomes"].as_array().unwrap().len();
        let log = f.request("GET", "/api/activity", Value::Null).1;
        (done, log["events"][0]["label"].clone())
    };
    assert_eq!(turn(&mut f, "rotate", 1), (1, json!("大")));
    assert_eq!(turn(&mut f, "rotate", -1), (1, json!("小")));
    assert_eq!(turn(&mut f, "press", 1), (0, Value::Null));

    for bad in [
        json!([
            one("M003K", "increase", "", 5),
            one("M003K", "increase", "", 5)
        ]),
        json!([one("M032LE", "press", "", 5)]),
        json!([one("M4315", "press", "", 5)]),
        json!([one("M005S", "increase", "", 5)]),
    ] {
        let mut config = f.config();
        config["profiles"][0]["bindings"] = bad;
        assert_eq!(f.request("PUT", "/api/config", config).0, 400);
    }
}

#[test]
fn lights_and_the_pictures_of_a_movement_are_checked() {
    let mut f = Fixture::new(false);
    let light = |model: &str, zone: u8| json!({"model":model,"zone":zone,"color":[255,0,9]});
    let own = "0123456789abcdef0123456789abcdef";
    let dial = |model: &str, gesture: Value, picture: &str| {
        json!({"model":model,"control_index":0,"label":"","gesture":gesture,
            "moved_picture":picture,"action":{"type":"media","command":"PlayPause"}})
    };
    let mut put = |lights: Value, bindings: Value| {
        let mut config = f.config();
        config["profiles"][0]["lights"] = lights;
        config["profiles"][0]["bindings"] = bindings;
        f.request("PUT", "/api/config", config)
    };
    let (status, saved) = put(
        json!([light("M003K", 2), light("M005S", 4)]),
        json!([dial("M131E", json!("press"), own)]),
    );
    assert_eq!(status, 200, "{saved}");
    assert_eq!(
        saved["profiles"][0]["lights"][0]["color"],
        json!([255, 0, 9])
    );
    for bad in [
        json!([light("M003K", 3)]),
        json!([light("M4315", 0)]),
        json!([light("M003K", 1), light("M003K", 1)]),
    ] {
        assert_eq!(put(bad, json!([])).0, 400);
    }
    for bad in [
        dial("M131E", Value::Null, own),
        dial("M003K", json!("press"), own),
        dial("M131E", json!("press"), "../a"),
    ] {
        assert_eq!(put(json!([]), json!([bad])).0, 400);
    }
    // The colours can be shared, the file of a picture cannot.
    let shared = f.request("GET", "/api/config/export", Value::Null).1;
    let page = &shared["config"]["profiles"][0];
    assert_eq!(page["lights"].as_array().unwrap().len(), 2);
    assert!(!shared.to_string().contains(own));
}

#[test]
fn the_first_press_takes_the_wall_away_and_the_second_acts() {
    let mut f = Fixture::new(false);
    let mut config = f.config();
    config["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":0,"label":"歌",
        "action":{"type":"media","command":"PlayPause"}}]);
    assert_eq!(f.request("PUT", "/api/config", config.clone()).0, 200);
    let mut post = |what: &str, body: Value| f.request("POST", &format!("/api/wall/{what}"), body);
    assert_eq!(post("show", json!({})).0, 404);
    // As much of a JPEG as the engine looks at.
    let mut jpeg = vec![0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0, 72, 0, 72, 3];
    jpeg.extend([1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1, 0xff, 0xd9]);
    let head = json!({"name":"a.png","frames":1,"delay_ms":60000,"turns":0});
    let upload = post("begin", head).1["upload"].clone();
    let tiles = |tile: &[u8], n| json!({"upload":upload,"tiles":vec![base64(tile); n]});
    assert_eq!(post("tiles", tiles(b"no picture", 1)).0, 400);
    assert_eq!(post("tiles", tiles(&jpeg, 14)).0, 200);
    assert_eq!(
        post("finish", json!({"upload":upload})).0,
        400,
        "one is missing"
    );
    assert_eq!(post("tiles", tiles(&jpeg, 2)).0, 400, "one too many");
    let (status, wall) = post("finish", json!({"upload":upload}));
    assert_eq!((status, &wall["showing"]), (200, &json!(1)), "{wall}");
    assert_eq!(wall["walls"][0]["name"], "a.png");
    let cover = f.request("GET", "/api/wall/cover/1", Value::Null).1;
    assert_eq!(f.request("GET", "/api/wall/cover/2", Value::Null).0, 404);
    assert_eq!(cover["tiles"][14], json!(base64(&jpeg)));
    wait_until("the wall", || panel_state(&mut f) == "wall");

    let event = |f: &mut Fixture, model: &str, kind: &str| {
        let body = json!({"model":model,"control_index":0,"kind":kind,"value":1});
        let (status, result) = f.request("POST", "/api/simulate/event", body);
        assert_eq!(status, 200, "{result}");
        result["outcomes"].as_array().unwrap().len()
    };
    let showing = |f: &mut Fixture| f.request("GET", "/api/wall", Value::Null).1["showing"] == 1;
    event(&mut f, "M003K", "rotate");
    assert!(showing(&mut f), "knobs go on working under it");
    assert_eq!(event(&mut f, "M4315", "press"), 0);
    assert!(!showing(&mut f));
    assert_eq!(event(&mut f, "M4315", "press"), 1);
    wait_until("the icons", || panel_state(&mut f) == "sent");

    // Whoever changes the keys wants to see them.
    assert_eq!(f.request("POST", "/api/wall/show", json!({"id":1})).0, 200);
    let config = f.config();
    assert_eq!(f.request("PUT", "/api/config", config).0, 200);
    assert!(!showing(&mut f));

    let page = json!({"id":1,"page":"default"});
    let wall = f.request("POST", "/api/wall/page", page).1;
    assert_eq!(wall["walls"][0]["page"], "default");
    let times = json!({"on":true,"idle_seconds":30,"change_seconds":60});
    let wall = f.request("POST", "/api/wall/settings", times).1;
    assert_eq!(
        (&wall["idle_seconds"], &wall["change_seconds"]),
        (&json!(30), &json!(60))
    );
    let wall = f.request("POST", "/api/wall/remove", json!({"id":1})).1;
    assert_eq!((&wall["walls"], &wall["on"]), (&json!([]), &json!(false)));
}

#[test]
fn a_page_says_what_the_dial_shows_and_how_the_lights_shine() {
    let mut f = Fixture::new(false);
    let mut config = f.config();
    assert_eq!(config["profiles"][0].get("dial"), None);
    let activity = |f: &mut Fixture| f.request("GET", "/api/activity", Value::Null).1;
    assert_eq!(activity(&mut f)["readings"], Value::Null);
    config["profiles"][0]["dial"] = json!("temperatures");
    config["profiles"][0]["lights"] =
        json!([{"model":"M003K","zone":0,"color":[1,2,3],"effect":"rainbow"}]);
    let (status, mut saved) = f.request("PUT", "/api/config", config);
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["profiles"][0]["dial"], "temperatures");
    assert_eq!(saved["profiles"][0]["lights"][0]["effect"], "rainbow");
    assert_eq!(activity(&mut f)["readings"]["cpu_temperature"], 62);
    saved["profiles"][0]["dial"] = json!("moon");
    assert_eq!(f.request("PUT", "/api/config", saved).0, 400);
}

#[test]
fn the_dial_has_several_views_and_the_port_of_the_cable_is_kept() {
    let mut f = Fixture::new(false);
    let turn = |f: &mut Fixture, page: u32| {
        let status = f.request("POST", "/api/dial-page", json!({"page": page})).0;
        let activity = f.request("GET", "/api/activity", Value::Null).1;
        (status, activity["dial_page"].clone())
    };
    let mut config = f.config();
    config["usb_port"] = json!("U3");
    config["profiles"][0]["dial"] = json!("clock");
    config["profiles"][0]["dial_more"] =
        json!([{"face": "codex_usage", "account": 0}, {"face": "memory"}]);
    let (status, saved) = f.request("PUT", "/api/config", config);
    assert_eq!(status, 200, "{saved}");
    assert_eq!(f.config()["usb_port"], "U3");
    assert_eq!(turn(&mut f, 2), (200, json!(2)));
    assert_eq!(turn(&mut f, 3), (404, json!(2)));
    for (name, wrong) in [
        ("dial_seconds", json!(2)),
        ("dial_more", json!(vec![json!({"face": "date"}); 10])),
    ] {
        let mut config = f.config();
        config["profiles"][0][name] = wrong;
        assert_eq!(f.request("PUT", "/api/config", config).0, 400, "{name}");
    }
    let mut config = f.config();
    config["usb_port"] = json!("U9");
    assert_eq!(f.request("PUT", "/api/config", config).0, 400);
}

#[test]
fn a_page_says_which_values_its_keys_show() {
    let mut f = Fixture::new(false);
    let mut config = f.config();
    config["profiles"][0]["key_faces"] = json!([{"slot":4,"face":"cpu_load"}]);
    config["profiles"][0]["resting"] =
        json!({"seconds":30,"faces":[{"slot":0,"face":"clock"},{"slot":14,"face":"download"}]});
    let (status, saved) = f.request("PUT", "/api/config", config);
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["profiles"][0]["key_faces"][0]["slot"], 4);
    let wrong = [
        ("key_faces", json!([{"slot":15,"face":"clock"}])),
        ("key_faces", json!([{"slot":1,"face":"now_playing"}])),
        (
            "key_faces",
            json!([{"slot":1,"face":"clock"},{"slot":1,"face":"memory"}]),
        ),
        ("resting", json!({"seconds":1,"faces":[]})),
    ];
    for (field, value) in wrong {
        let mut config = saved.clone();
        config["profiles"][0][field] = value;
        assert_eq!(f.request("PUT", "/api/config", config).0, 400, "{field}");
    }
    let (status, faces) = f.request("GET", "/api/key-faces/cpu_load,download", Value::Null);
    assert_eq!(status, 200);
    assert!(faces["cpu_load"].is_string() && faces["download"].is_string());
    for name in ["temperatures", "secret", ""] {
        let path = format!("/api/key-faces/{name}");
        assert_eq!(f.request("GET", &path, Value::Null).0, 400, "{name}");
    }
    let activity = f.request("GET", "/api/activity", Value::Null).1;
    assert_eq!(activity["resting"], false);
}

#[test]
fn panels_of_the_user_are_kept_and_checked_like_the_keys() {
    let mut f = Fixture::new(false);
    let key = |index: u8| json!({"model":"M4315","control_index":index,"label":"播放","awaiting_import_consent":false,"action":{"type":"media","command":"PlayPause"}});
    let panel = |id: &str| json!({"id":id,"name":"我的開發","bindings":[key(2)],"key_faces":[{"slot":0,"face":"claude_session"},{"slot":1,"face":"disk_free"}]});
    let mut config = f.config();
    config["panels"] = json!([panel("a"), panel("b")]);
    let (status, saved) = f.request("PUT", "/api/config", config);
    assert_eq!(status, 200);
    assert_eq!(saved["panels"], json!([panel("a"), panel("b")]));
    let with = |field: &str, value: Value| {
        let mut one = panel("a");
        one[field] = value;
        json!([one])
    };
    let mut knob = key(0);
    knob["model"] = json!("M003K");
    let many: Vec<_> = (0..31).map(|n| panel(&n.to_string())).collect();
    let wrong = [
        json!([panel("a"), panel("a")]),
        json!(many),
        with("name", json!(" ")),
        with("bindings", json!([knob])),
        with("bindings", json!([key(15)])),
        with("bindings", json!([key(1), key(1)])),
        with("key_faces", json!([{"slot":1,"face":"now_playing"}])),
    ];
    for panels in wrong {
        let mut config = saved.clone();
        config["panels"] = panels.clone();
        let (status, _) = f.request("PUT", "/api/config", config);
        assert_eq!(status, 400, "{panels}");
    }
    let names = "claude_session,claude_week,claude_usage,antigravity_usage,disk_free";
    let path = format!("/api/key-faces/{names}");
    let (status, faces) = f.request("GET", &path, Value::Null);
    assert_eq!(status, 200);
    let mut pictures: Vec<_> = names.split(',').map(|name| faces[name].as_str()).collect();
    assert!(pictures.iter().all(Option::is_some));
    pictures.sort();
    pictures.dedup();
    assert_eq!(pictures.len(), 5);
}

#[test]
fn ai_accounts_can_be_set_up_without_starting_a_program() {
    let mut f = Fixture::new(false);
    let (status, all) = f.request("GET", "/api/ai", Value::Null);
    assert_eq!((status, &all["minutes"]), (200, &json!(5)));
    assert_eq!(all["accounts"].as_array().unwrap().len(), 3);
    let change = json!({"minutes": 30, "on": {"antigravity": false}});
    let (status, all) = f.request("PUT", "/api/ai", change);
    assert_eq!((status, &all["minutes"]), (200, &json!(30)));
    assert_eq!(all["on"]["antigravity"], false);
    assert_eq!(f.request("PUT", "/api/ai", json!({"minutes": 7})).0, 400);
    let faces = "/api/key-faces/claude_session,antigravity_usage";
    assert_eq!(f.request("GET", faces, Value::Null).0, 200);
    let new = json!({"service": "codex", "name": "公司"});
    let (status, all) = f.request("POST", "/api/ai/accounts", new);
    assert_eq!((status, &all["added"]), (200, &json!(1)));
    let one = json!({"service": "codex", "id": 1});
    let renamed = json!({"service": "codex", "id": 1, "name": "家裡"});
    let (status, all) = f.request("POST", "/api/ai/accounts/name", renamed);
    assert_eq!(status, 200);
    assert!(all.to_string().contains("家裡"));
    let nobody = json!({"service": "codex", "id": 9, "name": "x"});
    let path = "/api/ai/accounts/name";
    assert_eq!(f.request("POST", path, nobody).0, 404);
    let own = "/api/key-faces/codex_usage:1,codex_compare_week";
    assert_eq!(f.request("GET", own, Value::Null).0, 200);
    let sign_in = "/api/ai/accounts/sign-in";
    assert_eq!(f.request("POST", sign_in, one.clone()).0, 422);
    assert_eq!(f.request("POST", "/api/ai/refresh", Value::Null).0, 200);
    let remove = "/api/ai/accounts/remove";
    let (status, all) = f.request("POST", remove, one.clone());
    assert_eq!(
        (status, all["accounts"].as_array().unwrap().len()),
        (200, 3)
    );
    assert_eq!(f.request("POST", remove, one).0, 404);
}

#[test]
fn brightness_and_programs_never_touch_this_computer_in_a_test() {
    let level = |level: Value| json!({"level":level});
    let modules = json!({"keys":80,"dial":60,"dim_after_seconds":300,"dim_to":5});
    let mut f = Fixture::new(false);
    let (status, now) = f.request("GET", "/api/brightness", Value::Null);
    assert_eq!(
        (status, now),
        (
            200,
            json!({"modules": null, "dark_when_away": true,"computer":[50]})
        )
    );
    let put = |f: &mut Fixture, body: Value| f.request("PUT", "/api/brightness/modules", body);
    assert_eq!(put(&mut f, modules.clone()), (200, modules.clone()));
    assert_eq!(put(&mut f, json!({"keys":0,"dial":60,"dim_to":5})).0, 400);
    let now = f.request("GET", "/api/brightness", Value::Null).1;
    assert_eq!(now["modules"], modules);
    let computer = "/api/brightness/computer";
    assert_eq!(f.request("POST", computer, level(json!(70))).0, 200);
    assert_eq!(f.request("POST", computer, level(json!(101))).0, 400);
    let apps = f.request("GET", "/api/apps", Value::Null).1;
    assert!(!apps["apps"].as_array().unwrap().is_empty());
    let programs = f.request("GET", "/api/audio/programs", Value::Null).1;
    assert!(!programs["programs"].as_array().unwrap().is_empty());

    // A native engine that may not ask this computer.
    let mut f = Fixture::new(true);
    let now = f.request("GET", "/api/brightness", Value::Null).1;
    assert_eq!(now["computer"], json!([]));
    assert_eq!(f.request("POST", computer, level(json!(70))).0, 422);
    let apps = f.request("GET", "/api/apps", Value::Null).1;
    assert_eq!(apps, json!({"apps":[]}));
}

#[test]
fn a_film_for_windows_comes_in_pieces_and_leaves_nothing_behind() {
    let mut f = Fixture::new(false);
    let host = f.server.local_addr().unwrap();
    let begin = |f: &mut Fixture, name: &str, size: u64| {
        let body = json!({"name":name,"size":size});
        f.request("POST", "/api/wall/source", body)
    };
    assert_eq!(begin(&mut f, "a.exe", 5).0, 415);
    assert_eq!(begin(&mut f, "a.wmv", 0).0, 400);
    assert_eq!(begin(&mut f, "a.wmv", 2 << 30).0, 413);
    let id = begin(&mut f, "../../a.WMV", 6).1["source"].clone();
    let put = |f: &mut Fixture, at: u64, kind: &str, body: &str| {
        let size = body.len();
        let answer = f.raw(format!(
            "PUT /api/wall/source/{id}/{at} HTTP/1.1\r\nHost: {host}\r\nContent-Type: {kind}\r\nContent-Length: {size}\r\n\r\n{body}"
        ));
        answer.split(' ').nth(1).unwrap().to_owned()
    };
    const BYTES: &str = "application/octet-stream";
    assert_eq!(put(&mut f, 0, "text/plain", "abc"), "415");
    assert_eq!(put(&mut f, 3, BYTES, "abc"), "409");
    assert_eq!(put(&mut f, 0, BYTES, "abc"), "200");
    assert_eq!(put(&mut f, 3, BYTES, "abcd"), "409");
    let state = format!("/api/wall/source/{id}");
    assert_eq!(
        f.request("GET", &state, Value::Null).1["state"],
        "receiving"
    );
    assert_eq!(put(&mut f, 3, BYTES, "abc"), "200");
    wait_until("the conversion", || {
        f.request("GET", &state, Value::Null).1["state"] == "failed"
    });
    assert_eq!(
        f.request("GET", &format!("{state}/film"), Value::Null).0,
        404
    );
    let done = f.request("POST", "/api/wall/source/done", json!({}));
    assert_eq!(done.0, 200);
    let left = std::fs::read_dir(f.path.with_file_name("wall")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn the_page_can_see_what_a_real_key_did_and_the_volume() {
    let hub = PluggableHub::new();
    let plugged = hub.clone();
    let path = new_config_path();
    let services = UserServices {
        hid: Box::new(move || Box::new(plugged.clone())),
        volume: Box::new(|| Some((35, false))),
        ..UserServices::detached(Box::new(MemorySecretStore::new()))
    };
    let mut f = Fixture {
        server: Server::bind_with(0, true, path.clone(), services).unwrap(),
        path,
    };
    let quiet = f.request("GET", "/api/activity", Value::Null).1;
    assert_eq!(quiet["events"], json!([]));
    assert_eq!(quiet["volume"], json!({"percent":35, "muted":false}));

    // Nothing is set, so nothing happens on this computer.
    let press = |device: &str, report: [u8; 3]| {
        let mut hub = hub.hub.lock().unwrap();
        hub.inject_input(device, report.to_vec()).unwrap();
    };
    press("sim-m4315-0", [1, 4, 1]);
    press("sim-m4315-0", [1, 4, 0]);
    for delta in [1, 1, 255] {
        press("sim-m003k-0", [2, 2, delta]);
    }
    let mut events = Value::Null;
    wait_until("both are there", || {
        events = f.request("GET", "/api/activity", Value::Null).1["events"].clone();
        events[0]["value"] == -1 && events[1]["kind"] == "press"
    });
    assert_eq!(events.as_array().unwrap().len(), 2, "one turn, one press");
    assert_eq!(
        (&events[0]["model"], &events[0]["control_index"]),
        (&json!("M003K"), &json!(2))
    );
    assert_eq!(events[0]["text"], "這顆還沒設定");
    assert_eq!(events[1]["control_index"], 4);

    // Virtual mode never looks at this computer.
    let mut f = Fixture::new(false);
    let mut config = f.config();
    config["profiles"][0]["bindings"] = json!([{"model":"M003K","control_index":1,"label":"大聲",
        "action":{"type":"audio","target":"DefaultOutput","op":{"StepPercent":5}}}]);
    f.request("PUT", "/api/config", config);
    let turn = json!({"model":"M003K","control_index":1,"kind":"rotate","value":3});
    f.request("POST", "/api/simulate/event", turn);
    let seen = f.request("GET", "/api/activity", Value::Null).1;
    assert!(seen["volume"].is_null());
    let event = &seen["events"][0];
    assert_eq!(
        (&event["label"], &event["ok"], &event["value"]),
        (&json!("大聲"), &json!(true), &json!(3))
    );
}

#[test]
fn own_pictures_are_kept_checked_and_never_exported() {
    let mut f = Fixture::new(false);
    let square = hub_display_png(72);
    let (status, answer) = f.request("PUT", "/api/pictures", json!({"images":[base64(&square)]}));
    assert_eq!(status, 200, "{answer}");
    let name = answer["images"][0].as_str().unwrap().to_owned();
    let (status, file) = f.request("GET", &format!("/api/pictures/{name}"), Value::Null);
    assert_eq!(
        (status, file["png"].as_str()),
        (200, Some(&*base64(&square)))
    );
    assert_eq!(
        f.request("GET", "/api/pictures/..%2Fprofiles", Value::Null)
            .0,
        404
    );
    let small = json!({"images":[base64(&tiny_png())]});
    assert_eq!(f.request("PUT", "/api/pictures", small).0, 400);

    let mut config = f.config();
    let key = |model: &str, picture: &str| {
        json!([{"model":model,"control_index":0,"label":"x",
            "action":{"type":"media","command":"PlayPause"},"picture":picture}])
    };
    for (model, picture) in [("M4315", "../x"), ("M003K", &*name)] {
        config["profiles"][0]["bindings"] = key(model, picture);
        assert_eq!(f.request("PUT", "/api/config", config.clone()).0, 400);
    }
    config["profiles"][0]["bindings"] = key("M4315", &name);
    assert_eq!(f.request("PUT", "/api/config", config).0, 200);
    let saved = f.config();
    assert_eq!(saved["profiles"][0]["bindings"][0]["picture"], name);
    let export = f.request("GET", "/api/config/export", Value::Null).1;
    assert!(!export.to_string().contains(&name));
    assert!(!export["config"].to_string().contains("picture"));
    let review = f.request("POST", "/api/profiles/import/inspect", saved).1;
    let commit = json!({"review_id":review["review_id"],"decision":"approve_all"});
    let result = f.request("POST", "/api/profiles/import/commit", commit).1;
    let imported = &result["config"]["profiles"][1]["bindings"][0];
    assert!(imported["label"] == "x" && imported.get("picture").is_none());
}

#[test]
fn a_style_is_kept_only_when_it_is_whole_and_figures_stay_at_home() {
    let mut f = Fixture::new(false);
    let sheet = json!({"png": base64(&hub_display_png(240))});
    let put = |f: &mut Fixture, path: &str, body: &Value| f.request("PUT", path, body.clone()).0;
    assert_eq!(put(&mut f, "/api/skins/steel/open", &sheet), 200);
    // Without its look it does not count yet.
    let there = f.request("GET", "/api/skins/steel", Value::Null).1;
    assert_eq!(there, json!({"stamp": null, "sheets": ["open"]}));
    for path in [
        "/api/skins/..%2Fx/open",
        "/api/skins/../open",
        "/api/skins/steel/../../profiles",
        "/api/skins/steel",
    ] {
        assert_ne!(put(&mut f, path, &sheet), 200, "{path}");
    }
    let odd = json!({"png": base64(&hub_display_png(100))});
    assert_eq!(put(&mut f, "/api/skins/steel/gauge", &odd), 400);
    assert_eq!(put(&mut f, "/api/skins/steel/look", &json!({})), 400);
    assert_ne!(
        f.request("GET", "/api/dial-words/nonsense", Value::Null).0,
        200
    );

    // Somebody's own picture for a service has to be there, and its name goes nowhere.
    let square = json!({"images": [base64(&hub_display_png(72))]});
    let answer = f.request("PUT", "/api/pictures", square).1;
    let name = answer["images"][0].as_str().unwrap().to_owned();
    let mut config = f.config();
    for wrong in [
        json!({"claude": "../x"}),
        json!({"somebody": "none"}),
        json!({"claude": ""}),
    ] {
        config["ai_figures"] = wrong;
        assert_eq!(f.request("PUT", "/api/config", config.clone()).0, 400);
    }
    config["ai_figures"] = json!({"claude": name, "codex": "none"});
    assert_eq!(f.request("PUT", "/api/config", config).0, 200);
    let export = f.request("GET", "/api/config/export", Value::Null).1;
    assert!(!export.to_string().contains(&name));
}

/// A plain square PNG.
fn hub_display_png(side: u32) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, side, side);
    encoder.set_color(png::ColorType::Grayscale);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![99; (side * side) as usize])
        .unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn native_display_is_redrawn_completely_after_the_device_was_unplugged() {
    let hub = PluggableHub::new();
    let path = new_config_path();
    let mut f = native_with(&hub, &path);
    wait_until("the usual pictures", || panel_state(&mut f) == "sent");
    let body = apply_body("sim-m4315-0", "M4315", 3, &tiny_png());
    let mut apply = || f.request("POST", "/api/display/apply", body.clone());
    let (status, first) = apply();
    assert_eq!(
        (status, &first["status"]),
        (200, &json!("synced")),
        "{first}"
    );
    // Nobody knows whether the picture is really there.
    assert_eq!(first["verified"], false);
    let message = first["message"].as_str().unwrap();
    assert!(message.contains("請看裝置") && !message.contains("已顯示"));
    let sent = hub.pictures();
    assert_eq!(apply().1["status"], "skipped_unchanged");
    assert_eq!(hub.pictures(), sent);

    // It stays on that key when the panel comes back.
    hub.connected.store(false, Ordering::SeqCst);
    assert_eq!(apply().0, 404);
    hub.connected.store(true, Ordering::SeqCst);
    wait_until("everything is there again", || hub.pictures() == sent + 15);
    assert_eq!(apply().1["status"], "skipped_unchanged");
}

/// The real transport on simulated modules, through the HTTP service.
#[cfg(windows)]
#[test]
fn modules_come_and_go_and_their_screens_are_given_back() {
    use hub_cmh::{CmhTransport, ModuleKind, Options, Simulator};
    let bus = Simulator::new();
    let options = Options {
        take_control: true,
        raw_reports: false,
    };
    let hub = CmhTransport::simulated(bus.clone(), || false, options).unwrap();
    let path = new_config_path();
    let services = UserServices {
        hid: Box::new(move || Box::new(hub.clone())),
        ..UserServices::detached(Box::new(MemorySecretStore::new()))
    };
    let mut f = Fixture {
        server: Server::bind_with(0, true, path.clone(), services).unwrap(),
        path,
    };
    let connected = |f: &mut Fixture, wanted: &[&str]| {
        let started = std::time::Instant::now();
        loop {
            let (status, list) = f.request("GET", "/api/devices", Value::Null);
            assert_eq!(status, 200);
            let modules = list["modules"].as_array().unwrap();
            let there = modules.iter().filter(|m| m["connected"] == true);
            if there
                .map(|m| m["model"].as_str().unwrap())
                .eq(wanted.iter().copied())
            {
                return list;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(10),
                "{list}"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    connected(&mut f, &[]);
    let dial = bus.plug(ModuleKind::DialDisplay, "PRIVATE-1");
    connected(&mut f, &["M131E"]);
    let keys = bus.plug(ModuleKind::Keys15, "PRIVATE-2");
    let list = connected(&mut f, &["M4315", "M131E"]);
    assert!(!list.to_string().contains("PRIVATE"));

    let usual = || keys.pictures().len();
    wait_until("the usual pictures", || usual() == 15);
    wait_until("one on the dial", || dial.pictures().len() == 1);
    for (module, model, slot) in [(&keys, "M4315", 14), (&dial, "M131E", 0)] {
        let before = module.pictures().len();
        let devices = list["devices"].as_array().unwrap();
        let device = devices.iter().find(|d| d["model"] == model).unwrap();
        assert!(device["placement"].is_null());
        let id = device["logical_id"].as_str().unwrap();
        let body = apply_body(id, model, slot, &tiny_png());
        let (status, result) = f.request("POST", "/api/display/apply", body);
        assert_eq!(status, 200, "{result}");
        // The SDK takes nothing but a baseline JPEG in the size of the screen.
        let pictures = module.pictures();
        assert_eq!(pictures.len(), before + 1);
        assert_eq!(pictures[before].0, slot);
        let reports = pictures[before].1.len().div_ceil(312);
        assert_eq!(result["chunks_sent"], reports);
    }

    bus.unplug("PRIVATE-1");
    connected(&mut f, &["M4315"]);
    assert!(keys.in_software_mode());
    f.server.shutdown();
    assert!(!keys.in_software_mode());
}

fn plugin_manifest() -> Value {
    json!({"id":"org.example.demo", "name":"Demo", "version":"1.0.0", "api_version":1,
        "permissions":["network", "launch_process"], "safety_level":"high",
        "actions":[{"id":"org.example.demo.run", "name":"Run"}]})
}

#[test]
fn plugin_inspection_reports_permissions_and_only_known_fields() {
    let mut f = Fixture::new(false);
    let before = f.config();
    let (status, report) = f.request("POST", "/api/plugins/inspect", plugin_manifest());
    assert_eq!(status, 200, "{report}");
    assert_eq!(
        report,
        json!({"name":"Demo", "version":"1.0.0", "action_count":1,
            "permissions":["network", "launch_process"], "high_risk":true,
            "requires_user_approval":true})
    );
    let mut harmless = plugin_manifest();
    harmless["permissions"] = json!([]);
    harmless["safety_level"] = json!("low");
    harmless["name"] = json!(concat!(
        "<img src=x> \u{202e}C:\\",
        "Users\\",
        "somebody\\demo"
    ));
    let (status, report) = f.request("POST", "/api/plugins/inspect", harmless);
    assert_eq!(status, 200, "{report}");
    assert_eq!(report["high_risk"], false);
    assert_eq!(report["requires_user_approval"], true);
    let name = report["name"].as_str().unwrap();
    assert!(name.starts_with("<img src=x> C:"), "{name}");
    assert!(!name.contains("somebody"));
    // Reading a manifest leaves nothing behind.
    assert_eq!(f.config(), before);
    assert!(!f.path.exists());
}

#[test]
fn plugin_inspection_blocks_path_traversal_and_forged_manifests() {
    let mut f = Fixture::new(false);
    let with = |field: &str, value: Value| {
        let mut body = plugin_manifest();
        body[field] = value;
        body
    };
    let mut bodies: Vec<_> = [
        "../../private",
        "org..private",
        "..\\private",
        "/etc/private",
        "org.%2e%2e.private",
    ]
    .iter()
    .flat_map(|id| {
        [
            with("id", json!(id)),
            with("actions", json!([{"id":id, "name":"Run"}])),
        ]
    })
    .collect();
    for body in &bodies {
        let (status, error) = f.request("POST", "/api/plugins/inspect", body.clone());
        assert_eq!(status, 400);
        assert!(error["error"].as_str().unwrap().contains("已攔截"));
    }
    bodies.extend([
        with("approved", json!(true)),
        with("download_url", json!("https://example.com/private")),
        with("permissions", json!(["private"])),
        with("permissions", json!(["network", "network"])),
        with("safety_level", json!("low")),
        with("api_version", json!(2)),
        with("actions", json!([])),
        json!([]),
    ]);
    for body in bodies {
        let (status, error) = f.request("POST", "/api/plugins/inspect", body);
        assert_eq!(status, 400, "{error}");
        assert_eq!(error.as_object().unwrap().len(), 1);
        assert!(!error.to_string().contains("private"));
    }
}

#[test]
fn gif_preview_reports_animation_frames() {
    let mut f = Fixture::new(false);
    let mut gif = b"GIF89a\x01\0\x01\0\x80\0\0\xff\0\0\0\0\0".to_vec();
    for _ in 0..2 {
        gif.extend_from_slice(
            b"\x21\xf9\x04\0\x0a\0\0\0\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0",
        );
    }
    gif.push(0x3b);
    let (status, image) = f.request(
        "POST",
        "/api/display/preview",
        json!({"data_base64":base64(&gif),"width":2,"height":2}),
    );
    assert_eq!(status, 200, "{image}");
    assert_eq!(image["frame_count"], 2);
    assert_eq!(image["rgba_base64"], base64(&[255u8, 0, 0, 255].repeat(4)));
}

#[test]
fn obs_actions_round_trip_and_simulate_without_obs() {
    use hub_integrations::{IntegrationAction, ObsAction};
    let mut f = Fixture::new(false);
    for obs in [
        ObsAction::SetProgramScene {
            scene: "直播場景".into(),
        },
        ObsAction::StartStream,
        ObsAction::StopStream,
        ObsAction::StartRecord,
        ObsAction::StopRecord,
        ObsAction::SaveReplayBuffer,
        ObsAction::ToggleInputMute {
            input: "麥克風".into(),
        },
    ] {
        let action = IntegrationAction::Obs(obs).to_action_kind().unwrap();
        let mut config = f.config();
        config["profiles"][0]["bindings"] =
            json!([{"model":"M4315","control_index":0,"label":"OBS","action":action}]);
        let (status, saved) = f.request("PUT", "/api/config", config);
        assert_eq!(status, 200);
        assert_eq!(saved["profiles"][0]["bindings"][0]["action"], json!(action));
        let (status, event) = f.request(
            "POST",
            "/api/simulate/event",
            json!({"model":"M4315","control_index":0}),
        );
        assert_eq!(status, 200);
        assert_eq!(event["outcomes"][0]["summary"], "已模擬派送 OBS 動作");
    }
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"][0]["action"]["action"] = json!("not_obs_action");
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 400);
    let mut cfg = f.config();
    let action = cfg["profiles"][0]["bindings"][0]["action"].clone();
    cfg["profiles"][0]["bindings"][0]["action"] =
        json!({"name":"OBS sequence","steps":[{"action":action}],"awaiting_import_consent":false});
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    let (status, event) = f.request(
        "POST",
        "/api/simulate/event",
        json!({"model":"M4315","control_index":0}),
    );
    assert_eq!(status, 200);
    assert!(event["steps"][0]["summary"]
        .as_str()
        .unwrap()
        .contains("OBS"));
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"][0]["action"]["steps"][0]["action"]["payload"] =
        json!({"input":""});
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 400);
    let cfg = f.config();
    assert_eq!(f.request("POST", "/api/config/import", cfg).0, 200);
    assert_eq!(
        f.request(
            "POST",
            "/api/simulate/event",
            json!({"model":"M4315","control_index":0})
        )
        .0,
        422
    );
}

#[test]
fn health_devices_and_embedded_app_are_available() {
    let mut f = Fixture::new(false);
    let (status, health) = f.request("GET", "/api/health", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(health["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(health["mode"], "virtual");
    assert_eq!(health["foreground_watcher_active"], false);
    assert!(health["official_software"]["official_running"].is_boolean());
    assert_eq!(health["active_profile_id"], "default");
    let (status, devices) = f.request("GET", "/api/devices", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(devices["devices"].as_array().unwrap().len(), 6);
    for path in [
        "/",
        "/app.js",
        "/app.css",
        "/deck.js",
        "/model.js",
        "/icons.js",
        "/notice.txt",
    ] {
        let response = f.raw(format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\n\r\n",
            f.server.local_addr().unwrap()
        ));
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(response.contains("Content-Security-Policy:"));
    }
    // The report test below holds what the page says about the report.
    let page = f.raw(format!(
        "GET / HTTP/1.1\r\nHost: {}\r\n\r\n",
        f.server.local_addr().unwrap()
    ));
    assert!(page.contains("開機自動啟動") && page.contains("下載去敏診斷報告"));
    assert!(page.contains("已自動移除所有個人路徑、密碼與硬體序號，可安心回報問題"));
}

/// Everything the console asks for has to be built into the program.
#[test]
fn every_file_of_the_console_is_served_with_its_type_and_licence() {
    let mut f = Fixture::new(false);
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let mut paths = vec!["notice.txt".to_owned()];
    for entry in std::fs::read_dir(&app).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let relative = path.strip_prefix(&app).unwrap().to_str().unwrap();
            paths.push(relative.replace('\\', "/"));
        }
    }
    assert!(paths.len() > 12, "{paths:?}");
    for path in paths {
        let response = f.raw_bytes(format!(
            "GET /{path} HTTP/1.1\r\nHost: {}\r\n\r\n",
            f.server.local_addr().unwrap()
        ));
        let end = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8(response[..end].to_vec()).unwrap();
        let kind = match path.rsplit('.').next().unwrap() {
            "html" => "text/html",
            "css" => "text/css",
            "js" => "text/javascript",
            "json" => "application/json",
            "svg" => "image/svg+xml",
            _ => "text/plain",
        };
        assert!(head.starts_with("HTTP/1.1 200"), "{path}: {head}");
        assert!(head.contains(&format!("Content-Type: {kind}")), "{path}");
        assert!(head.contains("default-src 'self'"), "{path}");
        if path == "device-spec.json" {
            assert_eq!(
                &response[end + 4..],
                hub_modules::device_spec::JSON.as_bytes()
            );
        }
    }
    let notice = include_str!("../../../THIRD_PARTY_NOTICES.md");
    for part in [
        "HubDeck",
        "cmh-sdk",
        "original work of this project",
        "MIT License",
    ] {
        assert!(notice.contains(part), "{part}");
    }
}

#[test]
fn config_is_saved_atomically_reloaded_and_hot_applied() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":0,"label":"Test chord","action":{"type":"hotkey","keys":["Ctrl","M"]}}]);
    let (status, saved) = f.request("PUT", "/api/config", cfg.clone());
    assert_eq!(status, 200);
    assert_eq!(saved["revision"], 2);
    assert_eq!(
        serde_json::from_str::<Value>(&std::fs::read_to_string(&f.path).unwrap()).unwrap(),
        saved
    );
    assert_eq!(f.config(), saved);
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 409);
    let (status, event) = f.request(
        "POST",
        "/api/simulate/event",
        json!({"model":"M4315","control_index":0}),
    );
    assert_eq!(status, 200);
    assert_eq!(event["outcomes"][0]["executed"], true);
    assert_eq!(event["held_keys_released"], true);
    assert_eq!(event["released_key_count"], 2);
    let (status, saved2) = f.request("PUT", "/api/config", saved);
    assert_eq!(status, 200);
    assert_eq!(saved2["revision"], 3);
    assert!(f.path.with_extension("prev.json").exists());
    assert!(!f.path.with_file_name(".profiles.json.tmp").exists());
    let restarted = Server::bind_with_secret_store(
        0,
        false,
        f.path.clone(),
        Box::new(MemorySecretStore::new()),
    )
    .unwrap();
    drop(restarted);
    assert_eq!(
        AtomicProfileStore::new(&f.path)
            .load_or_recover()
            .unwrap()
            .revision,
        3
    );
    std::fs::write(&f.path, "{broken").unwrap();
    assert_eq!(
        AtomicProfileStore::new(&f.path)
            .load_or_recover()
            .unwrap()
            .revision,
        2
    );
}

#[test]
fn preview_blocks_actions_survives_hot_reload_and_active_resumes() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"] = json!([{"model":"M003K","control_index":1,"label":"Volume","action":{"type":"audio","target":"DefaultOutput","op":{"StepPercent":5}}}]);
    assert_eq!(
        f.request("POST", "/api/mode", json!({"mode":"editing_preview"}))
            .0,
        200
    );
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    let event = json!({"model":"M003K","control_index":1,"kind":"rotate","value":1});
    let (_, preview) = f.request("POST", "/api/simulate/event", event.clone());
    assert_eq!(preview["preview"], true);
    assert_eq!(preview["outcomes"], json!([]));
    assert_eq!(
        f.request("POST", "/api/mode", json!({"mode":"active"})).0,
        200
    );
    let (_, active) = f.request("POST", "/api/simulate/event", event);
    assert_eq!(active["outcomes"][0]["executed"], true);
    assert_eq!(
        f.request("POST", "/api/mode", json!({"mode":"unknown"})).0,
        400
    );
}

#[test]
fn all_control_families_decode_and_dispatch_and_reject_invalid_events() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    let models = [
        ("M4315", "press", 1),
        ("M003K", "rotate", -1),
        ("M032LE", "rotate", 1),
        ("M131E", "press", 1),
        ("M005S", "move", 72),
    ];
    cfg["profiles"][0]["bindings"] = Value::Array(models.iter().map(|(model,_,_)| json!({"model":model,"control_index":0,"label":"Test","action":{"type":"media","command":"PlayPause"}})).collect());
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    for (model, kind, value) in models {
        let (status, result) = f.request(
            "POST",
            "/api/simulate/event",
            json!({"model":model,"control_index":0,"kind":kind,"value":value}),
        );
        assert_eq!(status, 200);
        assert_eq!(result["outcomes"][0]["executed"], true);
        assert_eq!(result["held_keys_released"], true);
    }
    for bad in [
        json!({"model":"M4315","control_index":15}),
        json!({"model":"M0064","control_index":0}),
        json!({"model":"M005S","control_index":0,"kind":"move","value":101}),
        json!({"model":"M003K","control_index":0,"kind":"rotate","value":256}),
    ] {
        assert_eq!(f.request("POST", "/api/simulate/event", bad).0, 400);
    }
}

#[test]
fn switch_profile_and_consent_failures_use_real_dispatcher() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":0,"label":"Next page","action":{"type":"switch_profile","profile_id":"other"}}]);
    cfg["profiles"].as_array_mut().unwrap().push(json!({"id":"other","name":"Other","bindings":[{"model":"M4315","control_index":0,"label":"Imported","awaiting_import_consent":true,"action":{"type":"hotkey","keys":["Ctrl","M"]}}]}));
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    let event = json!({"model":"M4315","control_index":0});
    let (_, result) = f.request("POST", "/api/simulate/event", event.clone());
    assert_eq!(result["active_profile_id"], "other");
    assert_eq!(f.config()["active_profile_id"], "other");
    assert_eq!(f.request("POST", "/api/simulate/event", event).0, 422);
}

#[test]
fn export_uses_verified_clean_and_does_not_mutate_config() {
    let mut f = Fixture::new(false);
    let mut cfg = AppConfig::default_starter();
    cfg.profiles[0].bindings.push(hub_flow::Binding {
        model: hub_hal::ModuleModel::M4315,
        control_index: 0,
        label: "password=community-example".into(),
        action: hub_actions::ActionKind::LaunchApp {
            program: "example-app".into(),
            args: vec![],
        }
        .into(),
        awaiting_import_consent: false,
        picture: None,
        active_picture: None,
        mode: 0,
        hide_name: false,
        style: None,
        gesture: None,
        moved_picture: None,
    });
    assert_eq!(f.request("PUT", "/api/config", json!(cfg)).0, 200);
    let (_, exported) = f.request("GET", "/api/config/export", Value::Null);
    assert_eq!(
        exported["config"]["profiles"][0]["bindings"][0]["awaiting_import_consent"],
        true
    );
    assert!(exported["cleaned_count"].as_u64().unwrap() > 0);
    assert!(!exported.to_string().contains("community-example"));
    assert!(f.config().to_string().contains("community-example"));
    assert_eq!(
        f.config()["profiles"][0]["bindings"][0]["awaiting_import_consent"],
        false
    );
}

#[test]
fn invalid_config_and_write_failure_preserve_running_configuration() {
    let mut f = Fixture::new(false);
    let cfg = f.config();
    let mut invalid = cfg.clone();
    invalid["active_profile_id"] = json!("missing");
    assert_eq!(f.request("PUT", "/api/config", invalid).0, 400);
    assert_eq!(f.config(), cfg);
    std::fs::create_dir_all(&f.path).unwrap();
    assert_eq!(f.request("PUT", "/api/config", cfg.clone()).0, 500);
    assert_eq!(f.config(), cfg);
}

#[test]
fn origin_host_and_http_bounds_are_enforced() {
    let mut f = Fixture::new(false);
    let host = f.server.local_addr().unwrap().to_string();
    for origin in [
        "https://evil.example",
        "null",
        "http://localhost.evil.example",
        "http://127.0.0.1@evil.example",
        "http://localhost:3000/path",
        "http://localhost:3000",
        "http://127.0.0.1",
    ] {
        assert!(f
            .raw(format!(
                "GET /api/config HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\r\n"
            ))
            .starts_with("HTTP/1.1 403"));
    }
    assert!(f
        .raw("GET /api/config HTTP/1.1\r\nHost: evil.example\r\n\r\n".into())
        .starts_with("HTTP/1.1 403"));
    let cors = f.raw(format!(
        "OPTIONS /api/config HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n\r\n"
    ));
    assert!(cors.starts_with("HTTP/1.1 204"));
    assert!(cors.contains(&format!("Access-Control-Allow-Origin: http://{host}\r\n")));
    assert!(f
        .raw(format!(
            "PUT /api/config HTTP/1.1\r\nHost: {host}\r\nContent-Length: 262145\r\n\r\n"
        ))
        .starts_with("HTTP/1.1 413"));
    assert!(f.raw(format!("GET /api/config HTTP/1.1\r\nHost: {host}\r\nContent-Length: 0\r\nContent-Length: 0\r\n\r\n")).starts_with("HTTP/1.1 400"));
    assert!(f.raw(format!("PUT /api/config HTTP/1.1\r\nHost: {host}\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\n{{}}")).starts_with("HTTP/1.1 415"));
    assert!(f
        .raw(format!(
            "GET /api/config HTTP/1.1\r\nHost: {host}\r\nTransfer-Encoding: chunked\r\n\r\n"
        ))
        .starts_with("HTTP/1.1 400"));
}

#[test]
fn native_mode_supports_health_and_discovery_but_never_simulates() {
    let mut f = Fixture::new(true);
    assert_eq!(
        f.request("GET", "/api/health", Value::Null).1["mode"],
        "native"
    );
    let (status, result) = f.request("GET", "/api/devices", Value::Null);
    assert_eq!(status, 200);
    // No module is a normal state, and tests must not see those of this computer.
    assert_eq!(result["devices"], json!([]));
    let modules = result["modules"].as_array().unwrap();
    assert_eq!(modules.len(), 6);
    assert!(modules.iter().all(|m| m["connected"] == false));
    let body = apply_body("hid-m4315-00000000", "M4315", 0, &tiny_png());
    assert_eq!(f.request("POST", "/api/display/apply", body).0, 404);
    assert_eq!(
        f.request(
            "POST",
            "/api/simulate/event",
            json!({"model":"M4315","control_index":0})
        )
        .0,
        409
    );
}

#[test]
fn multi_action_api_reports_each_step_and_switches_inside_sequence() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":0,"label":"Sequence","action":{"name":"Sequence","steps":[{"action":{"type":"hotkey","keys":["Ctrl","M"]}},{"delay_ms":1},{"action":{"type":"switch_profile","profile_id":"stream"}},{"action":{"type":"media","command":"PlayPause"}}]}}]);
    cfg["profiles"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"stream","name":"Stream","match_process":"obs64.exe","bindings":[]}));
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    let (status, result) = f.request(
        "POST",
        "/api/simulate/event",
        json!({"model":"M4315","control_index":0}),
    );
    assert_eq!(status, 200);
    assert_eq!(result["active_profile_id"], "stream");
    assert_eq!(result["outcomes"][0]["executed"], true);
    assert_eq!(result["steps"].as_array().unwrap().len(), 4);
    for (index, step) in result["steps"].as_array().unwrap().iter().enumerate() {
        assert_eq!(step["index"], index);
        assert_eq!(step["executed"], true);
    }
    assert_eq!(result["released_key_count"], 2);
    assert_eq!(f.config()["active_profile_id"], "stream");
}

#[test]
fn foreground_api_returns_to_manual_fallback_and_rejects_bad_requests() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    cfg["profiles"].as_array_mut().unwrap().extend([
        json!({"id":"stream","name":"Stream","match_process":"obs64.exe","bindings":[]}),
        json!({"id":"manual","name":"Manual","bindings":[]}),
    ]);
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    let (status, active) = f.request(
        "POST",
        "/api/simulate/foreground",
        json!({"process_name":"OBS64.EXE"}),
    );
    assert_eq!(status, 200);
    assert_eq!(active["active_profile_id"], "stream");
    let (_, result) = f.request(
        "POST",
        "/api/simulate/foreground",
        json!({"process_name":"other.exe"}),
    );
    assert_eq!(result["active_profile_id"], "default");
    f.request(
        "POST",
        "/api/simulate/foreground",
        json!({"process_name":"obs64.exe"}),
    );
    let mut cfg = f.config();
    cfg["active_profile_id"] = json!("manual");
    assert_eq!(f.request("PUT", "/api/config", cfg).0, 200);
    assert_eq!(
        f.request(
            "POST",
            "/api/simulate/foreground",
            json!({"process_name":null})
        )
        .1["active_profile_id"],
        "manual"
    );
    // A literal JSON null is accepted too (Fixture::request normally omits null).
    let raw = f.raw(format!("POST /api/simulate/foreground HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: 4\r\n\r\nnull", f.server.local_addr().unwrap()));
    assert!(raw.starts_with("HTTP/1.1 200"));
    for bad in [
        json!({}),
        json!({"process_name":42}),
        json!([]),
        json!("obs64.exe"),
    ] {
        assert_eq!(f.request("POST", "/api/simulate/foreground", bad).0, 400);
    }
    let mut native = Fixture::new(true);
    assert_eq!(
        native
            .request(
                "POST",
                "/api/simulate/foreground",
                json!({"process_name":null})
            )
            .0,
        409
    );
}

#[test]
fn sequence_import_consent_preview_and_invalid_limits_are_enforced() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":0,"label":"Imported","awaiting_import_consent":false,"action":{"name":"Imported","awaiting_import_consent":false,"steps":[{"action":{"type":"media","command":"PlayPause"}},{"action":{"type":"launch_app","program":"example-app"}}]}}]);
    let (status, imported) = f.request("POST", "/api/config/import", cfg);
    assert_eq!(status, 200);
    assert_eq!(
        imported["profiles"][0]["bindings"][0]["awaiting_import_consent"],
        true
    );
    let event = json!({"model":"M4315","control_index":0});
    assert_eq!(
        f.request("POST", "/api/simulate/event", event.clone()).0,
        422
    );
    f.request("POST", "/api/mode", json!({"mode":"editing_preview"}));
    assert_eq!(
        f.request("POST", "/api/simulate/event", event.clone()).1["steps"],
        json!([])
    );
    let mut allowed = f.config();
    allowed["profiles"][0]["bindings"][0]["awaiting_import_consent"] = json!(false);
    allowed["profiles"][0]["bindings"][0]["action"]["awaiting_import_consent"] = json!(false);
    let (_, saved) = f.request("PUT", "/api/config", allowed);
    f.request("POST", "/api/mode", json!({"mode":"active"}));
    assert_eq!(
        f.request("POST", "/api/simulate/event", event).1["steps"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let mut bad = saved.clone();
    bad["profiles"][0]["bindings"][0]["action"]["steps"] = json!([{"delay_ms":60001}]);
    assert_eq!(f.request("PUT", "/api/config", bad).0, 400);
    assert_eq!(f.config(), saved);
}

#[test]
fn serve_mode_options_validate_native_and_virtual_flags() {
    use hub_daemon::server::ServeOptions;
    let args = |values: &[&str]| values.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>();
    assert!(!ServeOptions::parse(&[]).unwrap().native);
    let options = ServeOptions::parse(&args(&[
        "--tray",
        "--mode",
        "native",
        "--port",
        "0",
        "--config",
        "test.json",
    ]))
    .unwrap();
    assert!(options.native);
    assert!(options.tray);
    assert!(!options.allow_multiple_instances);
    let several = ServeOptions::parse(&args(&["--allow-multiple-instances", "--port", "0"]));
    assert!(several.unwrap().allow_multiple_instances);
    assert!(!ServeOptions::parse(&[]).unwrap().tray);
    assert!(
        ServeOptions::parse(&args(&["--mode", "virtual", "--tray"]))
            .unwrap()
            .tray
    );
    assert_eq!(options.port, 0);
    assert_eq!(options.path, PathBuf::from("test.json"));
    assert!(
        !ServeOptions::parse(&args(&["--mode", "virtual"]))
            .unwrap()
            .native
    );
    for values in [
        vec!["--mode"],
        vec!["--mode", "invalid"],
        vec!["--port", "invalid"],
        vec!["--unknown", "x"],
    ] {
        assert!(ServeOptions::parse(&args(&values)).is_err());
    }
}

#[test]
fn native_watcher_health_and_shutdown_are_platform_aware_and_idempotent() {
    let mut f = Fixture::new(true);
    let health = f.request("GET", "/api/health", Value::Null).1;
    assert_eq!(health["foreground_watcher_active"], cfg!(windows));
    assert_eq!(health["native_input_available"], true);
    assert_eq!(health["tray_active"], false);
    f.server.shutdown();
    assert!(!f.server.foreground_watcher_active());
    assert_eq!(
        f.request("GET", "/api/health", Value::Null).1["native_input_available"],
        false
    );
    assert_eq!(
        f.request("GET", "/api/health", Value::Null).1["foreground_watcher_active"],
        false
    );
    f.server.shutdown();
}

#[test]
fn idle_native_server_stops_and_joins_watcher_gracefully() {
    use std::sync::{atomic::AtomicBool, mpsc, Arc};
    use std::time::Duration;
    let mut f = Fixture::new(true);
    let address = f.server.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let requested = Arc::clone(&stop);
    let (send, receive) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        f.server.serve_until(&requested).unwrap();
        assert!(!f.server.foreground_watcher_active());
        send.send(()).unwrap();
    });
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET /api/health HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    stop.store(true, Ordering::Release);
    receive.recv_timeout(Duration::from_secs(5)).unwrap();
    worker.join().unwrap();
}

/// Reads one answer from a connection that stays open.
fn read_answer(stream: &mut TcpStream) -> (String, Vec<u8>) {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let size = head.split_once("Content-Length: ").unwrap().1;
    let mut body = vec![0; size.split("\r\n").next().unwrap().parse().unwrap()];
    stream.read_exact(&mut body).unwrap();
    (head, body)
}

#[test]
fn one_connection_takes_many_requests_and_a_silent_one_holds_up_nobody() {
    use std::sync::{atomic::AtomicBool, Arc};
    use std::time::{Duration, Instant};
    let mut f = Fixture::new(false);
    let address = f.server.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let requested = Arc::clone(&stop);
    let worker = std::thread::spawn(move || f.server.serve_until(&requested).unwrap());
    let connect = || {
        let stream = TcpStream::connect(address).unwrap();
        let limit = Some(Duration::from_secs(5));
        stream.set_read_timeout(limit).unwrap();
        stream
    };
    // Browsers open connections before they have anything to say.
    let _silent = [connect(), connect(), connect()];
    let mut stream = connect();
    let begun = Instant::now();
    for _ in 0..20 {
        write!(
            stream,
            "GET /api/health HTTP/1.1\r\nHost: {address}\r\n\r\n"
        )
        .unwrap();
        let (head, body) = read_answer(&mut stream);
        assert!(head.starts_with("HTTP/1.1 200") && head.contains("Connection: keep-alive"));
        assert!(serde_json::from_slice::<Value>(&body).is_ok());
    }
    assert!(begun.elapsed() < Duration::from_secs(2));

    // What is too big is refused with an answer, not with a broken connection.
    let size = 1_000_000;
    write!(stream, "POST /api/wall/tiles HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {size}\r\n\r\n").unwrap();
    stream.write_all(&vec![b'x'; size]).unwrap();
    let (head, _) = read_answer(&mut stream);
    assert!(head.starts_with("HTTP/1.1 413") && head.contains("Connection: close"));
    assert_eq!(stream.read(&mut [0]).unwrap(), 0);
    stop.store(true, Ordering::Release);
    worker.join().unwrap();
}

#[test]
fn tray_shutdown_request_stops_native_server_without_external_stop() {
    use std::sync::{atomic::AtomicBool, mpsc};
    use std::time::Duration;
    let mut f = Fixture::new(true);
    let address = f.server.local_addr().unwrap();
    let (send, receive) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        f.server.serve_until(&AtomicBool::new(false)).unwrap();
        assert!(!f.server.foreground_watcher_active());
        drop(f);
        send.send(()).unwrap();
    });
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let body = json!({"command":"shutdown"}).to_string();
    write!(stream, "POST /api/tray/command HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    let state: Value = serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(state["summary"]["paused"], true);
    assert_eq!(state["summary"]["is_shutting_down"], true);
    assert_eq!(state["held_keys_released"], true);
    receive.recv_timeout(Duration::from_secs(5)).unwrap();
    worker.join().unwrap();
    assert!(TcpStream::connect(address).is_err());
}

#[cfg(not(windows))]
#[test]
fn headless_platform_rejects_native_tray_safely() {
    let mut f = Fixture::new(false);
    assert_eq!(
        f.server.enable_tray().unwrap_err().kind(),
        std::io::ErrorKind::Unsupported
    );
    let health = f.request("GET", "/api/health", Value::Null).1;
    assert_eq!(health["tray_active"], false);
    assert_eq!(health["native_input_available"], false);
}

fn community_profile() -> Value {
    json!({"schema_version":1, "profiles":[{"id":"default", "name":"Default", "bindings":[
        {"model":"M4315","control_index":0,"label":"播放音樂","awaiting_import_consent":false,"action":{"type":"media","command":"PlayPause"}},
        {"model":"M4315","control_index":1,"label":"開程式","awaiting_import_consent":false,"action":{"type":"launch_app","program":"example-app"}},
        {"model":"M4315","control_index":2,"label":"錄影","awaiting_import_consent":false,"action":{"name":"播放音樂","awaiting_import_consent":false,"steps":[{"action":{"type":"external_plugin","plugin_id":"obs","action":"start_record","payload":{}}}]}}
    ]}]})
}

#[test]
fn import_inspection_ignores_forged_consent_and_safe_only_keeps_original_pages() {
    let mut f = Fixture::new(false);
    let original = f.config();
    let (status, review) = f.request("POST", "/api/profiles/import/inspect", community_profile());
    assert_eq!(status, 200);
    assert_eq!(review["report"]["safe_everyday_count"], 1);
    assert_eq!(
        review["report"]["requires_consent_items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(review["summary"].as_str().unwrap().contains("需要您同意"));
    assert_eq!(f.config(), original);
    assert!(!f.path.exists());
    assert_eq!(
        f.request(
            "POST",
            "/api/profiles/import/commit",
            json!({"review_id":"forged", "decision":"approve_all"})
        )
        .0,
        409
    );
    assert_eq!(f.request("POST", "/api/profiles/import/commit", json!({"review_id":review["review_id"], "decision":"approve_all", "config":community_profile()})).0, 400);
    assert_eq!(f.request("POST", "/api/profiles/import/commit", json!({"review_id":review["review_id"], "decision":"approve_all", "conflict_policy":"replace_existing"})).0, 400);
    let (status, result) = f.request(
        "POST",
        "/api/profiles/import/commit",
        json!({"review_id":review["review_id"], "decision":"safe_only"}),
    );
    assert_eq!(status, 200);
    assert_eq!(result["skipped_count"], 2);
    assert_eq!(result["config"]["profiles"][0], original["profiles"][0]);
    assert_eq!(
        result["config"]["profiles"][1]["bindings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        result["config"]["active_profile_id"],
        original["active_profile_id"]
    );
    assert_eq!(result["profiles"][0]["result"], "added_under_new_name");
    assert_eq!(
        f.request(
            "POST",
            "/api/profiles/import/commit",
            json!({"review_id":review["review_id"], "decision":"approve_all"})
        )
        .0,
        409
    );
    assert_eq!(f.config(), result["config"]);
    assert_eq!(
        json!(AtomicProfileStore::new(&f.path).load_or_recover().unwrap()),
        result["config"]
    );
    assert!(!f.path.with_file_name(".profiles.json.tmp").exists());
}

#[test]
fn approved_import_renames_conflicts_and_hot_reloads_real_dispatcher() {
    let mut f = Fixture::new(false);
    let original = f.config();
    let (_, review) = f.request("POST", "/api/profiles/import/inspect", community_profile());
    let (status, result) = f.request(
        "POST",
        "/api/profiles/import/commit",
        json!({"review_id":review["review_id"], "decision":"approve_all"}),
    );
    assert_eq!(status, 200);
    assert_eq!(result["config"]["profiles"][0], original["profiles"][0]);
    assert_eq!(result["config"]["profiles"][1]["id"], "default-imported");
    assert_eq!(result["config"]["profiles"][1]["name"], "Default (匯入)");
    assert_eq!(
        result["config"]["profiles"][1]["bindings"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(result["skipped_count"], 0);
    assert_eq!(
        f.request(
            "POST",
            "/api/tray/command",
            json!({"command":"select_profile", "id":"default-imported"})
        )
        .0,
        200
    );
    let (status, event) = f.request(
        "POST",
        "/api/simulate/event",
        json!({"model":"M4315","control_index":2}),
    );
    assert_eq!(status, 200);
    assert_eq!(event["steps"][0]["executed"], true);
}

#[test]
fn selected_import_rejects_unknown_ids_and_uses_only_the_reviewed_snapshot() {
    let mut f = Fixture::new(false);
    let (_, review) = f.request("POST", "/api/profiles/import/inspect", community_profile());
    assert_eq!(
        f.request(
            "POST",
            "/api/profiles/import/commit",
            json!({"review_id":review["review_id"], "decision":"selected_ids", "selected_ids":[99]})
        )
        .0,
        400
    );
    assert!(!f.path.exists());
    let (_, review) = f.request("POST", "/api/profiles/import/inspect", community_profile());
    let mut own = f.config();
    own["profiles"][0]["name"] = json!("我剛改的名稱");
    assert_eq!(f.request("PUT", "/api/config", own.clone()).0, 200);
    let (status, result) = f.request(
        "POST",
        "/api/profiles/import/commit",
        json!({"review_id":review["review_id"], "decision":"selected_ids", "selected_ids":[1]}),
    );
    assert_eq!(status, 200);
    assert_eq!(
        result["config"]["profiles"][0]["name"],
        own["profiles"][0]["name"]
    );
    assert_eq!(result["skipped_count"], 1);
    assert_eq!(
        result["config"]["profiles"][1]["bindings"][1]["label"],
        "錄影"
    );
}

#[test]
fn pending_imports_are_bounded_and_failed_disk_write_never_hot_reloads() {
    let mut f = Fixture::new(false);
    let original = f.config();
    let (_, first) = f.request("POST", "/api/profiles/import/inspect", community_profile());
    for _ in 1..8 {
        assert_eq!(
            f.request("POST", "/api/profiles/import/inspect", community_profile())
                .0,
            200
        );
    }
    assert_eq!(
        f.request("POST", "/api/profiles/import/inspect", community_profile())
            .0,
        429
    );
    std::fs::create_dir_all(&f.path).unwrap();
    assert_eq!(
        f.request(
            "POST",
            "/api/profiles/import/commit",
            json!({"review_id":first["review_id"], "decision":"approve_all"})
        )
        .0,
        500
    );
    assert_eq!(f.config(), original);
}

#[test]
fn obs_password_is_stored_only_in_injected_vault_and_never_returned_or_written_to_disk() {
    use hub_integrations::{SecretKey, SecretStore};
    let vault = SharedVault::default();
    let mut f = Fixture::with_store(false, Box::new(vault.clone()));
    let (_, status) = f.request("GET", "/api/integrations/obs/status", Value::Null);
    assert_eq!(status["endpoint"], "127.0.0.1:4455");
    assert_eq!(status["password_configured"], false);
    let original = f.config();
    assert_eq!(f.request("PUT", "/api/config", original.clone()).0, 200);
    let password = ["fixture", "only", "obs"].join("-");
    let (status, response) = f.request(
        "PUT",
        "/api/integrations/obs/config",
        json!({"port":4456,"password":password}),
    );
    assert_eq!(status, 200);
    assert_eq!(response["password_configured"], true);
    assert_eq!(response["endpoint"], "127.0.0.1:4456");
    assert_eq!(
        vault
            .read(SecretKey::ObsPassword)
            .unwrap()
            .unwrap()
            .expose(),
        password
    );
    assert!(!response.to_string().contains(&password));
    let saved = f.config();
    assert!(!saved.to_string().contains(&password));
    assert!(!std::fs::read_to_string(&f.path)
        .unwrap()
        .contains(&password));
    assert_eq!(
        std::fs::read_to_string(f.path.with_file_name("obs-local.json")).unwrap(),
        r#"{"port":4456}"#
    );
    let (_, status) = f.request("GET", "/api/integrations/obs/status", Value::Null);
    assert!(status["password_configured"].as_bool().unwrap());
    assert!(!status.to_string().contains(&password));
    assert!(!f
        .request("GET", "/api/config/export", Value::Null)
        .1
        .to_string()
        .contains(&password));
    assert_eq!(
        f.request("PUT", "/api/integrations/obs/config", json!({"port":4457}))
            .1["password_configured"],
        true
    );
    assert_eq!(
        f.request(
            "PUT",
            "/api/integrations/obs/config",
            json!({"clear_password":true})
        )
        .1["password_configured"],
        false
    );
    assert_eq!(f.config(), saved);
    assert!(vault.read(SecretKey::ObsPassword).unwrap().is_none());
}

#[derive(Clone, Debug, Default)]
struct SharedVault(std::sync::Arc<std::sync::Mutex<MemorySecretStore>>);
impl hub_integrations::SecretStore for SharedVault {
    fn read(
        &self,
        key: hub_integrations::SecretKey,
    ) -> Result<Option<hub_integrations::Secret>, hub_integrations::SecretStoreError> {
        self.0.lock().unwrap().read(key)
    }
    fn write(
        &mut self,
        key: hub_integrations::SecretKey,
        secret: hub_integrations::Secret,
    ) -> Result<(), hub_integrations::SecretStoreError> {
        self.0.lock().unwrap().write(key, secret)
    }
    fn delete(
        &mut self,
        key: hub_integrations::SecretKey,
    ) -> Result<bool, hub_integrations::SecretStoreError> {
        self.0.lock().unwrap().delete(key)
    }
}

#[test]
fn obs_rejects_remote_addresses_invalid_ports_and_conflicting_password_changes() {
    let mut f = Fixture::new(false);
    for body in [
        json!({"endpoint":"192.0.2.7:4455"}),
        json!({"port":0}),
        json!({"port":65536}),
        json!({"port":"4455"}),
        json!({"password":false}),
        json!({"password":""}),
        json!({"password":"example", "clear_password":true}),
        json!({"clear_password":"true"}),
    ] {
        assert_eq!(
            f.request("PUT", "/api/integrations/obs/config", body).0,
            400
        );
    }
    assert!(!f.path.with_file_name("obs-local.json").exists());
    assert_eq!(
        f.request("GET", "/api/integrations/obs/status", Value::Null)
            .1["password_configured"],
        false
    );
}

#[derive(Debug)]
struct UnavailableVault;
impl hub_integrations::SecretStore for UnavailableVault {
    fn read(
        &self,
        _: hub_integrations::SecretKey,
    ) -> Result<Option<hub_integrations::Secret>, hub_integrations::SecretStoreError> {
        Err(hub_integrations::SecretStoreError::AccessDenied)
    }
    fn write(
        &mut self,
        _: hub_integrations::SecretKey,
        _: hub_integrations::Secret,
    ) -> Result<(), hub_integrations::SecretStoreError> {
        panic!("must not write when the vault cannot be read")
    }
    fn delete(
        &mut self,
        _: hub_integrations::SecretKey,
    ) -> Result<bool, hub_integrations::SecretStoreError> {
        panic!("must not delete when the vault cannot be read")
    }
}

#[test]
fn unavailable_vault_fails_closed_without_creating_files() {
    let mut f = Fixture::with_store(false, Box::new(UnavailableVault));
    assert_eq!(
        f.request("GET", "/api/integrations/obs/status", Value::Null)
            .0,
        503
    );
    let (status, result) = f.request(
        "PUT",
        "/api/integrations/obs/config",
        json!({"password":"example"}),
    );
    assert_eq!(status, 503);
    assert!(!result.to_string().contains("example"));
    assert!(!f.path.exists());
    assert!(!f.path.with_file_name("obs-local.json").exists());
}

#[test]
fn obs_failed_port_save_restores_previous_password_and_keeps_running_configuration() {
    use hub_integrations::{Secret, SecretKey, SecretStore};
    let mut vault = MemorySecretStore::new();
    vault
        .write(SecretKey::ObsPassword, Secret::new("previous-example"))
        .unwrap();
    let mut f = Fixture::with_store(false, Box::new(vault));
    let original = f.config();
    std::fs::create_dir_all(f.path.with_file_name("obs-local.json")).unwrap();
    assert_eq!(
        f.request(
            "PUT",
            "/api/integrations/obs/config",
            json!({"port":4458,"clear_password":true})
        )
        .0,
        500
    );
    let (_, status) = f.request("GET", "/api/integrations/obs/status", Value::Null);
    assert_eq!(status["port"], 4455);
    assert_eq!(status["password_configured"], true);
    assert_eq!(f.config(), original);
    assert!(!f.path.exists());
}

#[test]
fn obs_reports_a_real_runner_connection_failure_without_blocking_http() {
    use std::net::TcpListener;
    use std::time::{Duration, Instant};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        stream
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
    });
    let mut f = Fixture::new(false);
    assert_eq!(
        f.request("PUT", "/api/integrations/obs/config", json!({"port":port}))
            .0,
        200
    );
    assert_eq!(f.request("GET", "/api/health", Value::Null).0, 200);
    let started = Instant::now();
    loop {
        let (code, status) = f.request("GET", "/api/integrations/obs/status", Value::Null);
        assert_eq!(code, 200);
        if status["last_error"].is_string() {
            assert_eq!(status["state"], "disconnected");
            assert_eq!(status["password_configured"], false);
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "runner did not report its connection failure"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    peer.join().unwrap();
}

/// The startup list of nobody. The test keeps a second handle to look inside.
#[derive(Debug, Clone, Default)]
struct SharedRegistry(Arc<Mutex<MemoryRegistry>>);
impl RegistryBackend for SharedRegistry {
    fn read(&self, name: &str) -> Result<Option<String>, RegistryError> {
        self.0.lock().unwrap().read(name)
    }
    fn write(&mut self, name: &str, value: &str) -> Result<(), RegistryError> {
        self.0.lock().unwrap().write(name, value)
    }
    fn delete(&mut self, name: &str) -> Result<bool, RegistryError> {
        self.0.lock().unwrap().delete(name)
    }
}

/// The path as Windows would write it, so the same test runs on every system.
fn windows_path(path: &Path) -> String {
    let path = path.to_str().unwrap();
    if cfg!(windows) {
        path.to_string()
    } else {
        format!("C:{}", path.replace('/', "\\"))
    }
}

fn mock_autostart(registry: &SharedRegistry) -> AutostartFactory {
    let registry = registry.clone();
    Box::new(move |config| {
        let program = Path::new(r"C:\hub\hub-daemon.exe");
        let config = windows_path(config);
        let manager = AutostartManager::new(registry, program, Some(Path::new(&config)))?;
        Ok(Box::new(manager))
    })
}

#[test]
fn autostart_is_switched_on_corrected_and_switched_off() {
    let mut registry = SharedRegistry::default();
    registry.write("OtherApp", "other.exe").unwrap();
    let mut f = Fixture::with_autostart(mock_autostart(&registry));
    let status = |f: &mut Fixture| f.request("GET", "/api/autostart/status", Value::Null);
    let switch = |f: &mut Fixture, on| f.request("PUT", "/api/autostart", json!({"enabled":on}));
    let is = |status: &str| (200, json!({ "status": status }));

    assert_eq!(status(&mut f), is("disabled"));
    assert_eq!(
        registry.read(VALUE_NAME),
        Ok(None),
        "looking changes nothing"
    );
    assert_eq!(switch(&mut f, false), is("disabled"));
    assert_eq!(switch(&mut f, true), is("enabled"));
    assert_eq!(status(&mut f), is("enabled"));
    let command = registry.read(VALUE_NAME).unwrap().unwrap();
    assert!(command.starts_with(r#""C:\hub\hub-daemon.exe" --serve --mode native --tray --config"#));
    assert!(command
        .trim_end_matches('"')
        .ends_with(&windows_path(&f.path)));

    registry
        .write(VALUE_NAME, r"C:\old\hub-daemon.exe")
        .unwrap();
    assert_eq!(status(&mut f), is("outdated"));
    assert_eq!(switch(&mut f, true), is("enabled"));
    assert_eq!(registry.read(VALUE_NAME), Ok(Some(command)));
    assert_eq!(switch(&mut f, false), is("disabled"));
    assert_eq!(registry.read(VALUE_NAME), Ok(None));
    let other = registry.read("OtherApp");
    assert_eq!(other, Ok(Some("other.exe".to_string())));
}

#[test]
fn autostart_gets_the_complete_path_of_a_relative_configuration() {
    let registry = SharedRegistry::default();
    let mut f = Fixture::with_autostart(mock_autostart(&registry));
    let relative = PathBuf::from("./no-such-folder/profiles.json");
    let services = UserServices {
        autostart: mock_autostart(&registry),
        ..UserServices::detached(Box::new(MemorySecretStore::new()))
    };
    f.server = Server::bind_with(0, false, relative, services).unwrap();
    assert_eq!(
        f.request("PUT", "/api/autostart", json!({"enabled":true}))
            .0,
        200
    );
    let complete = std::env::current_dir()
        .unwrap()
        .join("no-such-folder")
        .join("profiles.json");
    let command = registry.read(VALUE_NAME).unwrap().unwrap();
    assert!(command
        .trim_end_matches('"')
        .ends_with(&windows_path(&complete)));
}

#[test]
fn autostart_refuses_unclear_requests_and_tests_cannot_reach_the_real_list() {
    let registry = SharedRegistry::default();
    let mut f = Fixture::with_autostart(mock_autostart(&registry));
    for body in [
        json!({}),
        json!([]),
        json!(true),
        json!({"enabled":"true"}),
        json!({"enabled":1}),
        json!({"enabled":true,"command":"other.exe"}),
    ] {
        assert_eq!(f.request("PUT", "/api/autostart", body).0, 400);
    }
    assert_eq!(registry.read(VALUE_NAME), Ok(None));

    let mut plain = Fixture::new(true);
    let (code, body) = plain.request("GET", "/api/autostart/status", Value::Null);
    assert_eq!((code, body), (200, json!({"status":"unsupported"})));
    let (code, body) = plain.request("PUT", "/api/autostart", json!({"enabled":true}));
    assert_eq!(code, 501);
    assert!(body["error"].as_str().unwrap().contains("不支援"));
}

/// The page promises that paths, passwords and serial numbers are gone.
#[test]
fn diagnostics_bundle_holds_only_known_words_and_numbers() {
    fn texts<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
        match value {
            Value::String(text) => found.push(text),
            Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
            Value::Object(map) => map.values().for_each(|item| texts(item, found)),
            _ => {}
        }
    }
    const PRIVATE: &str = r"C:\Users\example\secret token=hunter2 #SERIAL42";
    let mut f = Fixture::new(false);
    let mut config = f.config();
    config["active_profile_id"] = json!(PRIVATE);
    config["profiles"] = json!([{
        "id":PRIVATE, "name":PRIVATE, "match_process":PRIVATE,
        "bindings":[
            {"model":"M4315","control_index":0,"label":PRIVATE,
             "action":{"type":"launch_app","program":PRIVATE,"args":[PRIVATE]}},
            {"model":"M4315","control_index":1,"label":PRIVATE,
             "action":{"type":"external_plugin","plugin_id":PRIVATE,"action":PRIVATE,"payload":{PRIVATE:PRIVATE}}},
            {"model":"M4315","control_index":2,"label":PRIVATE,
             "action":{"type":"open_url","url":PRIVATE}},
        ]
    }]);
    let (code, saved) = f.request("PUT", "/api/config", config);
    assert_eq!(code, 200, "{saved}");
    let secret = json!({"port":4455,"password":"hunter2"});
    assert_eq!(
        f.request("PUT", "/api/integrations/obs/config", secret).0,
        200
    );

    let (code, bundle) = f.request("GET", "/api/diagnostics/bundle", Value::Null);
    assert_eq!(code, 200);
    let mut found = Vec::new();
    texts(&bundle, &mut found);
    found.sort_unstable();
    let mut known = vec![
        "masterhub-rs",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        "M0064",
        "M4315",
        "M003K",
        "M032LE",
        "M131E",
        "M005S",
    ];
    known.sort_unstable();
    assert_eq!(found, known);
    let shown = bundle.to_string().to_lowercase();
    for private in [
        "users", "example", "secret", "hunter2", "serial", "4455", "sim-",
    ] {
        assert!(!shown.contains(private), "{private} in {shown}");
    }
    assert_eq!(bundle["config"]["bindings"], 3);
    assert_eq!(bundle["config"]["profiles_for_programs"], 1);
    assert_eq!(bundle["config"]["risks"]["launch_program"], 1);
    assert!(bundle["official_software"]["running"].is_boolean());
    // Real devices, whatever is connected here, or none on this system.
    let (code, native) = Fixture::new(true).request("GET", "/api/diagnostics/bundle", Value::Null);
    assert_eq!(code, 200);
    assert!(native["modules"].is_array() || native["modules"].is_null());
}

/// The real program with a configuration of its own. It is gone when this is dropped.
struct Daemon {
    process: Child,
    path: PathBuf,
    /// `None` when the program ended without serving.
    address: Option<String>,
}
impl Daemon {
    fn start(change: impl FnOnce(&mut Command)) -> Self {
        let path = new_config_path();
        // A language of its own, so that the answer is the same on every computer.
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path.with_file_name("language.json"), r#"{"language":"de"}"#).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_hub-daemon"));
        command
            .args(["--serve", "--port", "0", "--config"])
            .arg(&path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        change(&mut command);
        let mut process = command.spawn().unwrap();
        let mut line = String::new();
        BufReader::new(process.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let address = line.trim().strip_prefix("Settings: http://");
        Self {
            process,
            path,
            address: address.map(str::to_string),
        }
    }

    fn assert_refused(mut self) {
        assert_eq!(self.address, None);
        assert_eq!(self.process.wait().unwrap().code(), Some(1));
        let mut message = String::new();
        let mut stderr = self.process.stderr.take().unwrap();
        stderr.read_to_string(&mut message).unwrap();
        assert!(message.contains("Starlatch läuft bereits"), "{message}");
        assert!(!message.contains("panicked") && !message.contains("profiles.json"));
        assert!(!self.path.exists());
    }

    fn assert_serves(&self) {
        let mut stream = TcpStream::connect(self.address.as_ref().unwrap()).unwrap();
        let host = self.address.as_ref().unwrap();
        write!(
            stream,
            "GET /api/health HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
    }
}
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(self.path.parent().unwrap());
    }
}

#[test]
fn a_second_daemon_ends_with_a_plain_message_unless_it_is_allowed() {
    // When a real one runs on this computer, that one holds the place, and the rest is equal.
    let _held = SingleInstanceGuard::acquire();
    Daemon::start(|_| {}).assert_refused();
    let allow = |command: &mut Command| {
        command.arg("--allow-multiple-instances");
    };
    let (one, two) = (Daemon::start(allow), Daemon::start(allow));
    one.assert_serves();
    two.assert_serves();
}

/// Only here can the test give the program a place of its own for the lock.
#[cfg(not(windows))]
#[test]
fn a_running_daemon_keeps_the_place_until_it_ends() {
    let folder = new_config_path().with_file_name("run");
    std::fs::create_dir_all(&folder).unwrap();
    let own = |command: &mut Command| {
        command.env("XDG_RUNTIME_DIR", &folder);
    };
    let first = Daemon::start(own);
    first.assert_serves();
    Daemon::start(own).assert_refused();
    first.assert_serves();
    drop(first);
    Daemon::start(own).assert_serves();
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

fn device(id: &str, name: &str, flow: AudioFlow) -> AudioEndpoint {
    AudioEndpoint {
        id: id.into(),
        name: name.into(),
        flow,
    }
}

#[test]
fn virtual_mode_offers_invented_sound_devices() {
    let mut f = Fixture::new(false);
    let (status, list) = f.request("GET", "/api/audio/endpoints", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(
        list,
        json!({
            "simulated": true,
            "outputs": [
                {"id": "virtual-speakers", "name": "主喇叭（模擬）"},
                {"id": "virtual-headphones", "name": "耳機（模擬）"}
            ],
            "inputs": [{"id": "virtual-microphone", "name": "麥克風（模擬）"}]
        })
    );
}

#[test]
fn native_mode_lists_real_devices_without_their_windows_ids() {
    const RAW: &str = "{0.0.0.00000000}.{12345678-1234-1234-1234-123456789abc}";
    let mut f = Fixture::with_audio(Box::new(|flow| {
        Ok(match flow {
            AudioFlow::Output => vec![
                device("audio:0a1b", "耳機 (USB Audio)", flow),
                device("audio:2c3d", "喇叭 (Realtek)", flow),
                // None of these may reach the page.
                device(RAW, "Leaky ID", flow),
                device("audio:4e5f", RAW, flow),
                device("audio:6071", "  ", flow),
                device("audio:8293", "Wrong direction", AudioFlow::Input),
            ],
            AudioFlow::Input => vec![device("audio:a4b5", "麥克風 (USB Audio)", flow)],
        })
    }));
    let (status, list) = f.request("GET", "/api/audio/endpoints", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(
        list,
        json!({
            "simulated": false,
            "outputs": [
                {"id": "audio:0a1b", "name": "耳機 (USB Audio)"},
                {"id": "audio:2c3d", "name": "喇叭 (Realtek)"}
            ],
            "inputs": [{"id": "audio:a4b5", "name": "麥克風 (USB Audio)"}]
        })
    );
}

#[test]
fn unreadable_sound_devices_give_a_plain_message_and_no_details() {
    let mut f = Fixture::with_audio(Box::new(|_| {
        Err(ActionError::ExecutionFailed("0x80070005 secret".into()))
    }));
    let (status, body) = f.request("GET", "/api/audio/endpoints", Value::Null);
    assert_eq!(status, 503);
    assert_eq!(body, json!({"error": "暫時讀不到這台電腦的音訊裝置"}));
}

/// Reads the list of the computer that runs the tests; it changes nothing there.
#[cfg(windows)]
#[test]
fn devices_of_this_computer_never_show_a_windows_id() {
    let mut f = Fixture::with_audio(Box::new(list_audio_endpoints));
    let (status, body) = f.request("GET", "/api/audio/endpoints", Value::Null);
    assert!(status == 200 || status == 503, "{status}");
    let text = body.to_string().to_ascii_lowercase();
    assert!(!text.contains("}.{") && !text.contains("{0.0."));
    if status == 200 {
        assert!(body["outputs"].is_array() && body["inputs"].is_array());
    }
}

#[test]
fn output_switch_and_every_volume_target_are_saved_and_simulated() {
    let mut f = Fixture::new(false);
    let mut cfg = f.config();
    let audio = |target: Value, op: Value| json!({"type":"audio","target":target,"op":op});
    let list = [
        (
            audio(
                json!("DefaultOutput"),
                json!({"SwitchDefaultOutput": "耳機（模擬）"}),
            ),
            "已模擬切換預設輸出到「耳機（模擬）」",
        ),
        (
            audio(json!("DefaultInput"), json!("ToggleMute")),
            "音量調整已模擬",
        ),
        (
            audio(json!("ForegroundApp"), json!({"StepPercent": -5})),
            "音量調整已模擬",
        ),
        (
            audio(
                json!({"NamedApp": "Spotify.exe"}),
                json!({"SetPercent": 40}),
            ),
            "音量調整已模擬",
        ),
        (
            audio(
                json!({"NamedEndpoint": "主喇叭（模擬）"}),
                json!({"StepPercent": 5}),
            ),
            "音量調整已模擬",
        ),
    ];
    cfg["profiles"][0]["bindings"] = list
        .iter()
        .enumerate()
        .map(|(index, (action, _))| {
            json!({"model":"M4315","control_index":index,"label":"聲音","action":action,"awaiting_import_consent":false})
        })
        .collect();
    let (status, saved) = f.request("PUT", "/api/config", cfg);
    assert_eq!(status, 200);
    for (index, (action, summary)) in list.iter().enumerate() {
        assert_eq!(&saved["profiles"][0]["bindings"][index]["action"], action);
        let (status, result) = f.request(
            "POST",
            "/api/simulate/event",
            json!({"model":"M4315","control_index":index}),
        );
        assert_eq!(status, 200);
        assert_eq!(result["outcomes"][0]["executed"], true);
        assert_eq!(result["outcomes"][0]["summary"], *summary);
    }
}

#[test]
fn recorder_in_the_page_keeps_the_limits_and_key_names_of_the_engine() {
    let page = include_str!("../../../app/app.js");
    let limits = format!(
        "const recordLimits = {{ sequenceSteps: {}, delayMs: {}, totalDelayMs: {}, rounds: {}, nesting: {} }};",
        hub_macros::MAX_SEQUENCE_STEPS,
        hub_macros::MAX_DELAY_MS,
        hub_macros::MAX_TOTAL_DELAY_MS,
        hub_macros::MAX_ROUNDS,
        hub_macros::MAX_NESTING
    );
    let steps = include_str!("../../../app/steps.js");
    assert!(steps.contains(&limits), "{limits}");
    let table = page
        .split_once("const keyNames = {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .unwrap()
        .0;
    let names: Vec<_> = table.split('\'').skip(1).step_by(2).collect();
    assert_eq!(names.len(), 16);
    let signs = "Num0 Num9 NumAdd NumSubtract NumMultiply NumDivide NumDecimal CapsLock ; = , - . / ` [ ] ' \\\\";
    let signs = signs.replace("\\\\", "\\");
    let names = names.into_iter().chain(signs.split(' '));
    for name in names.chain(["Ctrl", "Shift", "Alt", "Win"]) {
        assert!(hub_win32::keys::key_name_to_vk(name).is_some(), "{name}");
    }
}

/// Parts from the library, repeating, keys that stay down and the mouse.
#[test]
fn a_sequence_can_hold_repeat_and_share_parts() {
    let mut f = Fixture::new(false);
    let (_, first) = f.request("GET", "/api/config", Value::Null);
    let with = |steps: Value, parts: Value| {
        let mut config = first.clone();
        config["snippets"] = parts;
        config["profiles"][0]["bindings"] = json!([{"model":"M4315","control_index":0,
            "label":"走路","action":{"name":"x","repeat":0,"steps":steps}}]);
        config
    };
    let part = |steps: Value| json!([{"id":"walk","name":"走一步","steps":steps}]);
    let walk = json!([{"input":{"key_down":"W"}},{"delay_ms":20},{"input":{"key_up":"W"}},
        {"input":{"click":{"button":"left","count":2,"at":[5,-7]}}}]);
    let use_it = json!([{"repeat":2},{"snippet":"walk"},{"repeat_end":{}}]);
    for (steps, parts) in [
        (json!([{"snippet":"gone"}]), part(walk.clone())),
        (json!([{"repeat":2}]), json!([])),
        (json!([{"input":{"key_down":"Nope"}}]), json!([])),
        (json!([{"input":{"wheel":0}}]), json!([])),
        (json!([]), part(json!([{"snippet":"walk"}]))),
        (json!([]), part(json!([{"input":{"key_up":"Nope"}}]))),
    ] {
        let config = with(steps, parts);
        assert_eq!(
            f.request("PUT", "/api/config", config.clone()).0,
            400,
            "{config}"
        );
    }
    let (status, saved) = f.request("PUT", "/api/config", with(use_it, part(walk.clone())));
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["snippets"][0]["steps"], walk);
    // What leaves this computer brings all of its steps.
    let (_, shared) = f.request("GET", "/api/config/export", Value::Null);
    let text = shared.to_string();
    assert!(
        text.contains("key_down") && !text.contains("snippet"),
        "{text}"
    );

    let press = json!({"model":"M4315","control_index":0});
    let (_, begun) = f.request("POST", "/api/simulate/event", press.clone());
    let said = begun["outcomes"][0]["summary"].as_str().unwrap().to_owned();
    assert_eq!(said, "「走路」開始了，再按一次就停");
    let (_, now) = f.request("GET", "/api/activity", Value::Null);
    assert_eq!(now["playing"]["name"], "走路");
    let (_, stopped) = f.request("POST", "/api/play/stop", json!({}));
    assert_eq!(stopped["stopped"], "走路");
    let started = std::time::Instant::now();
    loop {
        let (_, now) = f.request("GET", "/api/activity", Value::Null);
        if now["playing"].is_null() {
            assert_eq!(now["ended"]["ok"], true);
            break;
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    let (status, state) = f.request("POST", "/api/record/start", json!({"mouse":true}));
    assert_eq!((status, &state["recording"]), (200, &json!(true)));
    let (_, state) = f.request("GET", "/api/record", Value::Null);
    assert!(state["count"].as_u64() > Some(0) && state.get("events").is_none());
    let (_, heard) = f.request("POST", "/api/record/stop", json!({}));
    assert_eq!(heard["events"][0]["kind"], "key");
    assert_eq!(f.request("POST", "/api/record/stop", json!({})).0, 409);
    assert_eq!(f.request("GET", "/api/pointer", Value::Null).1["x"], 640);
}

/// How a key looks, and going back to how everything was before.
#[test]
fn a_look_is_saved_and_an_earlier_state_comes_back() {
    let mut f = Fixture::new(false);
    let (_, first) = f.request("GET", "/api/config", Value::Null);
    let look = |style: Value| {
        json!([{"model":"M4315","control_index":3,"label":"播","style":style,
            "action":{"type":"media","command":"PlayPause"}}])
    };
    for bad in [
        json!({"icon":"A b"}),
        json!({"icon":""}),
        json!({"back":"fff"}),
        json!({"back":"FFFFFF"}),
        json!({"size":"huge"}),
    ] {
        let mut config = first.clone();
        config["profiles"][0]["bindings"] = look(bad.clone());
        assert_eq!(f.request("PUT", "/api/config", config).0, 400, "{bad}");
    }
    let style = json!({"icon":"save","back":"1e55b3","size":"large","place":"top"});
    let mut config = first.clone();
    config["profiles"][0]["bindings"] = look(style.clone());
    let (status, saved) = f.request("PUT", "/api/config", config);
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["profiles"][0]["bindings"][0]["style"], style);

    let (_, kept) = f.request("GET", "/api/history", Value::Null);
    let states = kept["states"].as_array().unwrap();
    assert_eq!((states.len(), &states[0]["same"]), (1, &json!(false)));
    let wrong = f.request("POST", "/api/history/restore", json!({"time": 1}));
    assert_eq!(wrong.0, 404);
    let body = json!({"time": states[0]["time"]});
    let (status, back) = f.request("POST", "/api/history/restore", body);
    assert_eq!(status, 200, "{back}");
    assert_eq!(back["config"]["profiles"], first["profiles"]);
    assert!(back["config"]["revision"].as_u64() > saved["revision"].as_u64());
    // What was there until now can be brought back as well.
    let (_, kept) = f.request("GET", "/api/history", Value::Null);
    assert_eq!(kept["states"].as_array().unwrap().len(), 2);
    let body = json!({"time": kept["states"][0]["time"]});
    let (_, again) = f.request("POST", "/api/history/restore", body);
    assert_eq!(again["config"]["profiles"], saved["profiles"]);
}

/// What the recorder saves for Ctrl+Shift+M, 200 ms, F13.
#[test]
fn recorded_keys_are_saved_replayed_in_order_and_bounded() {
    let mut f = Fixture::new(false);
    let key = |keys: Value| json!({"action":{"type":"hotkey","keys":keys}});
    let binding = |steps: Value| {
        json!([{"model":"M4315","control_index":4,"label":"一鍵連發","awaiting_import_consent":false,
            "action":{"name":"一鍵連發","steps":steps,"awaiting_import_consent":false}}])
    };
    let recorded = json!([
        key(json!(["Ctrl", "Shift", "M"])),
        {"delay_ms": 200},
        key(json!(["F13"]))
    ]);
    let mut cfg = f.config();
    cfg["profiles"][0]["bindings"] = binding(recorded.clone());
    let (status, saved) = f.request("PUT", "/api/config", cfg);
    assert_eq!(status, 200);
    assert_eq!(
        saved["profiles"][0]["bindings"][0]["action"]["steps"],
        recorded
    );
    let started = std::time::Instant::now();
    let (status, result) = f.request(
        "POST",
        "/api/simulate/event",
        json!({"model":"M4315","control_index":4}),
    );
    assert_eq!(status, 200);
    assert!(started.elapsed() >= std::time::Duration::from_millis(200));
    let steps = result["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3);
    assert!(steps.iter().all(|step| step["executed"] == true));
    assert_eq!(result["released_key_count"], 4);

    // One wait, all waits together and the number of steps each have a limit.
    let wait = |ms: u64| json!({"delay_ms": ms});
    for steps in [
        json!([wait(hub_macros::MAX_DELAY_MS + 1)]),
        json!(vec![wait(hub_macros::MAX_DELAY_MS); 6]),
        json!(vec![
            key(json!(["F13"]));
            hub_macros::MAX_SEQUENCE_STEPS + 1
        ]),
    ] {
        let mut cfg = f.config();
        cfg["profiles"][0]["bindings"] = binding(steps);
        assert_eq!(f.request("PUT", "/api/config", cfg).0, 400);
    }
    let kept = &f.config()["profiles"][0]["bindings"][0]["action"]["steps"];
    assert_eq!(kept, &recorded);
}

#[test]
fn ten_new_features_http_contract_and_round_trip() {
    let mut f = Fixture::new(false);

    // 1. Real program icon extraction (virtual demo PNG).
    let (status, icon) = f.request(
        "POST",
        "/api/apps/icon",
        json!({"program": "shell:AppsFolder\\sample.notepad", "side": 72}),
    );
    assert_eq!(status, 200);
    assert_eq!(icon["available"], true);
    assert!(icon["png"].as_str().is_some_and(|s| !s.is_empty()));

    // 2. Dial Now Playing & Live State.
    let (status, np) = f.request("GET", "/api/media/now-playing", Value::Null);
    assert_eq!(status, 200);
    assert!(np["available"].is_boolean());
    let (status, live) = f.request("GET", "/api/live-state", Value::Null);
    assert_eq!(status, 200);
    assert!(live["timers"].is_array());
    assert!(live["now_playing"].is_object());
    let (status, face) = f.request("GET", "/api/media/now-playing/face/slow", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(face["key"], live["now_playing"]["key"]);
    // Only Windows draws text, and only a title that is drawn moves.
    assert_eq!(face["delay_ms"], if cfg!(windows) { 420 } else { 100 });

    // 3, 4, 5, 6, 7, 9. Config with type_text, timer, long_press, double_press, M0064 base light, by_temperature, by_volume, now_playing dial.
    let mut cfg = f.config();
    cfg["profiles"][0]["dial"] = json!("now_playing");
    cfg["profiles"][0]["lights"] = json!([
        {"model": "M0064", "zone": 0, "color": [255, 90, 0], "effect": "by_temperature"},
        {"model": "M003K", "zone": 0, "color": [0, 255, 48], "effect": "by_volume"}
    ]);
    cfg["profiles"][0]["bindings"] = json!([
        {"model":"M4315","control_index":0,"label":"常用問候","awaiting_import_consent":false,"action":{"type":"type_text","text":"您好，這是常用文字。"}},
        {"model":"M4315","control_index":0,"gesture":"long_press","label":"番茄鐘","awaiting_import_consent":false,"action":{"type":"timer","seconds":1500,"mode":"pomodoro","flash_seconds":6}},
        {"model":"M4315","control_index":0,"gesture":"double_press","label":"靜音","awaiting_import_consent":false,"action":{"type":"media","command":"VolumeMute"}}
    ]);
    let (status, saved) = f.request("PUT", "/api/config", cfg);
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["profiles"][0]["dial"], "now_playing");
    assert_eq!(saved["profiles"][0]["lights"][0]["model"], "M0064");

    // 5. Timer toggle & reset endpoints.
    let (status, toggled) = f.request(
        "POST",
        "/api/timers/toggle",
        json!({"model":"M4315","control_index":0,"seconds":120,"mode":"countdown","flash_seconds":5}),
    );
    assert_eq!(status, 200, "{toggled}");
    assert_eq!(toggled["state"]["timers"].as_array().unwrap().len(), 1);
    let (status, reset) = f.request(
        "POST",
        "/api/timers/reset",
        json!({"model":"M4315","control_index":0}),
    );
    assert_eq!(status, 200, "{reset}");
    assert_eq!(reset["reset"], true);

    // 8. Single-key animated GIF upload.
    // Minimal valid 1x1 GIF89a (35 bytes).
    const TINY_GIF_B64: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    let (status, uploaded) = f.request("PUT", "/api/pictures", json!({"images": [TINY_GIF_B64]}));
    assert_eq!(status, 200, "{uploaded}");
    assert_eq!(uploaded["images"].as_array().unwrap().len(), 1);

    // 10. Full backup export & restore round-trip.
    let (status, exported) = f.request("GET", "/api/backup/export", Value::Null);
    assert_eq!(status, 200, "{exported}");
    let bundle = exported["bundle"].clone();
    assert_eq!(bundle["schema_version"], 1);
    assert!(bundle["sha256"].as_str().is_some_and(|s| s.len() == 64));
    assert_eq!(exported["summary"]["pictures"], 1);

    let (status, restored) = f.request("POST", "/api/backup/restore", bundle);
    assert_eq!(status, 200, "{restored}");
    assert_eq!(restored["summary"]["pictures"], 1);
    assert_eq!(restored["config"]["profiles"][0]["dial"], "now_playing");
}

#[test]
fn reminders_are_off_until_chosen_and_show_on_the_base() {
    let mut f = Fixture::new(false);
    let (_, before) = f.request("GET", "/api/alerts", Value::Null);
    assert_eq!(
        before,
        json!({"waiting":false,"finished":false,"low":false,"below":10,"timer":true})
    );
    assert_eq!(f.request("PUT", "/api/alerts", json!({"low":true})).0, 400);
    let wanted = json!({"waiting":true,"finished":false,"low":true,"below":20,"timer":false});
    assert_eq!(
        f.request("PUT", "/api/alerts", wanted.clone()),
        (200, wanted.clone())
    );
    assert_eq!(f.request("GET", "/api/alerts", Value::Null).1, wanted);
    let body = json!({"about":"waiting"});
    assert_eq!(f.request("POST", "/api/alerts/try", body).0, 200);
    let (_, activity) = f.request("GET", "/api/activity", Value::Null);
    assert_eq!(activity["notice"]["about"], "waiting");
    assert_eq!(activity["notice"]["color"], "#7850ff");
    let (_, names) = f.request("GET", "/api/integrations/obs/names", Value::Null);
    assert_eq!(names, json!({"state":"disconnected","names":null}));
}
