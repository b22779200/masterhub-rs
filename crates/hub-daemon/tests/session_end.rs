//! Signing out and shutting down, imitated by the messages that Windows sends to the windows of
//! a program. No session is ended, and only simulated modules are used.
#![cfg(windows)]
use hub_cmh::{CmhTransport, ModuleKind, Options, Simulator};
use hub_daemon::server::{Server, UserServices, NO_HARDWARE};
use hub_integrations::MemorySecretStore;
use hub_win32::console::{imitate_session_end, imitate_tray_click, ConsoleGuard};
use std::io::Write;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

fn eventually(what: &str, mut is_so: impl FnMut() -> bool) {
    let started = Instant::now();
    while !is_so() {
        assert!(started.elapsed() < Duration::from_secs(15), "never {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("masterhub-session-{name}-{}", std::process::id()))
}

/// The guard, the server and the transport are the real ones, only the modules are not.
#[test]
fn the_screens_are_given_back_even_while_the_server_is_busy() {
    let bus = Simulator::new();
    let keys = bus.plug(ModuleKind::Keys15, "PRIVATE-1");
    let dial = bus.plug(ModuleKind::DialDisplay, "PRIVATE-2");
    let options = Options {
        take_control: true,
        raw_reports: false,
    };
    let hub = CmhTransport::simulated(bus.clone(), || false, options).unwrap();
    let services = UserServices {
        hid: Box::new(move || Box::new(hub.clone())),
        ..UserServices::detached(Box::new(MemorySecretStore::new()))
    };
    let folder = folder("busy");
    let guard = ConsoleGuard::install().unwrap();
    let mut server = Server::bind_with(0, true, folder.join("profiles.json"), services).unwrap();
    let address = server.local_addr().unwrap();
    std::thread::scope(|scope| {
        let serving = scope.spawn(move || {
            server.serve_until(guard.stop()).unwrap();
            drop(server);
            drop(guard);
        });
        eventually("under control", || {
            keys.in_software_mode() && dial.in_software_mode()
        });
        // Cancelled by another program: everything goes on.
        assert_eq!(imitate_session_end(std::process::id(), true), 1);
        std::thread::sleep(Duration::from_millis(200));
        assert!(keys.in_software_mode() && !serving.is_finished());

        // The server waits for the rest of this request for two seconds.
        let mut slow = TcpStream::connect(address).unwrap();
        slow.write_all(b"GET /api/health HTTP/1.1\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let started = Instant::now();
        let screens = [&keys, &dial];
        let given_back = scope.spawn(move || {
            eventually("given back", || {
                screens.iter().all(|screen| !screen.in_software_mode())
            });
            assert!(started.elapsed() < Duration::from_millis(1500));
        });
        assert_eq!(imitate_session_end(std::process::id(), false), 1);
        // Windows may end the program from here on.
        assert!(!keys.in_software_mode() && !dial.in_software_mode());
        assert!(started.elapsed() < Duration::from_secs(5));
        given_back.join().unwrap();
        drop(slow);
    });
    let _ = std::fs::remove_dir_all(folder);
}

struct Daemon(Child, PathBuf);
impl Daemon {
    /// As `hub-daemon-background` starts it.
    fn start(name: &str, tray: bool) -> Self {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = port.local_addr().unwrap().port();
        let folder = folder(name);
        let mut command = Command::new(env!("CARGO_BIN_EXE_hub-daemon"));
        command
            .args(["--serve", "--mode", "native", "--allow-multiple-instances"])
            .args(["--port", &port.to_string(), "--config"])
            .arg(folder.join("profiles.json"))
            .env(NO_HARDWARE, "1")
            .creation_flags(CREATE_NO_WINDOW);
        if tray {
            command.arg("--tray");
        }
        let daemon = Self(command.spawn().unwrap(), folder);
        eventually("serving", || {
            TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok()
        });
        daemon
    }
}
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

#[test]
fn a_daemon_without_a_console_window_ends_with_the_session() {
    for (name, tray, windows) in [("headless", false, 1), ("tray", true, 2)] {
        let mut daemon = Daemon::start(name, tray);
        let id = daemon.0.id();
        eventually("listening for the session", || {
            imitate_session_end(id, true) == windows
        });
        assert!(daemon.0.try_wait().unwrap().is_none(), "{name}");
        let started = Instant::now();
        imitate_session_end(id, false);
        assert!(started.elapsed() < Duration::from_secs(5), "{name}");
        eventually("ended by itself", || daemon.0.try_wait().unwrap().is_some());
        assert!(daemon.0.try_wait().unwrap().unwrap().success(), "{name}");
    }
}

/// The menu takes the focus away from whoever uses the computer, so only where nobody does.
#[test]
fn an_open_tray_menu_does_not_hold_up_the_end() {
    if std::env::var_os("CI").is_none() {
        return;
    }
    let mut daemon = Daemon::start("menu", true);
    let id = daemon.0.id();
    eventually("ready", || imitate_session_end(id, true) == 2);
    assert!(imitate_tray_click(id));
    std::thread::sleep(Duration::from_secs(1));
    assert!(daemon.0.try_wait().unwrap().is_none());
    let started = Instant::now();
    imitate_session_end(id, false);
    assert!(started.elapsed() < Duration::from_secs(3));
    eventually("ended by itself", || daemon.0.try_wait().unwrap().is_some());
}
