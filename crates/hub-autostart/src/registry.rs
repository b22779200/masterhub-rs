use std::collections::BTreeMap;
use std::fmt;
use thiserror::Error;

/// Carries no text from Windows, which could name the user or a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RegistryError {
    #[error("Windows refused access to the user's own startup list")]
    AccessDenied,
    #[error("the user's startup list could not be used")]
    Unavailable,
    #[error("the startup entry is not a text")]
    Unreadable,
    #[error("only Windows has this startup list")]
    UnsupportedPlatform,
}

/// The values of the `Run` key of the signed-in user, and nothing else: a caller can choose
/// the name of a value, but neither the key nor another part of the registry.
pub trait RegistryBackend: fmt::Debug + Send {
    fn read(&self, name: &str) -> Result<Option<String>, RegistryError>;
    /// Replaces the value that is there.
    fn write(&mut self, name: &str, value: &str) -> Result<(), RegistryError>;
    /// Returns whether there was anything to delete.
    fn delete(&mut self, name: &str) -> Result<bool, RegistryError>;
}

/// For tests, on any system.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct MemoryRegistry {
    values: BTreeMap<String, String>,
}

impl MemoryRegistry {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RegistryBackend for MemoryRegistry {
    fn read(&self, name: &str) -> Result<Option<String>, RegistryError> {
        Ok(self.values.get(name).cloned())
    }

    fn write(&mut self, name: &str, value: &str) -> Result<(), RegistryError> {
        self.values.insert(name.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&mut self, name: &str) -> Result<bool, RegistryError> {
        Ok(self.values.remove(name).is_some())
    }
}

/// Lists the names only. The values are paths.
impl fmt::Debug for MemoryRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.values.keys()).finish()
    }
}

/// `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`.
///
/// The user owns this key, so no administrator rights are needed, and other users of the
/// computer are not affected. On other systems every call returns
/// [`RegistryError::UnsupportedPlatform`].
pub struct HkcuRunKey {
    root: platform::Root,
}

impl HkcuRunKey {
    pub fn new() -> Self {
        Self {
            root: platform::CURRENT_USER,
        }
    }
}

impl Default for HkcuRunKey {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for HkcuRunKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HkcuRunKey")
    }
}

impl RegistryBackend for HkcuRunKey {
    fn read(&self, name: &str) -> Result<Option<String>, RegistryError> {
        platform::read(&self.root, name)
    }

    fn write(&mut self, name: &str, value: &str) -> Result<(), RegistryError> {
        platform::write(&self.root, name, value)
    }

    fn delete(&mut self, name: &str) -> Result<bool, RegistryError> {
        platform::delete(&self.root, name)
    }
}

