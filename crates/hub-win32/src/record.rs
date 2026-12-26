//! Listens to the keyboard and the mouse while the user records a sequence, in whatever window.
//!
//! It runs only from an explicit start until the stop, five minutes at most, and all that time a
//! red sign at the top of the screen says so. What was heard stays in memory; nothing here writes
//! or sends it anywhere.
use hub_actions::MouseButton;
use serde::Serialize;

pub const LONGEST_SECONDS: u64 = 300;
pub const MOST_EVENTS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Heard {
    /// Milliseconds since the start.
    pub at: u64,
    #[serde(flatten)]
    pub what: What,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    Key {
        name: String,
        down: bool,
    },
    Button {
        button: MouseButton,
        down: bool,
        x: i32,
        y: i32,
    },
    Wheel {
        notches: i32,
        x: i32,
        y: i32,
    },
}

/// Why it ended without being told to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    /// With the keys or the sign that are there for it.
    ByUser,
    TooLong,
    TooMany,
}

#[derive(Debug, Default)]
pub struct Heap {
    pub events: Vec<Heard>,
    pub ended: Option<Ended>,
}

#[cfg(windows)]
pub use windows_side::Recorder;

#[cfg(windows)]
mod windows_side {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::sync::{mpsc, Arc, Mutex, PoisonError};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const CLASS: PCWSTR = w!("MasterhubRecording");
    const F12: u32 = 0x7B;

    struct State {
        heap: Arc<Mutex<Heap>>,
        started: Instant,
        mouse: bool,
        /// Whether what programs send counts too. For tests.
        injected: bool,
        down: HashSet<u32>,
        sign: HWND,
    }
    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    fn end(state: &State, why: Ended) {
        let mut heap = state.heap.lock().unwrap_or_else(PoisonError::into_inner);
        heap.ended.get_or_insert(why);
        // SAFETY: only leaves a message for this thread.
        unsafe { PostQuitMessage(0) };
    }
    fn note(state: &State, what: What) {
        let at = state.started.elapsed();
        let mut heap = state.heap.lock().unwrap_or_else(PoisonError::into_inner);
        if heap.ended.is_some() {
            return;
        }
        let at = at.as_millis() as u64;
        heap.events.push(Heard { at, what });
        if heap.events.len() >= MOST_EVENTS {
            drop(heap);
            end(state, Ended::TooMany);
        }
    }

