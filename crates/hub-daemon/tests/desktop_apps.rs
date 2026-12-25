//! Discord and Streamlabs through the HTTP interface, with stand-ins for the apps and the
//! credential vault.
#[path = "common/apps.rs"]
mod apps;

use apps::{FakeApps, APP_ID, TOKEN};
use hub_daemon::server::{Server, UserServices};
use hub_integrations::{
    DiscordAction, IntegrationAction, MemorySecretStore, Secret, SecretKey, SecretStore,
    SecretStoreError, StreamlabsAction,
};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DISCORD: &str = "/api/integrations/discord/config";
const STREAMLABS: &str = "/api/integrations/streamlabs/config";
const FILES: [&str; 2] = ["discord-local.json", "streamlabs-local.json"];

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The test keeps a second handle to look inside.
#[derive(Clone, Debug, Default)]
struct Vault(Arc<Mutex<MemorySecretStore>>);
impl SecretStore for Vault {
    fn read(&self, key: SecretKey) -> Result<Option<Secret>, SecretStoreError> {
        self.0.lock().unwrap().read(key)
    }
    fn write(&mut self, key: SecretKey, secret: Secret) -> Result<(), SecretStoreError> {
        self.0.lock().unwrap().write(key, secret)
    }
    fn delete(&mut self, key: SecretKey) -> Result<bool, SecretStoreError> {
        self.0.lock().unwrap().delete(key)
    }
}

struct Fixture {
    server: Server,
    path: PathBuf,
    vault: Vault,
    apps: FakeApps,
}

