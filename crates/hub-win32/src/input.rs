//! Single movements of keys and of the mouse, for sequences.
use hub_actions::{ActionError, InputStep};

/// Both numbers that the mouse of Windows works with: places count from the main screen in real
/// pixels, whatever the scale of a screen is.
#[cfg(windows)]
pub fn count_real_pixels() {
    use windows::Win32::UI::HiDpi::{
        SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    // SAFETY: it changes nothing but how this thread sees the screens.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[cfg(windows)]
pub fn perform(step: &InputStep) -> Result<(), ActionError> {
    use hub_actions::MouseButton;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

    fn send(inputs: &[INPUT]) -> Result<(), ActionError> {
        // SAFETY: a slice of complete `INPUT` structures.
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            return Ok(());
        }
        Err(ActionError::Told(
            hub_lang::tr(
                "Windows 擋下了這個按鍵或滑鼠動作（前面的視窗可能是用系統管理員身分開的）",
            )
            .into(),
        ))
    }
    let key = |name: &str, up: bool| {
        let vk = crate::keys::key_name_to_vk(name)
            .ok_or_else(|| ActionError::Told(hub_lang::fill("不認得「{0}」這個鍵", &[&name])))?;
        // Games look at the place of the key and not at its meaning.
        // SAFETY: a look into a table.
        let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
        let apart = matches!(vk, 0x21..=0x28 | 0x2C..=0x2E | 0x5B | 0x5C | 0x6F | 0xA3 | 0xA5);
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if apart || (0xAD..=0xB3).contains(&vk) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        send(&[INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: scan,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        }])
    };
    let mouse = |flags: MOUSE_EVENT_FLAGS, data: i32| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data as u32,
                ..Default::default()
            },
        },
    };
    let press = |button: MouseButton, up: bool| {
        // SAFETY: asks for a setting. Whoever has swapped the buttons means the one that works.
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let button = match button {
            MouseButton::Left if swapped => MouseButton::Right,
            MouseButton::Right if swapped => MouseButton::Left,
            other => other,
        };
        let (down_flag, up_flag, data) = match button {
            MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
            MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
            MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            MouseButton::Back => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
            MouseButton::Forward => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
        };
        mouse(if up { up_flag } else { down_flag }, data)
    };
    let go = |at: &Option<[i32; 2]>| {
        let Some([x, y]) = *at else { return Ok(()) };
        // SAFETY: plain numbers; Windows keeps the pointer on the screens.
        unsafe { SetCursorPos(x, y) }
            .map_err(|_| ActionError::Told(hub_lang::tr("滑鼠移不過去").into()))
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    match step {
        InputStep::KeyDown(name) => key(name, false),
        InputStep::KeyUp(name) => key(name, true),
        InputStep::Click { button, count, at } => {
            go(at)?;
            let once = [press(*button, false), press(*button, true)];
            send(&once.repeat(usize::from(*count)))
        }
        InputStep::ButtonDown { button, at } => {
            go(at)?;
            send(&[press(*button, false)])
        }
        InputStep::ButtonUp { button, at } => {
            go(at)?;
            send(&[press(*button, true)])
        }
        InputStep::MoveTo(at) => go(&Some(*at)),
        InputStep::Wheel(notches) => send(&[mouse(MOUSEEVENTF_WHEEL, notches * 120)]),
    }
}

/// Where the pointer is now, in the same pixels.
#[cfg(windows)]
pub fn pointer() -> Option<(i32, i32)> {
    use windows::Win32::UI::HiDpi::{
        SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    let mut at = windows::Win32::Foundation::POINT::default();
    // SAFETY: this thread sees the screens as before afterwards, and `at` outlives the call.
    unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let found = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut at);
        SetThreadDpiAwarenessContext(before);
        found.ok()?;
    }
    Some((at.x, at.y))
}

#[cfg(not(windows))]
pub fn pointer() -> Option<(i32, i32)> {
    None
}
#[cfg(not(windows))]
pub fn count_real_pixels() {}
#[cfg(not(windows))]
pub fn perform(_: &InputStep) -> Result<(), ActionError> {
    Err(ActionError::Told(
        hub_lang::tr("這裡不能操作鍵盤滑鼠").into(),
    ))
}