    unsafe extern "system" fn on_key(code: i32, word: WPARAM, long: LPARAM) -> LRESULT {
        let mut mine = false;
        if code == HC_ACTION as i32 {
            // SAFETY: for this code Windows passes such a structure.
            let key = unsafe { &*(long.0 as *const KBDLLHOOKSTRUCT) };
            let down = matches!(word.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            STATE.with(|state| {
                let Ok(mut state) = state.try_borrow_mut() else {
                    return;
                };
                let Some(state) = state.as_mut() else { return };
                if key.flags.contains(LLKHF_INJECTED) && !state.injected {
                    return;
                }
                let control = [0x11, 0xA2, 0xA3];
                if down && key.vkCode == F12 && control.iter().any(|vk| state.down.contains(vk)) {
                    mine = true;
                    return end(state, Ended::ByUser);
                }
                // A key that is held repeats itself, and one that was down before is not ours.
                let new = if down {
                    state.down.insert(key.vkCode)
                } else {
                    state.down.remove(&key.vkCode)
                };
                if let (true, Some(name)) = (new, crate::keys::vk_to_key_name(key.vkCode as u16)) {
                    note(state, What::Key { name, down });
                }
            });
        }
        if mine {
            return LRESULT(1);
        }
        // SAFETY: passes on what came in.
        unsafe { CallNextHookEx(None, code, word, long) }
    }

    unsafe extern "system" fn on_mouse(code: i32, word: WPARAM, long: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && word.0 as u32 != WM_MOUSEMOVE {
            // SAFETY: for this code Windows passes such a structure.
            let mouse = unsafe { &*(long.0 as *const MSLLHOOKSTRUCT) };
            let POINT { x, y } = mouse.pt;
            let high = (mouse.mouseData >> 16) as i16;
            let side = if high == 1 {
                MouseButton::Back
            } else {
                MouseButton::Forward
            };
            let button = |button, down| Some(What::Button { button, down, x, y });
            let what = match word.0 as u32 {
                WM_LBUTTONDOWN => button(MouseButton::Left, true),
                WM_LBUTTONUP => button(MouseButton::Left, false),
                WM_RBUTTONDOWN => button(MouseButton::Right, true),
                WM_RBUTTONUP => button(MouseButton::Right, false),
                WM_MBUTTONDOWN => button(MouseButton::Middle, true),
                WM_MBUTTONUP => button(MouseButton::Middle, false),
                WM_XBUTTONDOWN => button(side, true),
                WM_XBUTTONUP => button(side, false),
                WM_MOUSEWHEEL => {
                    let notches = i32::from(high) / 120;
                    (notches != 0).then_some(What::Wheel { notches, x, y })
                }
                _ => None,
            };
            STATE.with(|state| {
                let Ok(state) = state.try_borrow() else {
                    return;
                };
                let Some(state) = state.as_ref() else { return };
                let own = mouse.flags & LLMHF_INJECTED == 0 || state.injected;
                // SAFETY: only asks which window is there.
                let on_sign = unsafe { WindowFromPoint(mouse.pt) } == state.sign;
                if let (true, true, false, Some(what)) = (state.mouse, own, on_sign, what) {
                    note(state, what);
                }
            });
        }
        // SAFETY: passes on what came in.
        unsafe { CallNextHookEx(None, code, word, long) }
    }

    unsafe extern "system" fn on_message(
        window: HWND,
        message: u32,
        word: WPARAM,
        long: LPARAM,
    ) -> LRESULT {
        match message {
            WM_LBUTTONDOWN | WM_TIMER => {
                STATE.with(|state| {
                    let Ok(state) = state.try_borrow() else {
                        return;
                    };
                    let Some(state) = state.as_ref() else { return };
                    if message == WM_LBUTTONDOWN {
                        end(state, Ended::ByUser);
                    } else if state.started.elapsed() >= Duration::from_secs(LONGEST_SECONDS) {
                        end(state, Ended::TooLong);
                    }
                });
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_PAINT => {
                // SAFETY: the usual way to paint a window of one's own; everything that is made
                // is deleted again.
                unsafe {
                    let mut paint = PAINTSTRUCT::default();
                    let device = BeginPaint(window, &mut paint);
                    let mut area = Default::default();
                    let _ = GetClientRect(window, &mut area);
                    let red = CreateSolidBrush(COLORREF(0x002B1FC4));
                    FillRect(device, &area, red);
                    let _ = DeleteObject(red.into());
                    let font = CreateFontW(
                        -(area.bottom * 4 / 10),
                        0,
                        0,
                        0,
                        700,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        CLEARTYPE_QUALITY,
                        0,
                        &windows::core::HSTRING::from(crate::text::font_name()),
                    );
                    let before = SelectObject(device, font.into());
                    SetBkMode(device, TRANSPARENT);
                    SetTextColor(device, COLORREF(0x00FFFFFF));
                    let mut text: Vec<u16> = hub_lang::tr("● 正在錄製　按 Ctrl + F12 或點這裡停止")
                        .encode_utf16()
                        .collect();
                    let how = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
                    DrawTextW(device, &mut text, &mut area, how);
                    SelectObject(device, before);
                    let _ = DeleteObject(font.into());
                    let _ = EndPaint(window, &paint);
                }
                LRESULT(0)
            }
            // SAFETY: passes on what came in.
            _ => unsafe { DefWindowProcW(window, message, word, long) },
        }
    }

    fn open_sign() -> Option<HWND> {
        // SAFETY: the texts are constant, the procedure has the right shape, and the window is
        // destroyed by the thread that has made it.
        unsafe {
            let program = HINSTANCE(GetModuleHandleW(None).ok()?.0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(on_message),
                hInstance: program,
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_HAND).ok()?,
                ..Default::default()
            };
            // Fails if it is there already, which is fine.
            RegisterClassW(&class);
            let scale = GetDpiForSystem() as i32;
            let (width, height) = (470 * scale / 96, 44 * scale / 96);
            let left = (GetSystemMetrics(SM_CXSCREEN) - width) / 2;
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                &windows::core::HSTRING::from(hub_lang::tr("Starlatch 正在錄製")),
                WS_POPUP,
                left,
                0,
                width,
                height,
                None,
                None,
                Some(program),
                None,
            )
            .ok()?;
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(window);
            SetTimer(Some(window), 1, 500, None);
            Some(window)
        }
    }