impl Fixture {
    fn new() -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir()
            .join(format!("masterhub-apps-{}-{number}", std::process::id()))
            .join("profiles.json");
        let (vault, apps) = (Vault::default(), FakeApps::default());
        Self {
            server: Self::serve(&path, &vault, &apps),
            path,
            vault,
            apps,
        }
    }

    fn serve(path: &std::path::Path, vault: &Vault, apps: &FakeApps) -> Server {
        let services = UserServices {
            pipes: apps.pipes(),
            ..UserServices::detached(Box::new(vault.clone()))
        };
        Server::bind_with(0, false, path.to_path_buf(), services).unwrap()
    }

    fn restart(&mut self) {
        self.server = Self::serve(&self.path, &self.vault, &self.apps);
    }

    fn request(&mut self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let address = self.server.local_addr().unwrap();
        let body = if method == "GET" {
            String::new()
        } else {
            body.to_string()
        };
        let response = std::thread::scope(|scope| {
            scope.spawn(|| self.server.serve_one().unwrap());
            let mut stream = TcpStream::connect(address).unwrap();
            write!(
                stream,
                "{method} {path} HTTP/1.1\r\nHost: {address}\r\n\
                 Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            response
        });
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let code = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        (code, serde_json::from_str(body).unwrap())
    }

    fn get(&mut self, path: &str) -> Value {
        let (code, body) = self.request("GET", path, Value::Null);
        assert_eq!(code, 200, "{body}");
        body
    }

    fn status(&mut self) -> Value {
        self.get("/api/integrations/status")
    }

    fn wait_for(&mut self, app: &str, state: &str) -> Value {
        let started = Instant::now();
        loop {
            let status = self.status()[app].take();
            if status["state"] == state {
                return status;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "{status}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Puts the action on the first key.
    fn bind(&mut self, action: Value) -> (u16, Value) {
        let mut config = self.get("/api/config");
        config["profiles"][0]["bindings"] =
            json!([{"model":"M4315","control_index":0,"label":"鍵","action":action}]);
        self.request("PUT", "/api/config", config)
    }

    fn press(&mut self) -> (u16, Value) {
        let key = json!({"model":"M4315","control_index":0});
        self.request("POST", "/api/simulate/event", key)
    }

    fn token(&self, key: SecretKey) -> Option<String> {
        let secret = self.vault.read(key).unwrap()?;
        Some(secret.expose().to_string())
    }

    fn files(&self) -> Vec<String> {
        let mut texts = Vec::new();
        let mut folders = vec![self.path.parent().unwrap().to_path_buf()];
        while let Some(folder) = folders.pop() {
            for file in std::fs::read_dir(folder).into_iter().flatten() {
                let path = file.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    texts.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        texts
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.path.parent().unwrap());
    }
}

#[test]
fn nothing_is_connected_or_written_before_the_user_asks() {
    let mut f = Fixture::new();
    f.apps.set_running(true);
    let status = f.status();
    let waiting = json!({
        "enabled": false, "token_configured": false, "state": "disconnected", "last_error": null
    });
    assert_eq!(status["streamlabs"], waiting);
    let mut discord = waiting;
    discord["application_id"] = Value::Null;
    assert_eq!(status["discord"], discord);
    assert_eq!(status["obs"]["port"], 4455);
    assert_eq!(status["obs"]["token_configured"], false);
    assert_eq!(status["obs"]["password_configured"], false);
    assert_eq!(f.files(), [""; 0]);
}

#[test]
fn a_discord_token_goes_to_the_vault_only() {
    let mut f = Fixture::new();
    f.apps.set_running(true);
    let config = f.get("/api/config");
    assert_eq!(f.request("PUT", "/api/config", config).0, 200);
    let body = json!({"application_id": APP_ID, "token": format!(" {TOKEN}\n")});
    let (code, saved) = f.request("PUT", DISCORD, body);
    assert_eq!(code, 200);
    assert_eq!(saved["token_configured"], true);
    assert_eq!(saved["application_id"], APP_ID);
    assert_eq!(f.token(SecretKey::DiscordToken).as_deref(), Some(TOKEN));
    let ready = f.wait_for("discord", "ready");
    assert_eq!(ready["last_error"], Value::Null);

    let export = f.get("/api/config/export");
    let diagnostics = f.get("/api/diagnostics/bundle");
    let seen = [saved, ready, f.status(), f.get("/api/config"), export];
    for text in seen.iter().map(Value::to_string).chain(f.files()) {
        assert!(!text.contains(TOKEN), "{text}");
    }
    assert!(!diagnostics.to_string().contains(APP_ID));
    let local = std::fs::read_to_string(f.path.with_file_name(FILES[0])).unwrap();
    let local: Value = serde_json::from_str(&local).unwrap();
    assert_eq!(local, json!({"application_id": APP_ID, "enabled": true}));

    // The rest stays when only one thing changes.
    let (_, cleared) = f.request("PUT", DISCORD, json!({"clear_token": true}));
    assert_eq!(cleared["token_configured"], false);
    assert_eq!(cleared["state"], "disconnected");
    assert_eq!(cleared["application_id"], APP_ID);
    assert_eq!(f.token(SecretKey::DiscordToken), None);
    assert_eq!(f.apps.log(), [""; 0], "Discord refused nobody");
}

#[test]
fn streamlabs_needs_no_token_and_can_be_switched_off() {
    let mut f = Fixture::new();
    f.apps.set_running(true);
    assert_eq!(f.request("PUT", STREAMLABS, json!({})).0, 200);
    let ready = f.wait_for("streamlabs", "ready");
    assert_eq!(ready["token_configured"], false);
    assert_eq!(ready["enabled"], true);
    assert_eq!(ready.get("application_id"), None);

    // Both apps have a token of their own.
    let (_, saved) = f.request("PUT", STREAMLABS, json!({ "token": TOKEN }));
    assert_eq!(saved["token_configured"], true);
    assert_eq!(f.token(SecretKey::StreamlabsToken).as_deref(), Some(TOKEN));
    assert_eq!(f.token(SecretKey::DiscordToken), None);
    f.wait_for("streamlabs", "ready");
    f.request("PUT", STREAMLABS, json!({"token": "wrong"}));
    let refused = f.wait_for("streamlabs", "auth_failed");
    assert!(refused["last_error"].as_str().unwrap().contains("清除"));

    let (_, off) = f.request("PUT", STREAMLABS, json!({"enabled": false}));
    assert_eq!(off["enabled"], false);
    assert_eq!(off["token_configured"], true);
    assert_eq!(off["state"], "disconnected");
    assert_eq!(off["last_error"], Value::Null);
}

#[test]
fn only_saved_connections_open_again_after_a_restart() {
    let mut f = Fixture::new();
    f.apps.set_running(true);
    let body = json!({"application_id": APP_ID, "token": TOKEN});
    f.request("PUT", DISCORD, body);
    f.request("PUT", STREAMLABS, json!({"enabled": false}));
    f.restart();
    assert_eq!(f.wait_for("discord", "ready")["application_id"], APP_ID);
    assert_eq!(f.status()["streamlabs"]["state"], "disconnected");

    // A damaged file must not keep the whole program from starting.
    std::fs::write(f.path.with_file_name(FILES[0]), "{").unwrap();
    f.restart();
    let discord = f.status()["discord"].take();
    assert_eq!(discord["state"], "disconnected");
    assert!(discord["last_error"].as_str().unwrap().contains("重新保存"));
}

#[test]
fn unclear_settings_change_nothing() {
    let mut f = Fixture::new();
    let both = [
        json!([]),
        json!({"token": ""}),
        json!({"token": "  "}),
        json!({"token": 5}),
        json!({"token": "a\nb"}),
        json!({"token": "x".repeat(2561)}),
        json!({"token": "example", "clear_token": true}),
        json!({"clear_token": "true"}),
        json!({"enabled": 1}),
        json!({"endpoint": "192.0.2.7"}),
        json!({"pipe": "other"}),
    ];
    for mut body in both {
        assert_eq!(f.request("PUT", STREAMLABS, body.clone()).0, 400, "{body}");
        if body.is_object() {
            body["application_id"] = json!(APP_ID);
        }
        assert_eq!(f.request("PUT", DISCORD, body.clone()).0, 400, "{body}");
    }
    let id = |id: Value| json!({"application_id": id, "token": "example"});
    for body in [
        json!({"token": "example"}),
        id(json!("")),
        id(json!("0")),
        id(json!("+5")),
        id(json!("my app")),
        id(json!(5)),
        id(json!("99999999999999999999999")),
    ] {
        assert_eq!(f.request("PUT", DISCORD, body.clone()).0, 400, "{body}");
    }
    let body = json!({"application_id": APP_ID});
    assert_eq!(f.request("PUT", STREAMLABS, body).0, 400);
    assert_eq!(f.token(SecretKey::DiscordToken), None);
    assert_eq!(f.token(SecretKey::StreamlabsToken), None);
    assert_eq!(f.files(), [""; 0]);
}

#[test]
fn a_failed_save_keeps_the_token_that_was_there() {
    let mut f = Fixture::new();
    let mut vault = f.vault.clone();
    for (path, key, file) in [
        (DISCORD, SecretKey::DiscordToken, FILES[0]),
        (STREAMLABS, SecretKey::StreamlabsToken, FILES[1]),
    ] {
        vault.write(key, Secret::new("previous")).unwrap();
        // A folder in the place of the file.
        std::fs::create_dir_all(f.path.with_file_name(file).join("x")).unwrap();
        assert_eq!(f.request("PUT", path, json!({"clear_token": true})).0, 500);
        assert_eq!(f.token(key).as_deref(), Some("previous"));
    }
    assert_eq!(f.status()["streamlabs"]["enabled"], false);
}

#[derive(Debug)]
struct LockedVault;
impl SecretStore for LockedVault {
    fn read(&self, _: SecretKey) -> Result<Option<Secret>, SecretStoreError> {
        Err(SecretStoreError::AccessDenied)
    }
    fn write(&mut self, _: SecretKey, _: Secret) -> Result<(), SecretStoreError> {
        panic!("must not write when the vault cannot be read")
    }
    fn delete(&mut self, _: SecretKey) -> Result<bool, SecretStoreError> {
        panic!("must not delete when the vault cannot be read")
    }
}

#[test]
fn a_locked_vault_leaves_everything_as_it_is() {
    let mut f = Fixture::new();
    let services = UserServices::detached(Box::new(LockedVault));
    f.server = Server::bind_with(0, false, f.path.clone(), services).unwrap();
    let get = f.request("GET", "/api/integrations/status", Value::Null);
    assert_eq!(get.0, 503);
    for (path, body) in [
        (DISCORD, json!({"application_id": APP_ID, "token": TOKEN})),
        (STREAMLABS, json!({"clear_token": true})),
    ] {
        let (code, answer) = f.request("PUT", path, body);
        assert_eq!(code, 503);
        assert!(!answer.to_string().contains(TOKEN));
    }
    assert_eq!(f.files(), [""; 0]);
}

#[test]
fn keys_for_both_apps_are_saved_and_simulated_without_the_apps() {
    let mut f = Fixture::new();
    f.apps.set_running(true);
    f.request("PUT", STREAMLABS, json!({}));
    f.wait_for("streamlabs", "ready");
    let discord = [
        DiscordAction::ToggleMute,
        DiscordAction::ToggleDeafen,
        DiscordAction::ToggleVoiceMode,
    ];
    let name = || "麥克風".to_string();
    let streamlabs = [
        StreamlabsAction::SwitchScene { scene: name() },
        StreamlabsAction::ToggleStream,
        StreamlabsAction::ToggleRecord,
        StreamlabsAction::ToggleSourceMute { source: name() },
    ];
    let actions = discord.map(IntegrationAction::Discord).into_iter();
    let actions = actions.chain(streamlabs.map(IntegrationAction::Streamlabs));
    for action in actions {
        let summary = match action {
            IntegrationAction::Discord(_) => "已模擬派送 Discord 動作",
            _ => "已模擬派送 Streamlabs 動作",
        };
        let action = json!(action.to_action_kind().unwrap());
        let (code, saved) = f.bind(action.clone());
        assert_eq!(code, 200);
        assert_eq!(saved["profiles"][0]["bindings"][0]["action"], action);
        let (code, event) = f.press();
        assert_eq!(code, 200);
        assert_eq!(event["outcomes"][0]["summary"], summary);

        let steps = json!({"name": "一鍵連發", "steps": [{"action": action}, {"delay_ms": 1}],
            "awaiting_import_consent": false});
        assert_eq!(f.bind(steps).0, 200);
        assert_eq!(f.press().1["steps"][0]["summary"], summary);
    }
    assert_eq!(f.apps.log(), [""; 0], "a simulation stays in this program");

    let plugin = |app: &str, action: &str, payload: Value| json!({"type": "external_plugin", "plugin_id": app, "action": action, "payload": payload});
    for bad in [
        plugin("discord", "delete_server", json!({})),
        plugin("discord", "set_input_volume", json!({"percent": 101})),
        plugin(
            "discord",
            "select_voice_channel",
            json!({"channel_id": "general"}),
        ),
        plugin("streamlabs", "switch_scene", json!({"scene": " "})),
        plugin("streamlabs", "switch_scene", json!({})),
        plugin("streamlabs", "toggle_mute", json!({})),
    ] {
        assert_eq!(f.bind(bad.clone()).0, 400, "{bad}");
        let steps =
            json!({"name": "x", "steps": [{"action": bad}], "awaiting_import_consent": false});
        assert_eq!(f.bind(steps).0, 400);
    }

    // A clean export takes the channel out, and the file has to stay usable.
    let empty = plugin("discord", "select_voice_channel", json!({"channel_id": ""}));
    assert_eq!(f.bind(empty).0, 200);
    assert_eq!(f.press().0, 422);
    f.restart();
}
