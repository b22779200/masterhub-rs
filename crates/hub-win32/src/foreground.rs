//! Read-only foreground detection. Only validated executable basenames leave this module.

/// Extract a normalized executable basename without retaining any directory components.
pub fn extract_process_basename(path: &str) -> Option<String> {
    let name = path.rsplit(['\\', '/']).next()?;
    if name.trim() != name
        || name.len() <= 4
        || !name.to_ascii_lowercase().ends_with(".exe")
        || name
            .chars()
            .any(|c| c.is_control() || ":<>\"|?*".contains(c))
    {
        return None;
    }
    Some(name.to_lowercase())
}

/// Return only the foreground executable name; inaccessible/vanished processes yield None.
pub fn foreground_process_name() -> Option<String> {
    #[cfg(windows)]
    {
        process_name_for_pid(foreground_process_id()?)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Whether there is a process with this number that this user may ask about.
pub fn process_is_running(pid: u32) -> bool {
    #[cfg(windows)]
    {
        process_name_for_pid(pid).is_some()
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

#[cfg(windows)]
pub(crate) fn foreground_process_id() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    // SAFETY: No pointers outlive this call; a null/vanished foreground window is rejected.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        (pid != 0).then_some(pid)
    }
}

#[cfg(windows)]
pub(crate) fn process_name_for_pid(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: Limited read-only access; the owned handle is closed on every query outcome.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = vec![0u16; 32768];
        let mut len = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        if result.is_err() {
            return None;
        }
        // Decode only the last component, so no full path String is ever produced.
        let units = buffer.get(..len as usize)?;
        let start = units
            .iter()
            .rposition(|c| *c == b'\\' as u16 || *c == b'/' as u16)
            .map_or(0, |i| i + 1);
        extract_process_basename(&String::from_utf16(&units[start..]).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_only_normalized_executable_names() {
        for (path, expected) in [
            (r"C:\Users\example\Apps\OBS64.EXE", "obs64.exe"),
            ("C:/Users/example/My Apps/My Player.exe", "my player.exe"),
            ("spotify.exe", "spotify.exe"),
            (r"\\server\share\Discord.exe", "discord.exe"),
        ] {
            let name = extract_process_basename(path).unwrap();
            assert_eq!(name, expected);
            assert!(!name.contains("Users"));
            assert!(!name.contains([':', '/', '\\']));
        }
    }

    #[test]
    fn rejects_invalid_or_non_executable_components() {
        for path in [
            "",
            "C:",
            r"C:\Apps\",
            ".",
            "..",
            ".exe",
            "Users",
            "x.txt",
            "bad\0.exe",
            "bad\n.exe",
            "C:app.exe",
            "app.exe:stream",
            " app.exe",
            "a?.exe",
        ] {
            assert_eq!(extract_process_basename(path), None);
        }
    }

    #[test]
    fn local_probe_never_panics_or_returns_a_path() {
        if let Some(name) = foreground_process_name() {
            assert_eq!(extract_process_basename(&name), Some(name));
        }
        #[cfg(not(windows))]
        assert_eq!(foreground_process_name(), None);
    }
}