    fn listen(state: State, ready: &mpsc::Sender<Option<u32>>) {
        crate::input::count_real_pixels();
        let mouse = state.mouse;
        // Without the sign there is no recording.
        let Some(sign) = open_sign() else {
            let _ = ready.send(None);
            return;
        };
        STATE.set(Some(State { sign, ..state }));
        // SAFETY: both procedures live as long as the program, and the hooks and the window are
        // removed by the thread that has made them, before it ends.
        unsafe {
            let program = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
            let keys = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), program, 0);
            let clicks = mouse.then(|| SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), program, 0));
            let listens = keys.is_ok() && clicks.as_ref().is_none_or(Result::is_ok);
            let _ = ready.send(listens.then(|| GetCurrentThreadId()));
            let mut message = MSG::default();
            while listens && GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
            for hook in [Some(keys), clicks].into_iter().flatten().flatten() {
                let _ = UnhookWindowsHookEx(hook);
            }
            STATE.set(None);
            let _ = DestroyWindow(sign);
        }
    }

    /// Listens until it is dropped or ends by itself.
    pub struct Recorder {
        heap: Arc<Mutex<Heap>>,
        thread: Option<JoinHandle<()>>,
        number: u32,
    }
    impl Recorder {
        pub fn start(mouse: bool) -> Option<Self> {
            Self::open(mouse, false)
        }
        pub(super) fn open(mouse: bool, injected: bool) -> Option<Self> {
            let heap = Arc::new(Mutex::new(Heap::default()));
            let (send, ready) = mpsc::channel();
            let state = State {
                heap: Arc::clone(&heap),
                started: Instant::now(),
                mouse,
                injected,
                down: HashSet::new(),
                sign: HWND::default(),
            };
            let state = SendState(state);
            let thread = std::thread::Builder::new().name("recorder".into());
            let thread = thread.spawn(move || {
                let state = state;
                listen(state.0, &send);
            });
            let thread = Some(thread.ok()?);
            let number = ready.recv().ok()??;
            Some(Self {
                heap,
                thread,
                number,
            })
        }
        /// How many events there are, and whether it has ended.
        pub fn look(&self) -> (usize, Option<Ended>) {
            let heap = self.heap.lock().unwrap_or_else(PoisonError::into_inner);
            (heap.events.len(), heap.ended)
        }
        pub fn stop(mut self) -> Heap {
            self.quit();
            let mut heap = self.heap.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *heap)
        }
        fn quit(&mut self) {
            if let Some(thread) = self.thread.take() {
                // SAFETY: only leaves a message; a thread that is gone gets none.
                unsafe {
                    let _ = PostThreadMessageW(self.number, WM_QUIT, WPARAM(0), LPARAM(0));
                }
                let _ = thread.join();
            }
        }
    }
    impl Drop for Recorder {
        fn drop(&mut self) {
            self.quit();
        }
    }
    /// The handle in it is empty until the thread has made its own window.
    struct SendState(State);
    // SAFETY: see above; everything else in it can be sent.
    unsafe impl Send for SendState {}
}

#[cfg(not(windows))]
pub struct Recorder;
#[cfg(not(windows))]
impl Recorder {
    pub fn start(_: bool) -> Option<Self> {
        None
    }
    pub fn look(&self) -> (usize, Option<Ended>) {
        (0, None)
    }
    pub fn stop(self) -> Heap {
        Heap::default()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use hub_actions::InputStep;
    use std::time::Duration;

    /// Uses F24, which no keyboard has and no program waits for. Needs a desktop and shows the
    /// sign for a moment, so it only runs when it is asked for.
    #[test]
    #[ignore = "uses the desktop"]
    fn a_key_is_heard_once_with_its_end() {
        let recorder = Recorder::open(false, true).unwrap();
        for step in [
            InputStep::KeyDown("F24".into()),
            InputStep::KeyDown("F24".into()),
            InputStep::KeyUp("F24".into()),
        ] {
            crate::input::perform(&step).unwrap();
            std::thread::sleep(Duration::from_millis(60));
        }
        let heap = recorder.stop();
        let heard: Vec<_> = heap.events.iter().map(|one| &one.what).collect();
        let key = |down| What::Key {
            name: "F24".into(),
            down,
        };
        assert_eq!(heard, [&key(true), &key(false)]);
        assert!(heap.events[1].at >= 100);
    }

    #[test]
    fn events_are_written_plainly() {
        let what = What::Button {
            button: MouseButton::Left,
            down: true,
            x: -5,
            y: 7,
        };
        let text = serde_json::to_value(Heard { at: 9, what }).unwrap();
        let expected = serde_json::json!({"at": 9, "kind": "button", "button": "left",
            "down": true, "x": -5, "y": 7});
        assert_eq!(text, expected);
    }
}
