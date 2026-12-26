//! The ways to start the daemon without a window: by itself, as at sign-in, and with the
//! PowerShell script. The script runs on Windows only.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const DAEMON: &str = env!("CARGO_BIN_EXE_hub-daemon");

/// The script looks for running daemons, so it must not meet one of another test.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn free_port() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.local_addr().unwrap().port()
}

fn request(port: u16, method: &str, path: &str, body: &str) -> Option<String> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .ok()?;
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    response.starts_with("HTTP/1.1 200").then_some(response)
}

fn is_serving(port: u16) -> bool {
    request(port, "GET", "/api/health", "").is_some()
}

fn wait_until(what: &str, is_so: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_so() {
        assert!(started.elapsed() < Duration::from_secs(20), "never {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Ends the daemon on this port, also when the test fails.
struct Running(u16);
impl Running {
    fn end(&self) {
        let shutdown = r#"{"command":"shutdown"}"#;
        if request(self.0, "POST", "/api/tray/command", shutdown).is_some() {
            wait_until("stopped", || !is_serving(self.0));
        }
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return self.end();
        }
        let _ = request(
            self.0,
            "POST",
            "/api/tray/command",
            r#"{"command":"shutdown"}"#,
        );
    }
}

#[test]
fn the_daemon_starts_as_at_sign_in_and_ends_when_asked() {
    let _alone = one_at_a_time();
    let folder = std::env::temp_dir().join(format!("masterhub sign-in {}", std::process::id()));
    let running = Running(free_port());
    let mut daemon = Command::new(DAEMON)
        .args(["--serve", "--allow-multiple-instances", "--port"])
        .arg(running.0.to_string())
        // The space has to survive.
        .arg("--config")
        .arg(folder.join("profiles.json"))
        .spawn()
        .unwrap();
    wait_until("ready", || is_serving(running.0));
    let config = request(running.0, "GET", "/api/config", "").unwrap();
    let config = config.split_once("\r\n\r\n").unwrap().1;
    request(running.0, "PUT", "/api/config", config).unwrap();
    assert!(folder.join("profiles.json").is_file());
    running.end();
    assert!(daemon.wait().unwrap().success());
    std::fs::remove_dir_all(folder).unwrap();
}

/// It has no console window of its own, but what it says can still be read.
#[test]
fn its_answers_can_be_read() {
    let answer = Command::new(DAEMON).arg("--diagnose").output().unwrap();
    assert!(answer.status.success());
    assert!(String::from_utf8_lossy(&answer.stdout).contains("privacy_scrubbed"));
    let wrong = Command::new(DAEMON).arg("--nonsense").output().unwrap();
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("--console"));
}

/// Windows PowerShell 5.1 reads a script without the mark in the code page of the computer,
/// which turns the messages into nonsense and can break the script.
#[test]
fn the_start_script_has_the_mark_of_its_encoding() {
    let script = include_bytes!("../../../scripts/start-masterhub.ps1");
    assert!(script.starts_with(b"\xef\xbb\xbf"));
}

#[cfg(windows)]
mod windows {
    use super::*;
    use hub_autostart::SingleInstanceGuard;
    use std::path::{Path, PathBuf};
    use std::process::Output;

    /// 2 has no console window, 3 has one. It stands in the header of every program.
    fn subsystem(program: &str) -> u16 {
        let bytes = std::fs::read(program).unwrap();
        let header = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
        let at = header + 0x5c;
        u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
    }

    #[test]
    fn no_black_window_opens_at_sign_in() {
        assert_eq!(subsystem(DAEMON), 2);
    }

    /// Laid out like the downloaded archive.
    struct Bundle(PathBuf);
    impl Bundle {
        fn new() -> Self {
            let folder =
                std::env::temp_dir().join(format!("masterhub bundle {}", std::process::id()));
            std::fs::create_dir_all(folder.join("scripts")).unwrap();
            std::fs::copy(
                env!("CARGO_BIN_EXE_hub-daemon"),
                folder.join("hub-daemon.exe"),
            )
            .unwrap();
            let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            std::fs::create_dir_all(folder.join("app/lang")).unwrap();
            for file in [
                "scripts/start-masterhub.ps1",
                "scripts/language.ps1",
                "app/lang/en.json",
            ] {
                std::fs::copy(from.join(file), folder.join(file)).unwrap();
            }
            Self(folder)
        }

        fn start(&self, port: u16, more: &[&str]) -> (bool, String) {
            let Output {
                status,
                stdout,
                stderr,
            } = Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(self.0.join("scripts/start-masterhub.ps1"))
                .args(["-NoBrowser", "-Port", &port.to_string()])
                .args(more)
                .env(hub_daemon::server::NO_HARDWARE, "1")
                .output()
                .unwrap();
            let shown = [stdout, stderr].concat();
            // The rest comes in the code page of the computer. The tests need ASCII only.
            (status.success(), String::from_utf8_lossy(&shown).into())
        }
    }
    impl Drop for Bundle {
        fn drop(&mut self) {
            // Windows lets go of a program a moment after it ended.
            for _ in 0..50 {
                if std::fs::remove_dir_all(&self.0).is_ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// The script makes one for each port. Removes it only while it is empty.
    fn remove_settings_folder(port: u16) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let folder = Path::new(&local).join(format!("masterhub-rs/virtual-{port}"));
            let _ = std::fs::remove_dir(folder);
        }
    }

    #[test]
    fn the_script_starts_one_daemon_and_then_opens_the_same_one() {
        let _alone = one_at_a_time();
        // On a computer in use this would find the MasterHub of the user.
        let Ok(place) = SingleInstanceGuard::acquire() else {
            return;
        };
        drop(place);
        let bundle = Bundle::new();
        let (first, second) = (Running(free_port()), Running(free_port()));
        let address = |port: u16| format!("http://127.0.0.1:{port}");

        let (worked, shown) = bundle.start(first.0, &[]);
        assert!(worked && shown.contains(&address(first.0)), "{shown}");
        assert!(is_serving(first.0));

        // The same port, and another one.
        for port in [first.0, second.0] {
            let (worked, shown) = bundle.start(port, &["-Mode", "native"]);
            assert!(worked && shown.contains(&address(first.0)), "{shown}");
        }
        assert!(!is_serving(second.0));

        let (worked, shown) = bundle.start(second.0, &["-AllowMultipleInstances"]);
        assert!(worked && shown.contains(&address(second.0)), "{shown}");
        assert!(is_serving(first.0) && is_serving(second.0));
        first.end();
        second.end();

        // Not ours, so it is neither opened nor ended.
        let stranger = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = stranger.local_addr().unwrap().port();
        let (worked, shown) = bundle.start(port, &[]);
        assert!(!worked && shown.contains(&port.to_string()), "{shown}");
        for port in [first.0, second.0, port] {
            remove_settings_folder(port);
        }
    }
}
