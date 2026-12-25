//! Console callbacks request shutdown; cleanup always runs on the server thread.
use std::io;
use std::sync::atomic::AtomicBool;

pub(crate) static STOP: AtomicBool = AtomicBool::new(false);
pub(crate) struct ConsoleShutdown;

#[cfg(windows)]
unsafe extern "system" fn handler(event: u32) -> windows::core::BOOL {
    use windows::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    if matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        STOP.store(true, std::sync::atomic::Ordering::Release);
        true.into()
    } else {
        false.into()
    }
}

impl ConsoleShutdown {
    pub(crate) fn install() -> io::Result<Self> {
        STOP.store(false, std::sync::atomic::Ordering::Release);
        #[cfg(windows)]
        // SAFETY: Static callback only stores an atomic flag and stays valid until removed.
        unsafe {
            windows::Win32::System::Console::SetConsoleCtrlHandler(Some(handler), true)
                .map_err(io::Error::other)?;
        }
        Ok(Self)
    }
}

impl Drop for ConsoleShutdown {
    fn drop(&mut self) {
        #[cfg(windows)]
        // SAFETY: Removes exactly the static callback installed above.
        unsafe {
            let _ = windows::Win32::System::Console::SetConsoleCtrlHandler(Some(handler), false);
        }
    }
}
