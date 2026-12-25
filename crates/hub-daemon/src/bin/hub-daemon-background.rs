//! Starts the `hub-daemon` next to it with the same arguments, but without a window.
//!
//! `hub-daemon` is a console program, so its answers show up in a terminal. When Windows
//! starts it at sign-in, it would open a black window, and closing that would end it. This
//! program has no window, gives none to `hub-daemon`, and ends at once.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env::consts::EXE_SUFFIX;
use std::io;
use std::process::{Command, ExitCode, Stdio};

fn main() -> ExitCode {
    // Nobody could read a message here.
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn start() -> io::Result<()> {
    let program = std::env::current_exe()?.with_file_name(format!("hub-daemon{EXE_SUFFIX}"));
    let mut daemon = Command::new(program);
    daemon
        .args(std::env::args_os().skip(1))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        daemon.creation_flags(CREATE_NO_WINDOW);
    }
    daemon.spawn().map(drop)
}
