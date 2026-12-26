//! Native notification-area adapter. No browser runtime or GUI framework.
use hub_tray::{StatusSummary, TrayCommand, TrayMenu, TrayMenuItem, TrayUpdate};
use std::io;

/// Command zero means dismissal. IDs are scoped to one immutable menu snapshot.
#[derive(Default)]
pub struct MenuIds(Vec<Option<TrayCommand>>);
impl MenuIds {
    pub fn from_menu(menu: &TrayMenu) -> Self {
        fn collect(items: &[TrayMenuItem], out: &mut Vec<Option<TrayCommand>>) {
            for item in items {
                match item {
                    TrayMenuItem::Command {
                        command,
                        is_enabled,
                        ..
                    } => out.push(is_enabled.then(|| command.clone())),
                    TrayMenuItem::Submenu { items, .. } => collect(items, out),
                    _ => (),
                }
            }
        }
        let mut out = Self::default();
        collect(&menu.items, &mut out.0);
        out
    }
    pub fn command(&self, id: u32) -> Option<TrayCommand> {
        self.0.get(id.checked_sub(1)? as usize).cloned().flatten()
    }
}

/// Reserve a terminating zero and never split a surrogate pair.
fn wide_tooltip(text: &str) -> [u16; 128] {
    let mut out = [0; 128];
    let mut used = 0;
    for ch in text.chars().filter(|ch| *ch != '\0') {
        if used + ch.len_utf16() > 127 {
            break;
        }
        ch.encode_utf16(&mut out[used..]);
        used += ch.len_utf16();
    }
    out
}
pub fn tooltip(summary: &StatusSummary) -> [u16; 128] {
    wide_tooltip(&summary.to_string())
}

#[cfg(windows)]
pub use native::NativeTray;
#[cfg(windows)]
pub(crate) use native::{click, close_menu};

