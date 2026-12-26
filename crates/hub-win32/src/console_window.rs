//! The window of the console, which is a program of its own beside the engine.
//!
//! The engine opens it from its icon and closes it when it ends. One window for each port.

use std::io;
use std::path::PathBuf;

/// Not `masterhub.exe`: that is the vendor's, and the engine keeps away from the modules while it runs.
pub const PROGRAM: &str = "masterhub-window.exe";

/// The window class, by which other programs of ours find the window.
pub fn class(port: u16) -> String {
    format!("MasterhubConsole-{port}")
}

/// The program, if it lies beside this one.
pub fn program() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?.with_file_name(PROGRAM);
    path.is_file().then_some(path)
}

/// Opens the window, or brings it to the front.
pub fn open(port: u16) -> io::Result<()> {
    if show(port) {
        return Ok(());
    }
    let program = program().ok_or(io::ErrorKind::NotFound)?;
    let child = std::process::Command::new(program)
        .args(["--port", &port.to_string()])
        .spawn()?;
    allow_front(child.id());
    Ok(())
}

#[cfg(windows)]
mod native {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// Posted to the window: the engine ends, so there is nothing left to show.
    pub const CLOSE: u32 = WM_APP + 0x51;

    fn find(port: u16) -> Option<HWND> {
        let class = HSTRING::from(super::class(port));
        // SAFETY: The string outlives the call.
        unsafe { FindWindowW(&class, PCWSTR::null()) }.ok()
    }

    /// Brings an open window to the front. False without one.
    pub fn show(port: u16) -> bool {
        let Some(hwnd) = find(port) else {
            return false;
        };
        // SAFETY: Only shows a window; one that is gone meanwhile is an error only.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        true
    }

    pub fn close(port: u16) {
        if let Some(hwnd) = find(port) {
            // SAFETY: A private message without pointers.
            unsafe {
                let _ = PostMessageW(Some(hwnd), CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub(super) fn allow_front(program: u32) {
        // SAFETY: Takes a number. Windows may refuse, then the window blinks in the taskbar.
        unsafe {
            let _ = AllowSetForegroundWindow(program);
        }
    }

    /// Says something before there is a window. With `ask`, tells whether the answer was OK.
    pub fn say(text: &str, ask: bool) -> bool {
        let (text, title) = (HSTRING::from(text), HSTRING::from("MasterHub"));
        let kind = if ask {
            MB_OKCANCEL | MB_ICONINFORMATION
        } else {
            MB_OK | MB_ICONWARNING
        };
        // SAFETY: Both strings outlive the call.
        unsafe { MessageBoxW(None, &text, &title, kind | MB_SETFOREGROUND) == IDOK }
    }

    /// Whether this is [`CLOSE`]. `msg` comes from the message loop of the caller.
    ///
    /// # Safety
    /// `msg` has to point to a `MSG`.
    pub unsafe fn is_close(msg: *const std::ffi::c_void) -> bool {
        // SAFETY: See above.
        unsafe { (*msg.cast::<MSG>()).message == CLOSE }
    }
}

#[cfg(windows)]
use native::allow_front;
#[cfg(windows)]
pub use native::{close, is_close, say, show};

#[cfg(not(windows))]
mod elsewhere {
    pub fn show(_: u16) -> bool {
        false
    }
    pub fn close(_: u16) {}
    pub(super) fn allow_front(_: u32) {}
}
#[cfg(not(windows))]
use elsewhere::allow_front;
#[cfg(not(windows))]
pub use elsewhere::{close, show};

#[cfg(test)]
mod tests {
    #[test]
    fn is_not_mistaken_for_the_software_of_the_vendor() {
        assert!(!["masterhub.exe", "mhdaemon.exe", "masterplus.exe"].contains(&super::PROGRAM));
        assert_ne!(super::class(17890), super::class(17891));
    }
}
