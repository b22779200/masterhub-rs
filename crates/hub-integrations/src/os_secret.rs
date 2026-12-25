//! Credentials that stay after the program ends.

use crate::{Secret, SecretKey, SecretStore, SecretStoreError};
use std::fmt;

/// Keeps credentials in Windows Credential Manager, which encrypts them for the signed-in
/// Windows user. Nothing is written to a file of this program.
///
/// Each [`SecretKey`] is one generic credential named [`Self::TARGET_PREFIX`] plus
/// [`SecretKey::name`], so the user can find and remove it in the Windows control panel. It
/// stays on this computer and does not roam. Other programs of the same Windows user can
/// read it: Windows protects it from other users, not from the user's own programs.
///
/// On other systems every call returns [`SecretStoreError::UnsupportedPlatform`] and nothing
/// is kept. The caller can then use [`crate::MemorySecretStore`] and ask again next time.
#[derive(Clone, PartialEq, Eq)]
pub struct OsSecretStore {
    prefix: String,
}

impl OsSecretStore {
    pub const TARGET_PREFIX: &'static str = "masterhub-rs/";

    pub fn new() -> Self {
        Self {
            prefix: Self::TARGET_PREFIX.to_string(),
        }
    }

    /// Name of the entry in Windows Credential Manager. It is not secret.
    pub fn target_name(&self, key: SecretKey) -> String {
        format!("{}{}", self.prefix, key.name())
    }
}

impl Default for OsSecretStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Shows where entries are, never what they hold.
impl fmt::Debug for OsSecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OsSecretStore({})", self.prefix)
    }
}

impl SecretStore for OsSecretStore {
    fn read(&self, key: SecretKey) -> Result<Option<Secret>, SecretStoreError> {
        platform::read(&self.target_name(key))
    }

    fn write(&mut self, key: SecretKey, secret: Secret) -> Result<(), SecretStoreError> {
        if secret.expose().len() > MAX_SECRET_BYTES {
            return Err(SecretStoreError::TooLong);
        }
        platform::write(&self.target_name(key), &secret)
    }

    fn delete(&mut self, key: SecretKey) -> Result<bool, SecretStoreError> {
        platform::delete(&self.target_name(key))
    }
}

/// Limit of Windows for one generic credential (`CRED_MAX_CREDENTIAL_BLOB_SIZE`).
const MAX_SECRET_BYTES: usize = 2560;

#[cfg(windows)]
mod platform {
    use super::{Secret, SecretStoreError};
    use windows::core::{Error, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_NOT_FOUND};
    use windows::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    /// Shown in the control panel. A fixed text, so that no Windows user name is copied.
    const USER_NAME: &str = "masterhub-rs";

