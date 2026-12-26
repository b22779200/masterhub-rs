//! Key name mapping and Windows `SendInput` hotkey / media key dispatch.

use hub_actions::{ActionError, MediaCommand};

/// Maps human-friendly key names (e.g. `"Ctrl"`, `"Shift"`, `"F13"`, `"M"`) to Windows VK codes.
pub fn key_name_to_vk(name: &str) -> Option<u16> {
    let norm = name.trim().to_ascii_uppercase();
    match norm.as_str() {
        "CTRL" | "CONTROL" | "LCTRL" => Some(0x11),
        "RCTRL" => Some(0xA3),
        "SHIFT" | "LSHIFT" => Some(0x10),
        "RSHIFT" => Some(0xA1),
        "ALT" | "LALT" => Some(0x12),
        "RALT" => Some(0xA5),
        "WIN" | "LWIN" | "SUPER" | "META" => Some(0x5B),
        "RWIN" => Some(0x5C),
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "BACKSPACE" => Some(0x08),
        "DELETE" | "DEL" => Some(0x2E),
        "INSERT" | "INS" => Some(0x2D),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "PRINTSCREEN" | "PRTSC" => Some(0x2C),
        "CAPSLOCK" => Some(0x14),
        ";" => Some(0xBA),
        "=" => Some(0xBB),
        "," => Some(0xBC),
        "-" => Some(0xBD),
        "." => Some(0xBE),
        "/" => Some(0xBF),
        "`" => Some(0xC0),
        "[" => Some(0xDB),
        "\\" => Some(0xDC),
        "]" => Some(0xDD),
        "'" => Some(0xDE),
        "NUMMULTIPLY" => Some(0x6A),
        "NUMADD" => Some(0x6B),
        "NUMSUBTRACT" => Some(0x6D),
        "NUMDECIMAL" => Some(0x6E),
        "NUMDIVIDE" => Some(0x6F),
        "MEDIA_PLAY_PAUSE" => Some(0xB3),
        "MEDIA_NEXT" => Some(0xB0),
        "MEDIA_PREV" => Some(0xB1),
        "MEDIA_STOP" => Some(0xB2),
        "VOLUME_MUTE" => Some(0xAD),
        "VOLUME_DOWN" => Some(0xAE),
        "VOLUME_UP" => Some(0xAF),
        _ => {
            if let Some(rest) = norm.strip_prefix('F') {
                if let Ok(num) = rest.parse::<u16>() {
                    if (1..=24).contains(&num) {
                        return Some(0x6F + num);
                    }
                }
            }
            if let Some(digit) = norm.strip_prefix("NUM") {
                if let [digit @ b'0'..=b'9'] = digit.as_bytes() {
                    return Some(0x60 + u16::from(digit - b'0'));
                }
            }
            if norm.len() == 1 {
                let b = norm.as_bytes()[0];
                if b.is_ascii_uppercase() || b.is_ascii_digit() {
                    return Some(u16::from(b));
                }
            }
            None
        }
    }
}

/// The name under which `key_name_to_vk` finds this key. Left and right are the same to a user.
pub fn vk_to_key_name(vk: u16) -> Option<String> {
    let name = match vk {
        0x10 | 0xA0 | 0xA1 => "Shift",
        0x11 | 0xA2 | 0xA3 => "Ctrl",
        0x12 | 0xA4 | 0xA5 => "Alt",
        0x5B | 0x5C => "Win",
        0x0D => "Enter",
        0x1B => "Esc",
        0x20 => "Space",
        0x09 => "Tab",
        0x08 => "Backspace",
        0x2E => "Delete",
        0x2D => "Insert",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2C => "PrintScreen",
        0x14 => "CapsLock",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        0x6A => "NumMultiply",
        0x6B => "NumAdd",
        0x6D => "NumSubtract",
        0x6E => "NumDecimal",
        0x6F => "NumDivide",
        0x60..=0x69 => return Some(format!("Num{}", vk - 0x60)),
        0x70..=0x87 => return Some(format!("F{}", vk - 0x6F)),
        0x30..=0x39 | 0x41..=0x5A => return Some(char::from(vk as u8).to_string()),
        _ => return None,
    };
    Some(name.into())
}

pub fn media_command_to_vk(cmd: &MediaCommand) -> u16 {
    match cmd {
        MediaCommand::PlayPause => 0xB3,
        MediaCommand::NextTrack => 0xB0,
        MediaCommand::PrevTrack => 0xB1,
        MediaCommand::Stop => 0xB2,
        MediaCommand::VolumeMute => 0xAD,
    }
}

