//! Starlatch as a program with a window of its own.
//!
//! The window shows the console of the engine. The engine is another program, so that the keys go
//! on working, and need no memory for a browser, while the window is closed.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod engine;
#[cfg(windows)]
mod window;

use engine::Engine;
use hub_autostart::SingleInstanceGuard;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
struct Wanted {
    engine: Engine,
    quit: bool,
}

/// `[--port 17890] [--virtual] [--quit]`
fn wanted(args: impl IntoIterator<Item = String>) -> Option<Wanted> {
    let mut wanted = Wanted {
        engine: Engine {
            port: 17890,
            native: true,
        },
        quit: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => wanted.engine.port = args.next()?.parse().ok().filter(|port| *port != 0)?,
            "--virtual" => wanted.engine.native = false,
            "--quit" => wanted.quit = true,
            _ => return None,
        }
    }
    Some(wanted)
}

/// True once no window is left. One that is only just opening is told again.
fn close_window(port: u16) -> bool {
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(15) {
        hub_win32::console_window::close(port);
        let name = hub_win32::console_window::class(port);
        if SingleInstanceGuard::acquire_named(&name).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn main() {
    let Some(Wanted { engine, quit }) = wanted(std::env::args().skip(1)) else {
        eprintln!("Usage: masterhub-window [--port 17890] [--virtual] [--quit]");
        std::process::exit(2);
    };
    let engine = engine.as_it_runs();
    engine::choose_language(engine.folder().as_deref());
    if quit {
        // Before an update and before removing the program.
        let gone = engine.quit() && close_window(engine.port);
        std::process::exit(i32::from(!gone));
    }
    #[cfg(windows)]
    window::run(engine);
    #[cfg(not(windows))]
    if let Err(trouble) = engine.make_sure() {
        eprintln!("{} {}", engine.url(), trouble.0);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn arguments() {
        let wanted = |line: &str| super::wanted(line.split_whitespace().map(String::from));
        let usual = wanted("").unwrap();
        assert!(usual.engine.native && usual.engine.port == 17890 && !usual.quit);
        assert_eq!(usual.engine.url(), "http://127.0.0.1:17890/");
        let other = wanted("--virtual --port 17896 --quit").unwrap();
        assert!(!other.engine.native && other.engine.port == 17896 && other.quit);
        for wrong in ["--port", "--port 0", "--port x", "--port 70000", "--help"] {
            assert!(wanted(wrong).is_none(), "{wrong}");
        }
    }
}
