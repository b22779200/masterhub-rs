//! Lets a console program clean up when its window is closed or the user signs out.
//!
//! Windows ends the program as soon as the handler returns for those events, so the handler
//! waits, for a few seconds at most, until [`ConsoleGuard`] is dropped.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);
static CLEANED_UP: AtomicBool = AtomicBool::new(false);

/// Installed once per program, before anything that needs cleaning up. Drop it last.
pub struct ConsoleGuard(());

#[cfg(windows)]
unsafe extern "system" fn handler(event: u32) -> windows::core::BOOL {
    use windows::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    STOP.store(true, Ordering::Release);
    if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        // Closing the window, signing out, shutting down. Windows waits about five seconds.
        for _ in 0..90 {
            if CLEANED_UP.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    true.into()
}

impl ConsoleGuard {
    pub fn install() -> io::Result<Self> {
        STOP.store(false, Ordering::Release);
        CLEANED_UP.store(false, Ordering::Release);
        #[cfg(windows)]
        // SAFETY: The static callback only uses atomics and stays valid until it is removed.
        unsafe {
            windows::Win32::System::Console::SetConsoleCtrlHandler(Some(handler), true)
                .map_err(io::Error::other)?;
        }
        Ok(Self(()))
    }

    /// Becomes true when the user wants the program to end.
    pub fn stop(&self) -> &'static AtomicBool {
        &STOP
    }
}

impl Drop for ConsoleGuard {
    fn drop(&mut self) {
        CLEANED_UP.store(true, Ordering::Release);
        #[cfg(windows)]
        // SAFETY: Removes exactly the static callback installed above.
        unsafe {
            let _ = windows::Win32::System::Console::SetConsoleCtrlHandler(Some(handler), false);
        }
    }
}

/// The keyboard and the window of the user, whatever stdin and stdout are connected to.
///
/// A program that was started without a window has neither.
#[cfg(windows)]
pub struct ConsolePrompt {
    input: std::fs::File,
    output: std::fs::File,
}

#[cfg(windows)]
impl ConsolePrompt {
    pub fn open() -> io::Result<Self> {
        let open = |name| {
            let mut options = std::fs::OpenOptions::new();
            options.read(true).write(true).open(name)
        };
        Ok(Self {
            input: open("CONIN$")?,
            output: open("CONOUT$")?,
        })
    }

    pub fn print(&mut self, text: &str) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{Foundation::HANDLE, System::Console::WriteConsoleW};
        let text: Vec<u16> = text.replace('\n', "\r\n").encode_utf16().collect();
        // SAFETY: The handle is open for the call and the text is passed with its length.
        unsafe { WriteConsoleW(HANDLE(self.output.as_raw_handle()), &text, None, None) }
            .map_err(io::Error::other)
    }

    /// One line that is typed after this call. `None` when nobody types one in time.
    ///
    /// After `None` a thread still waits for the line, so the program should end.
    pub fn read_line(&mut self, timeout: std::time::Duration) -> io::Result<Option<String>> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Console::{
            FlushConsoleInputBuffer, ReadConsoleW, SetConsoleMode, ENABLE_ECHO_INPUT,
            ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT,
        };
        let mode = ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT;
        let input = HANDLE(self.input.as_raw_handle());
        // SAFETY: The handle is open for both calls.
        unsafe {
            SetConsoleMode(input, mode).map_err(io::Error::other)?;
            FlushConsoleInputBuffer(input).map_err(io::Error::other)?;
        }
        let input = self.input.try_clone()?;
        let (send, line) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut buffer, mut read) = ([0u16; 64], 0u32);
            // SAFETY: The buffer and its length belong together and outlive the call.
            let result = unsafe {
                ReadConsoleW(
                    HANDLE(input.as_raw_handle()),
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut read,
                    None,
                )
            };
            let line = String::from_utf16_lossy(&buffer[..read as usize]);
            let _ = send.send(result.map(|()| line).map_err(io::Error::other));
        });
        line.recv_timeout(timeout).ok().transpose()
    }
}