#[cfg(windows)]
pub fn send_hotkey_chord(keys: &[String]) -> Result<(), ActionError> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    };

    if keys.is_empty() {
        return Err(ActionError::ExecutionFailed(
            "empty hotkey chord".to_string(),
        ));
    }
    let mut vks = Vec::with_capacity(keys.len());
    for k in keys {
        let vk = key_name_to_vk(k)
            .ok_or_else(|| ActionError::ExecutionFailed(format!("unknown key name: {k}")))?;
        vks.push(vk);
    }

    let mut inputs = Vec::with_capacity(vks.len() * 2);
    for &vk in &vks {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    ..Default::default()
                },
            },
        });
    }
    for &vk in vks.iter().rev() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        });
    }

    // SAFETY: `inputs` is a valid contiguous slice of Win32 `INPUT` structs.
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(ActionError::ExecutionFailed(format!(
            "SendInput dispatched {sent}/{} events",
            inputs.len()
        )));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn send_hotkey_chord(keys: &[String]) -> Result<(), ActionError> {
    if keys.is_empty() {
        return Err(ActionError::ExecutionFailed(
            "empty hotkey chord".to_string(),
        ));
    }
    Ok(())
}

#[cfg(windows)]
pub fn send_single_vk(vk: u16) -> Result<(), ActionError> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    };

    let base_flags = if (0xAD..=0xB3).contains(&vk) {
        KEYEVENTF_EXTENDEDKEY
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    dwFlags: base_flags,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    dwFlags: base_flags | KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    // SAFETY: `inputs` is a valid fixed-size array of Win32 `INPUT` structs.
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != 2 {
        return Err(ActionError::ExecutionFailed(format!(
            "SendInput dispatched {sent}/2 events"
        )));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn send_single_vk(_vk: u16) -> Result<(), ActionError> {
    Ok(())
}

#[cfg(windows)]
pub fn release_vks(keys: &[String]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    };

    let inputs: Vec<INPUT> = keys
        .iter()
        .filter_map(|k| key_name_to_vk(k))
        .map(|vk| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        })
        .collect();
    if !inputs.is_empty() {
        // SAFETY: `inputs` is a valid contiguous slice of key-up events.
        unsafe {
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

#[cfg(not(windows))]
pub fn release_vks(_keys: &[String]) {}

/// Maximum UTF-16 code units typed in a single `TypeText` action to prevent runaway input.
pub const MAX_TEXT_CHARS: usize = 500;

/// Types arbitrary Unicode text (including Traditional Chinese & punctuation) without touching the
/// clipboard, converting `\n` into Enter key presses.
#[cfg(windows)]
pub fn send_unicode_text(text: &str) -> Result<(), ActionError> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
        VIRTUAL_KEY,
    };

    if text.is_empty() {
        return Err(ActionError::ExecutionFailed(
            "empty text snippet".to_string(),
        ));
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(ActionError::ExecutionFailed(format!(
            "text exceeds {MAX_TEXT_CHARS} character limit"
        )));
    }

    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut inputs = Vec::with_capacity(normalized.len() * 2);
    for ch in normalized.chars() {
        if ch == '\n' {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0x0D),
                        ..Default::default()
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0x0D),
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            });
        } else {
            let mut buf = [0u16; 2];
            for unit in ch.encode_utf16(&mut buf).iter().copied() {
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE,
                            ..Default::default()
                        },
                    },
                });
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                            ..Default::default()
                        },
                    },
                });
            }
        }
    }

    if inputs.is_empty() {
        return Ok(());
    }
    // SAFETY: `inputs` is a valid contiguous slice of Win32 `INPUT` structs.
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(ActionError::ExecutionFailed(format!(
            "SendInput dispatched {sent}/{} events",
            inputs.len()
        )));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn send_unicode_text(text: &str) -> Result<(), ActionError> {
    if text.is_empty() {
        return Err(ActionError::ExecutionFailed(
            "empty text snippet".to_string(),
        ));
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(ActionError::ExecutionFailed(format!(
            "text exceeds {MAX_TEXT_CHARS} character limit"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_mapping_covers_modifiers_letters_digits_and_function_keys() {
        assert_eq!(key_name_to_vk("Ctrl"), Some(0x11));
        assert_eq!(key_name_to_vk("shift"), Some(0x10));
        assert_eq!(key_name_to_vk("M"), Some(b'M' as u16));
        assert_eq!(key_name_to_vk("9"), Some(b'9' as u16));
        assert_eq!(key_name_to_vk("F1"), Some(0x70));
        assert_eq!(key_name_to_vk("F24"), Some(0x87));
        assert_eq!(key_name_to_vk("F25"), None);
        assert_eq!(key_name_to_vk("Num7"), Some(0x67));
        assert_eq!(key_name_to_vk("Num77"), None);
        for vk in 0..=0xFF {
            if let Some(name) = vk_to_key_name(vk) {
                let back = vk_to_key_name(key_name_to_vk(&name).unwrap());
                assert_eq!(back, Some(name));
            }
        }
        assert_eq!(key_name_to_vk("`"), Some(0xC0));
        assert_eq!(media_command_to_vk(&MediaCommand::PlayPause), 0xB3);
    }
}