#[cfg(windows)]
mod platform {
    use super::RegistryError;
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS,
        ERROR_UNSUPPORTED_TYPE, WIN32_ERROR,
    };
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, REG_SZ,
        RRF_RT_REG_SZ,
    };

    /// Private to this file, so that the real program cannot use another root.
    pub(super) struct Root(HKEY);

    // SAFETY: a registry handle belongs to the process and works on every thread.
    unsafe impl Send for Root {}

    pub(super) const CURRENT_USER: Root = Root(HKEY_CURRENT_USER);

    const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

    /// `None` when there is no such value.
    fn found(result: WIN32_ERROR) -> Result<Option<()>, RegistryError> {
        match result {
            ERROR_SUCCESS => Ok(Some(())),
            ERROR_FILE_NOT_FOUND => Ok(None),
            ERROR_ACCESS_DENIED => Err(RegistryError::AccessDenied),
            ERROR_UNSUPPORTED_TYPE => Err(RegistryError::Unreadable),
            _ => Err(RegistryError::Unavailable),
        }
    }

    pub(super) fn read(root: &Root, name: &str) -> Result<Option<String>, RegistryError> {
        let name = HSTRING::from(name);
        // Enough for any command that Windows runs from here. Asks again if it is longer.
        let mut text = vec![0u16; 512];
        loop {
            let mut bytes = u32::try_from(text.len() * 2).map_err(|_| RegistryError::Unreadable)?;
            // SAFETY: `bytes` is the size of `text`, and both outlive the call. Windows makes
            // sure that the text ends with a null.
            let result = unsafe {
                RegGetValueW(
                    root.0,
                    RUN,
                    &name,
                    RRF_RT_REG_SZ,
                    None,
                    Some(text.as_mut_ptr().cast()),
                    Some(&mut bytes),
                )
            };
            if result == ERROR_MORE_DATA {
                text = vec![0; text.len() * 2];
                continue;
            }
            if found(result)?.is_none() {
                return Ok(None);
            }
            let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
            let text = String::from_utf16(&text[..end]).map_err(|_| RegistryError::Unreadable)?;
            return Ok(Some(text));
        }
    }

    pub(super) fn write(root: &Root, name: &str, value: &str) -> Result<(), RegistryError> {
        let name = HSTRING::from(name);
        let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let bytes = u32::try_from(value.len() * 2).map_err(|_| RegistryError::Unavailable)?;
        // SAFETY: `value` is null-terminated, has `bytes` bytes and outlives the call.
        let result = unsafe {
            RegSetKeyValueW(
                root.0,
                RUN,
                &name,
                REG_SZ.0,
                Some(value.as_ptr().cast()),
                bytes,
            )
        };
        found(result)?.ok_or(RegistryError::Unavailable)
    }

    pub(super) fn delete(root: &Root, name: &str) -> Result<bool, RegistryError> {
        // SAFETY: both texts are null-terminated and outlive the call.
        let result = unsafe { RegDeleteKeyValueW(root.0, RUN, &HSTRING::from(name)) };
        Ok(found(result)?.is_some())
    }

    /// Runs the code above on a registry file of its own, which only this process sees. The
    /// registry of the computer is read once, for a name that is not there, and never changed.
    #[cfg(test)]
    mod tests {
        use super::super::{HkcuRunKey, RegistryBackend, RegistryError};
        use super::*;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegLoadAppKeyW, KEY_ALL_ACCESS, REG_DWORD,
        };

        #[test]
        fn values_are_written_replaced_and_deleted_in_a_private_file() {
            let folder =
                std::env::temp_dir().join(format!("masterhub-rs-hive-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            let file = HSTRING::from(folder.join("test.dat").as_path());
            let mut root = HKEY::default();
            // SAFETY: `file` and `root` outlive the call.
            let result = unsafe { RegLoadAppKeyW(&file, &mut root, KEY_ALL_ACCESS.0, 0, None) };
            assert_eq!(result, ERROR_SUCCESS);
            let mut key = HkcuRunKey { root: Root(root) };

            assert_eq!(key.read("masterhub-rs"), Ok(None));
            assert_eq!(key.delete("masterhub-rs"), Ok(false));
            let long = "長".repeat(5000);
            for value in ["\"C:\\中文 資料夾\\hub.exe\" --serve", "", &long, "short"] {
                key.write("masterhub-rs", value).unwrap();
                assert_eq!(key.read("masterhub-rs"), Ok(Some(value.to_string())));
            }
            key.write("other", "stays").unwrap();
            assert_eq!(key.delete("masterhub-rs"), Ok(true));
            assert_eq!(key.read("masterhub-rs"), Ok(None));
            assert_eq!(key.read("other"), Ok(Some("stays".to_string())));

            let number = 1u32;
            // SAFETY: the data is one number of four bytes that outlives the call.
            let result = unsafe {
                RegSetKeyValueW(
                    root,
                    RUN,
                    w!("number"),
                    REG_DWORD.0,
                    Some(std::ptr::from_ref(&number).cast()),
                    4,
                )
            };
            assert_eq!(result, ERROR_SUCCESS);
            assert_eq!(key.read("number"), Err(RegistryError::Unreadable));

            // SAFETY: opened above and not used after this.
            assert_eq!(unsafe { RegCloseKey(root) }, ERROR_SUCCESS);
            std::fs::remove_dir_all(&folder).unwrap();
        }

        #[test]
        fn the_real_key_can_be_read_without_extra_rights() {
            let name = format!("masterhub-rs-self-test-{}", std::process::id());
            assert_eq!(HkcuRunKey::new().read(&name), Ok(None));
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::RegistryError;

    pub(super) struct Root;

    pub(super) const CURRENT_USER: Root = Root;

    pub(super) fn read(_: &Root, _: &str) -> Result<Option<String>, RegistryError> {
        Err(RegistryError::UnsupportedPlatform)
    }

    pub(super) fn write(_: &Root, _: &str, _: &str) -> Result<(), RegistryError> {
        Err(RegistryError::UnsupportedPlatform)
    }

    pub(super) fn delete(_: &Root, _: &str) -> Result<bool, RegistryError> {
        Err(RegistryError::UnsupportedPlatform)
    }
}
