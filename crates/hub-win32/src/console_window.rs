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
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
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
        let (text, title) = (HSTRING::from(text), HSTRING::from("Starlatch"));
        let kind = if ask {
            MB_OKCANCEL | MB_ICONINFORMATION
        } else {
            MB_OK | MB_ICONWARNING
        };
        // SAFETY: Both strings outlive the call.
        unsafe { MessageBoxW(None, &text, &title, kind | MB_SETFOREGROUND) == IDOK }
    }

    type Told = Box<dyn Fn()>;

    /// Calls `told` whenever [`close`] is asked of the window `hwnd` of this thread.
    ///
    /// The window itself listens. A message loop would miss it: while the browser part is being
    /// made, another loop inside of it takes the messages.
    pub fn on_close(hwnd: isize, told: impl Fn() + 'static) -> bool {
        let told: *mut Told = Box::into_raw(Box::new(Box::new(told)));
        // SAFETY: `told` is never freed, so it outlives the window, of which there is one.
        unsafe { SetWindowSubclass(HWND(hwnd as *mut _), Some(listen), 1, told as usize) }.as_bool()
    }

    unsafe extern "system" fn listen(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        told: usize,
    ) -> LRESULT {
        if message == CLOSE {
            // SAFETY: Made by `on_close` and never freed.
            unsafe { (*(told as *const Told))() };
            return LRESULT(0);
        }
        // SAFETY: Hands on what Windows has just given.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
}

#[cfg(windows)]
use native::allow_front;
#[cfg(windows)]
pub use native::{close, on_close, say, show};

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