#[cfg(not(windows))]
pub struct NativeTray;
#[cfg(not(windows))]
impl NativeTray {
    pub fn new(_: &TrayUpdate) -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "native tray requires Windows",
        ))
    }
    pub fn pump(&mut self, _: &TrayUpdate) -> io::Result<Option<TrayCommand>> {
        Ok(None)
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const CALLBACK: u32 = WM_APP + 1;
    const CLOSE_MENU: u32 = WM_APP + 2;
    /// The window of the tray icon, or zero.
    static ICON: AtomicUsize = AtomicUsize::new(0);

    /// Callable from any thread. Does nothing without an icon or an open menu.
    pub(crate) fn close_menu() {
        let hwnd = ICON.load(Ordering::Acquire);
        if hwnd != 0 {
            // SAFETY: A private message without pointers; a window that is gone is an error only.
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), CLOSE_MENU, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// The message of the shell for a right click on the icon.
    pub(crate) fn click(hwnd: HWND) -> bool {
        let event = LPARAM(WM_RBUTTONUP as isize);
        // SAFETY: A private message without pointers.
        unsafe { PostMessageW(Some(hwnd), CALLBACK, WPARAM(1), event) }.is_ok()
    }

    thread_local! { static CLICK: Cell<u32> = const { Cell::new(0) }; }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == CALLBACK {
            let event = lp.0 as u32;
            if matches!(event, WM_RBUTTONUP | WM_CONTEXTMENU | WM_LBUTTONDBLCLK) {
                CLICK.set(event);
            }
            return LRESULT(0);
        }
        if msg == CLOSE_MENU {
            // SAFETY: The menu loop of this thread delivers the message while a menu is open.
            unsafe {
                let _ = EndMenu();
            }
            return LRESULT(0);
        }
        if msg == WM_CLOSE {
            // Another program asks this one to end. The icon goes when the tray is dropped.
            crate::console::ask_to_end();
            return LRESULT(0);
        }
        // SAFETY: All other messages use the standard window procedure.
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    struct Menu(HMENU);
    impl Drop for Menu {
        fn drop(&mut self) {
            // SAFETY: Root menu owns all successfully attached submenus.
            unsafe {
                let _ = DestroyMenu(self.0);
            }
        }
    }
    fn menu(items: &[TrayMenuItem], id: &mut usize) -> io::Result<Menu> {
        // SAFETY: Menu handles and UTF-16 strings live through each synchronous call.
        unsafe {
            let root = Menu(CreatePopupMenu().map_err(io::Error::other)?);
            for item in items {
                let (label, flags, value, child) = match item {
                    TrayMenuItem::Separator => ("", MF_SEPARATOR, 0, None),
                    TrayMenuItem::Status { label } => {
                        (label.as_str(), MF_STRING | MF_GRAYED, 0, None)
                    }
                    TrayMenuItem::Command {
                        label,
                        is_checked,
                        is_enabled,
                        ..
                    } => {
                        *id += 1;
                        (
                            label.as_str(),
                            MF_STRING
                                | if *is_checked {
                                    MF_CHECKED
                                } else {
                                    MF_UNCHECKED
                                }
                                | if *is_enabled { MF_ENABLED } else { MF_GRAYED },
                            *id,
                            None,
                        )
                    }
                    TrayMenuItem::Submenu { label, items } => {
                        let child = menu(items, id)?;
                        (label.as_str(), MF_POPUP, child.0 .0 as usize, Some(child))
                    }
                };
                // Escape accelerator syntax; profile names are plain text.
                let text: Vec<u16> = label
                    .replace('&', "&&")
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
                AppendMenuW(root.0, flags, value, PCWSTR(text.as_ptr()))
                    .map_err(io::Error::other)?;
                if let Some(child) = child {
                    std::mem::forget(child);
                }
            }
            Ok(root)
        }
    }

    /// The icon of the program, or the usual one if it has none. Windows owns both. In the size of
    /// the place beside the clock: `LoadIconW` gives the large one, which would be scaled down.
    fn icon() -> HICON {
        // SAFETY: Resource 1 of this program, by number; a missing one is an error only.
        unsafe {
            GetModuleHandleW(None)
                .and_then(|own| {
                    LoadImageW(
                        Some(own.into()),
                        PCWSTR(std::ptr::without_provenance(1)),
                        IMAGE_ICON,
                        GetSystemMetrics(SM_CXSMICON),
                        GetSystemMetrics(SM_CYSMICON),
                        LR_SHARED,
                    )
                })
                .map(|image| HICON(image.0))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default()
        }
    }

    /// All operations, including destruction, belong to the creating server thread.
    pub struct NativeTray {
        hwnd: usize,
        owner: std::thread::ThreadId,
        last_tip: [u16; 128],
        taskbar_created: u32,
    }
    impl NativeTray {
        pub fn new(view: &TrayUpdate) -> io::Result<Self> {
            // SAFETY: Static class/procedure, hidden top-level window for Explorer restart broadcasts.
            unsafe {
                let instance = HINSTANCE(GetModuleHandleW(None).map_err(io::Error::other)?.0);
                let class = WNDCLASSW {
                    lpfnWndProc: Some(proc),
                    hInstance: instance,
                    lpszClassName: w!("MasterhubNativeTray"),
                    ..Default::default()
                };
                // A previous instance on this thread may already have registered the class.
                RegisterClassW(&class);
                let hwnd = CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    class.lpszClassName,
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
                .map_err(io::Error::other)?;
                let tray = Self {
                    hwnd: hwnd.0 as usize,
                    owner: std::thread::current().id(),
                    last_tip: tooltip(&view.summary),
                    taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                };
                if !Shell_NotifyIconW(NIM_ADD, &tray.data()).as_bool() {
                    return Err(io::Error::other("notification area unavailable"));
                }
                ICON.store(tray.hwnd, Ordering::Release);
                Ok(tray)
            }
        }
        fn hwnd(&self) -> HWND {
            HWND(self.hwnd as *mut _)
        }
        fn data(&self) -> NOTIFYICONDATAW {
            NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd(),
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: CALLBACK,
                hIcon: icon(),
                szTip: self.last_tip,
                ..Default::default()
            }
        }
        pub fn pump(&mut self, view: &TrayUpdate) -> io::Result<Option<TrayCommand>> {
            if self.owner != std::thread::current().id() {
                return Err(io::Error::other("tray must run on its creating thread"));
            }
            // SAFETY: Pump only this window; all menu and icon resources stay on their owner thread.
            unsafe {
                let tip = tooltip(&view.summary);
                if tip != self.last_tip {
                    self.last_tip = tip;
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &self.data());
                }
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, Some(self.hwnd()), 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == self.taskbar_created {
                        let _ = Shell_NotifyIconW(NIM_ADD, &self.data());
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                match CLICK.replace(0) {
                    WM_LBUTTONDBLCLK => Ok(Some(TrayCommand::OpenConsole { url: String::new() })),
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        let root = menu(&view.menu.items, &mut 0)?;
                        let mut point = POINT::default();
                        GetCursorPos(&mut point).map_err(io::Error::other)?;
                        let _ = SetForegroundWindow(self.hwnd());
                        let id = TrackPopupMenuEx(
                            root.0,
                            (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0,
                            point.x,
                            point.y,
                            self.hwnd(),
                            None,
                        )
                        .0 as u32;
                        let _ = PostMessageW(Some(self.hwnd()), WM_NULL, WPARAM(0), LPARAM(0));
                        Ok(MenuIds::from_menu(&view.menu).command(id))
                    }
                    _ => Ok(None),
                }
            }
        }
    }
    impl Drop for NativeTray {
        fn drop(&mut self) {
            let _ = ICON.compare_exchange(self.hwnd, 0, Ordering::AcqRel, Ordering::Relaxed);
            if self.owner == std::thread::current().id() {
                // SAFETY: Delete icon before releasing its owning window.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
                    let _ = DestroyWindow(self.hwnd());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping_includes_disabled_items_and_nested_commands() {
        let menu = TrayMenu {
            items: vec![
                TrayMenuItem::Separator,
                TrayMenuItem::Status {
                    label: "status".into(),
                },
                TrayMenuItem::Submenu {
                    label: "nested".into(),
                    items: vec![TrayMenuItem::Command {
                        label: "pause".into(),
                        is_checked: true,
                        is_enabled: false,
                        command: TrayCommand::Pause,
                    }],
                },
                TrayMenuItem::Command {
                    label: "exit".into(),
                    is_checked: false,
                    is_enabled: true,
                    command: TrayCommand::Shutdown,
                },
            ],
        };
        let ids = MenuIds::from_menu(&menu);
        assert_eq!(ids.command(0), None);
        assert_eq!(ids.command(1), None);
        assert_eq!(ids.command(2), Some(TrayCommand::Shutdown));
        assert_eq!(ids.command(3), None);
    }
    #[test]
    fn tooltip_is_terminated_and_does_not_split_utf16() {
        for text in [
            "a".repeat(200),
            "😀".repeat(100),
            "a".repeat(126) + "😀",
            "a\0b".into(),
        ] {
            let tip = wide_tooltip(&text);
            let end = tip.iter().position(|c| *c == 0).unwrap();
            assert!(end <= 127);
            assert!(String::from_utf16(&tip[..end]).is_ok());
        }
        assert_eq!(wide_tooltip(&"a".repeat(128))[126], 97);
        assert_eq!(wide_tooltip(&"a".repeat(128))[127], 0);
    }
    #[test]
    fn tooltip_uses_only_the_redacted_summary() {
        let controller = hub_tray::TrayController::new(hub_tray::TrayState {
            console_port: Some(17890),
            active_profile_id: "private-id".into(),
            profiles: vec![hub_tray::TrayProfile {
                id: "private-id".into(),
                name: "private-name".into(),
            }],
            ..Default::default()
        });
        let tip = tooltip(&controller.view().summary);
        let end = tip.iter().position(|c| *c == 0).unwrap();
        let text = String::from_utf16(&tip[..end]).unwrap();
        assert!(!text.contains("private"));
        assert!(!text.contains("17890"));
        assert!(!text.is_empty());
    }
    #[cfg(not(windows))]
    #[test]
    fn headless_stub_does_not_open_any_ui() {
        let view = hub_tray::TrayController::new(Default::default()).view();
        assert!(matches!(NativeTray::new(&view), Err(e) if e.kind() == io::ErrorKind::Unsupported));
    }
}