    /// `None` when there is no such entry.
    fn found<T>(result: Result<T, Error>) -> Result<Option<T>, SecretStoreError> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
            Err(error) => Err(classify(&error)),
        }
    }

    /// The text from Windows is dropped: it can be localised and name the account.
    fn classify(error: &Error) -> SecretStoreError {
        if error.code() == ERROR_ACCESS_DENIED.to_hresult() {
            SecretStoreError::AccessDenied
        } else {
            SecretStoreError::Unavailable
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    pub(super) fn read(target: &str) -> Result<Option<Secret>, SecretStoreError> {
        let target = wide(target);
        let mut entry: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `target` is null-terminated and outlives the call. On success Windows sets
        // `entry` to one allocation that `Entry` frees.
        let result =
            unsafe { CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut entry) };
        if found(result)?.is_none() {
            return Ok(None);
        }
        let entry = Entry(entry);
        let text = std::str::from_utf8(entry.value()).map_err(|_| SecretStoreError::Unreadable)?;
        Ok(Some(Secret::new(text)))
    }

    pub(super) fn write(target: &str, secret: &Secret) -> Result<(), SecretStoreError> {
        let mut target = wide(target);
        let mut user_name = wide(USER_NAME);
        let value = secret.expose().as_bytes();
        let entry = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            CredentialBlobSize: value
                .len()
                .try_into()
                .map_err(|_| SecretStoreError::TooLong)?,
            CredentialBlob: value.as_ptr().cast_mut(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(user_name.as_mut_ptr()),
            ..Default::default()
        };
        // SAFETY: every pointer in `entry` is valid for the call, both strings are
        // null-terminated, and `CredWriteW` only reads the structure and what it points to.
        unsafe { CredWriteW(&entry, 0) }.map_err(|error| classify(&error))
    }

    pub(super) fn delete(target: &str) -> Result<bool, SecretStoreError> {
        let target = wide(target);
        // SAFETY: `target` is null-terminated and outlives the call.
        let result = unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) };
        Ok(found(result)?.is_some())
    }

    /// One successful `CredReadW` result. Wiped and freed on every way out of `read`.
    struct Entry(*mut CREDENTIALW);

    impl Entry {
        fn blob(&self) -> (*mut u8, usize) {
            // SAFETY: `CredReadW` succeeded, so the pointer is valid until `drop`.
            let entry = unsafe { &*self.0 };
            (entry.CredentialBlob, entry.CredentialBlobSize as usize)
        }

        fn value(&self) -> &[u8] {
            let (data, len) = self.blob();
            if data.is_null() || len == 0 {
                return &[];
            }
            // SAFETY: Windows guarantees `len` readable bytes at `data` until `drop`.
            unsafe { std::slice::from_raw_parts(data, len) }
        }
    }

    impl Drop for Entry {
        fn drop(&mut self) {
            let (data, len) = self.blob();
            if !data.is_null() {
                for offset in 0..len {
                    // SAFETY: inside the blob, which this program owns until `CredFree`.
                    // Volatile, so that the compiler keeps the write.
                    unsafe { data.add(offset).write_volatile(0) };
                }
            }
            // SAFETY: the pointer came from `CredReadW` and is freed only here.
            unsafe { CredFree(self.0.cast_const().cast()) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn windows_errors_lose_their_text() {
            let denied = Error::new(ERROR_ACCESS_DENIED.to_hresult(), "account example");
            let other = Error::new(windows::core::HRESULT(-1), "account example");
            assert_eq!(classify(&denied), SecretStoreError::AccessDenied);
            assert_eq!(classify(&other), SecretStoreError::Unavailable);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Secret, SecretStoreError};

    pub(super) fn read(_target: &str) -> Result<Option<Secret>, SecretStoreError> {
        Err(SecretStoreError::UnsupportedPlatform)
    }

    pub(super) fn write(_target: &str, _secret: &Secret) -> Result<(), SecretStoreError> {
        Err(SecretStoreError::UnsupportedPlatform)
    }

    pub(super) fn delete(_target: &str) -> Result<bool, SecretStoreError> {
        Err(SecretStoreError::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_names_are_fixed() {
        let store = OsSecretStore::new();
        assert_eq!(
            SecretKey::ALL.map(|key| store.target_name(key)),
            [
                "masterhub-rs/obs-password",
                "masterhub-rs/discord-token",
                "masterhub-rs/streamlabs-token",
                "masterhub-rs/twitch-token",
            ]
        );
    }

    #[test]
    fn debug_output_and_errors_hold_no_value() {
        let mut store = OsSecretStore::new();
        assert_eq!(format!("{store:?}"), "OsSecretStore(masterhub-rs/)");
        let long = Secret::new("hunter2".repeat(400));
        let error = store.write(SecretKey::ObsPassword, long).unwrap_err();
        assert_eq!(error, SecretStoreError::TooLong);
        assert!(!format!("{error} {error:?}").contains("hunter2"));
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_say_so_and_keep_nothing() {
        let mut store = OsSecretStore::new();
        let key = SecretKey::ObsPassword;
        let unsupported = SecretStoreError::UnsupportedPlatform;
        assert_eq!(store.write(key, Secret::new("example")), Err(unsupported));
        assert_eq!(store.read(key), Err(unsupported));
        assert_eq!(store.delete(key), Err(unsupported));
    }

    /// Entries under a name of their own, so that a test run on a real computer cannot touch
    /// the user's credentials. Removed again even when a check fails.
    #[cfg(windows)]
    struct TestStore(OsSecretStore);

    #[cfg(windows)]
    impl TestStore {
        fn new(test: &str) -> Self {
            let id = std::process::id();
            Self(OsSecretStore {
                prefix: format!("{}self-test-{id}-{test}/", OsSecretStore::TARGET_PREFIX),
            })
        }
    }

    #[cfg(windows)]
    impl Drop for TestStore {
        fn drop(&mut self) {
            for key in SecretKey::ALL {
                let _ = self.0.delete(key);
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_keeps_replaces_and_deletes_entries() {
        let mut test = TestStore::new("round-trip");
        let reader = test.0.clone();
        for key in SecretKey::ALL {
            assert_eq!(test.0.read(key), Ok(None));
            for value in [
                "made-up",
                "密碼 🔑 made-up",
                "",
                &"x".repeat(MAX_SECRET_BYTES),
            ] {
                test.0.write(key, Secret::new(value)).unwrap();
                // A second store sees it, so the value is in Windows and not in the first one.
                assert_eq!(reader.read(key).unwrap().unwrap().expose(), value);
            }
            assert_eq!(test.0.delete(key), Ok(true));
            assert_eq!(test.0.delete(key), Ok(false));
            assert_eq!(reader.read(key), Ok(None));
        }
    }

    #[cfg(windows)]
    #[test]
    fn entries_do_not_mix() {
        let mut test = TestStore::new("separate");
        for key in SecretKey::ALL {
            test.0.write(key, Secret::new(key.name())).unwrap();
        }
        test.0.delete(SecretKey::DiscordToken).unwrap();
        for key in SecretKey::ALL {
            let expected = (key != SecretKey::DiscordToken).then(|| Secret::new(key.name()));
            assert_eq!(test.0.read(key), Ok(expected));
        }
    }
}
