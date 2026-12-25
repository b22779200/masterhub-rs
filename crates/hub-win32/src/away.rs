//! Tells when nobody sits at the computer: the session is locked, the computer goes to sleep or
//! Windows has switched its screens off.
//!
//! It only listens. Nothing here locks anything, sends the computer to sleep or keeps it awake.

/// Listens until it is dropped.
pub struct AwayWatcher {
    #[cfg(windows)]
    _window: window::Window,
}

impl AwayWatcher {
    /// `changed` hears on a thread of its own whether nobody is there. Windows waits for it about
    /// two seconds before the computer sleeps. `None` without a desktop.
    #[cfg_attr(not(windows), allow(unused_variables))]
    pub fn start(changed: impl FnMut(bool) + Send + 'static) -> Option<Self> {
        #[cfg(windows)]
        {
            let _window = window::Window::open(Box::new(changed))?;
            Some(Self { _window })
        }
        #[cfg(not(windows))]
        None
    }
}

#[cfg(windows)]
mod window {
    use std::cell::RefCell;
    use std::thread::JoinHandle;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const CLASS: PCWSTR = w!("MasterhubAway");
    const GONE: u32 = WM_APP + 1;
    type Changed = Box<dyn FnMut(bool) + Send>;

    #[derive(Default)]
    struct State {
        locked: bool,
        asleep: bool,
        screens_off: bool,
        told: bool,
        changed: Option<Changed>,
    }
    thread_local! {
        static STATE: RefCell<State> = RefCell::default();
    }

    /// What one message says, and the news if that changes anything.
    fn hear(message: u32, word: usize, display: Option<u8>) {
        STATE.with(|state| {
            // Not again while the listener is busy with the last news.
            let Ok(mut state) = state.try_borrow_mut() else {
                return;
            };
            match (message, word as u32) {
                (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => state.locked = true,
                (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => state.locked = false,
                (WM_POWERBROADCAST, PBT_APMSUSPEND) => state.asleep = true,
                (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) => {
                    state.asleep = false;
                }
                // 0 off, 1 on, 2 dimmed.
                (WM_POWERBROADCAST, PBT_POWERSETTINGCHANGE) => match display {
                    Some(level) => state.screens_off = level == 0,
                    None => return,
                },
                _ => return,
            }
            let away = state.locked || state.asleep || state.screens_off;
            if away != state.told {
                state.told = away;
                if let Some(changed) = &mut state.changed {
                    changed(away);
                }
            }
        });
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_WTSSESSION_CHANGE => {
                hear(msg, wp.0, None);
                LRESULT(0)
            }
            WM_POWERBROADCAST => {
                let mut display = None;
                if wp.0 as u32 == PBT_POWERSETTINGCHANGE && lp.0 != 0 {
                    // SAFETY: Windows passes this structure with this message, for its duration.
                    let setting = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
                    if setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE && setting.DataLength > 0
                    {
                        display = Some(setting.Data[0]);
                    }
                }
                hear(msg, wp.0, display);
                LRESULT(1)
            }
            GONE => {
                // SAFETY: Runs on the thread that owns the window.
                unsafe {
                    let _ = WTSUnRegisterSessionNotification(hwnd);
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

    /// Hidden and never shown. A message-only window would not hear that the computer sleeps.
    pub(super) struct Window {
        hwnd: usize,
        thread: Option<JoinHandle<()>>,
    }
    impl Window {
        pub fn open(changed: Changed) -> Option<Self> {
            let (send, opened) = std::sync::mpsc::channel();
            let thread = std::thread::Builder::new()
                .name("away".into())
                .stack_size(256 * 1024)
                .spawn(move || {
                    STATE.with(|state| state.borrow_mut().changed = Some(changed));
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
        #[cfg(test)]
        pub fn hwnd(&self) -> HWND {
            HWND(self.hwnd as *mut _)
        }
    }

    fn create() -> Option<HWND> {
        // SAFETY: Static class and procedure; the window belongs to the calling thread. Both
        // notifications end with the window.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).ok()?.0);
            // Fails harmlessly when an earlier one has registered it.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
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
            .ok()?;
            // One of them is still better than none.
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            let _ = RegisterPowerSettingNotification(
                HANDLE(hwnd.0),
                &GUID_CONSOLE_DISPLAY_STATE,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            );
            Some(hwnd)
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            let hwnd = Some(HWND(self.hwnd as *mut _));
            // SAFETY: Asks the owning thread to destroy the window.
            let asked = unsafe { PostMessageW(hwnd, GONE, WPARAM(0), LPARAM(0)) };
            if let (Ok(()), Some(thread)) = (asked, self.thread.take()) {
                let _ = thread.join();
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::Duration;

        /// The messages go to the window of this test only: nothing is locked and nothing sleeps.
        #[test]
        fn locking_and_sleeping_are_told_once_and_so_is_coming_back() {
            let (send, told) = std::sync::mpsc::channel();
            let window = Window::open(Box::new(move |away| {
                let _ = send.send(away);
            }))
            .unwrap();
            let say = |message, word: u32| {
                // SAFETY: A message without pointers to a window of this process.
                unsafe {
                    SendMessageW(
                        window.hwnd(),
                        message,
                        Some(WPARAM(word as usize)),
                        Some(LPARAM(0)),
                    )
                };
            };
            let news = || told.recv_timeout(Duration::from_millis(100)).ok();
            // Whether the screens of this computer are on now is not part of the test.
            while news().is_some() {}
            say(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK);
            let already_off = news().is_none();
            say(WM_POWERBROADCAST, PBT_APMSUSPEND);
            say(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC);
            say(WM_POWERBROADCAST, PBT_APMRESUMESUSPEND);
            assert_eq!(news(), None, "still locked");
            say(WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK);
            if !already_off {
                assert_eq!(news(), Some(false));
            }
            assert_eq!(news(), None);
        }
    }
}
