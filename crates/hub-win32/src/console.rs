//! Lets a program clean up when its window is closed or the Windows session ends.
//!
//! Closing the console window arrives as a console event. Signing out and shutting down do
//! not: Windows sends those events only to programs that have not loaded `user32.dll`, and this
//! project needs it for hotkeys. Such a program gets `WM_ENDSESSION`, whether it has a console
//! or not, but only in a top-level window. So the guard has a hidden one on its own thread.
//!
//! `taskkill` without `/F` and other programs that ask politely send `WM_CLOSE` to the windows of
//! the program. That ends it too, and nobody waits for the answer.
//!
//! Windows ends the program as soon as either is answered, so the answer waits, for a few
//! seconds at most, until [`ConsoleGuard`] is dropped.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);
static CLEANED_UP: AtomicBool = AtomicBool::new(false);

/// Installed once per program, before anything that needs cleaning up. Drop it last.
pub struct ConsoleGuard {
    #[cfg(windows)]
    _session: Option<session::Window>,
}

/// Asks the program to end and waits until it has cleaned up. Windows waits about five seconds.
#[cfg(windows)]
fn end_and_wait() {
    ask_to_end();
    for _ in 0..90 {
        if CLEANED_UP.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[cfg(windows)]
pub(crate) fn ask_to_end() {
    STOP.store(true, Ordering::Release);
    // An open menu would keep its thread from noticing.
    crate::tray_win32::close_menu();
}

#[cfg(windows)]
unsafe extern "system" fn handler(event: u32) -> windows::core::BOOL {
    use windows::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    if matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        ask_to_end();
    } else {
        end_and_wait();
    }
    true.into()
}

/// Lets a program without a console window write to the terminal it was started from, and hear
/// Ctrl+C there. Output that goes to a file or another program is left alone.
pub fn use_terminal() {
    #[cfg(windows)]
    // SAFETY: Takes a constant. Without a terminal, or with one already, nothing changes.
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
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
        Ok(Self {
            // Without a desktop there is no window, and no session to end either.
            #[cfg(windows)]
            _session: session::Window::open(),
        })
    }

    /// Becomes true when the user wants the program to end, or Windows does.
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

#[cfg(windows)]
pub use session::{imitate_session_end, imitate_tray_click};

#[cfg(windows)]
mod session {
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const CLASS: PCWSTR = w!("MasterhubSessionEnd");
    /// From the guard itself, when it is dropped.
    const GUARD_GONE: u32 = WM_APP + 1;

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            // Another program may still stop it, so nothing is given back yet.
            WM_QUERYENDSESSION => LRESULT(1),
            WM_ENDSESSION => {
                if wp.0 != 0 {
                    super::end_and_wait();
                }
                LRESULT(0)
            }
            // The window stays, to hear of the end of the session until everything is cleaned up.
            WM_CLOSE => {
                super::ask_to_end();
                LRESULT(0)
            }
            GUARD_GONE => {
                // SAFETY: Runs on the thread that owns the window.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: Ends the message loop of this thread, which owns the window.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            // SAFETY: All other messages use the standard window procedure.
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }

    /// Hidden and never shown. A message-only window would not hear of the end of the session.
    pub(super) struct Window {
        hwnd: usize,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Window {
        pub fn open() -> Option<Self> {
            let (send, opened) = std::sync::mpsc::channel();
            let thread = std::thread::Builder::new()
                .name("session-end".into())
                .stack_size(256 * 1024)
                .spawn(move || {
                    let hwnd = create();
                    let _ = send.send(hwnd.map(|hwnd| hwnd.0 as usize));
                    if hwnd.is_some() {
                        let mut msg = MSG::default();
                        // SAFETY: Pumps the messages of this thread until WM_DESTROY.
                        unsafe {
                            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                                DispatchMessageW(&msg);
                            }
                        }
                    }
                })
                .ok()?;
            let hwnd = opened.recv().ok()??;
            Some(Self {
                hwnd,
                thread: Some(thread),
            })
        }
    }

    fn create() -> Option<HWND> {
        // SAFETY: Static class and procedure; the window belongs to the calling thread.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).ok()?.0);
            // Fails harmlessly when an earlier guard has registered it.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            });
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("Masterhub"),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )
            .ok()
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            // SAFETY: Asks the owning thread to destroy the window.
            let asked = unsafe {
                PostMessageW(
                    Some(HWND(self.hwnd as *mut _)),
                    GUARD_GONE,
                    WPARAM(0),
                    LPARAM(0),
                )
            };
            if let (Ok(()), Some(thread)) = (asked, self.thread.take()) {
                let _ = thread.join();
            }
        }
    }

    const TRAY: &str = "MasterhubNativeTray";

    /// The windows of this project in one process, with their classes.
    fn windows_of(process: u32) -> Vec<(HWND, String)> {
        struct Search {
            process: u32,
            found: Vec<(HWND, String)>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, search: LPARAM) -> BOOL {
            // SAFETY: The pointer is the `Search` below, which outlives the enumeration.
            unsafe {
                let search = &mut *(search.0 as *mut Search);
                let mut owner = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut owner));
                let mut class = [0; 64];
                let length = GetClassNameW(hwnd, &mut class) as usize;
                let class = String::from_utf16_lossy(&class[..length]);
                if owner == search.process && (class == TRAY || class == "MasterhubSessionEnd") {
                    search.found.push((hwnd, class));
                }
            }
            true.into()
        }
        let mut search = Search {
            process,
            found: Vec::new(),
        };
        // SAFETY: The callback only runs during this call.
        unsafe {
            let _ = EnumWindows(Some(visit), LPARAM(&raw mut search as isize));
        }
        search.found
    }

    /// For tests: opens the menu of the tray icon of one process, as a right click does.
    pub fn imitate_tray_click(process: u32) -> bool {
        let windows = windows_of(process);
        let icon = windows.iter().find(|(_, class)| class == TRAY);
        icon.is_some_and(|(hwnd, _)| crate::tray_win32::click(*hwnd))
    }

    /// For tests: sends the windows of one process what Windows sends when the session ends, or
    /// when that was cancelled. Ends nothing by itself. Returns how many windows answered.
    ///
    /// Only windows of this project are asked.
    pub fn imitate_session_end(process: u32, cancelled: bool) -> usize {
        let windows = windows_of(process);
        let ask = |hwnd: &HWND, message, ending: bool| {
            let mut answer = 0;
            // SAFETY: Plain messages without pointers, and the wait has a limit.
            let sent = unsafe {
                SendMessageTimeoutW(
                    *hwnd,
                    message,
                    WPARAM(ending.into()),
                    LPARAM(0),
                    SMTO_NORMAL,
                    10_000,
                    Some(&mut answer),
                )
            };
            (sent.0 != 0).then_some(answer)
        };
        let mut agreed = 0;
        for (window, _) in &windows {
            agreed += usize::from(ask(window, WM_QUERYENDSESSION, false) == Some(1));
        }
        for (window, _) in &windows {
            ask(window, WM_ENDSESSION, !cancelled);
        }
        agreed
    }

    #[cfg(test)]
    mod tests {
        use super::super::*;
        use std::time::{Duration, Instant};

        #[test]
        fn the_end_of_the_session_waits_for_the_cleaning_up_but_not_forever() {
            let me = std::process::id();
            let guard = ConsoleGuard::install().unwrap();
            assert_eq!(imitate_session_end(me, true), 1);
            assert!(!guard.stop().load(Ordering::Acquire));

            let user = std::thread::spawn(move || {
                while !guard.stop().load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                std::thread::sleep(Duration::from_millis(300));
                drop(guard);
            });
            let started = Instant::now();
            assert_eq!(imitate_session_end(me, false), 1);
            assert!(CLEANED_UP.load(Ordering::Acquire));
            assert!((300..3000).contains(&started.elapsed().as_millis()));
            user.join().unwrap();
            // The window is gone, and another guard can open one again.
            assert_eq!(imitate_session_end(me, true), 0);

            // Nobody cleans up: the answer still comes before Windows loses its patience.
            let guard = ConsoleGuard::install().unwrap();
            let started = Instant::now();
            assert_eq!(imitate_session_end(me, false), 1);
            assert!((4000..5000).contains(&started.elapsed().as_millis()));
            drop(guard);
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
