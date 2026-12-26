//! The language that Windows shows itself in.

/// Such as `zh-TW`. Not the region, which is chosen on its own.
#[cfg(windows)]
pub fn of_windows() -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    let mut names = [0u16; 256];
    let (mut count, mut length) = (0, names.len() as u32);
    let list = Some(PWSTR(names.as_mut_ptr()));
    // SAFETY: the list is as long as `length` says, and Windows ends every name with a zero.
    unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, list, &mut length) }
        .ok()?;
    let first = names.split(|unit| *unit == 0).next()?;
    String::from_utf16(first)
        .ok()
        .filter(|name| !name.is_empty())
}

#[cfg(not(windows))]
pub fn of_windows() -> Option<String> {
    None
}
