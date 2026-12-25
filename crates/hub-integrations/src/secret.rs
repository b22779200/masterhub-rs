use crate::REDACTED;
use std::collections::BTreeMap;
use std::fmt;
use thiserror::Error;

/// Password or token. `Debug` hides it, and it cannot be serialised, so it cannot end up in
/// `profiles.json` or an export:
///
/// ```compile_fail
/// serde_json::to_string(&hub_integrations::Secret::new("example")).unwrap();
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The plain text, for the service it belongs to or a [`SecretStore`] only. Never log it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({REDACTED})")
    }
}

/// Which credential is meant. The name is not secret and may appear in logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SecretKey {
    ObsPassword,
    DiscordToken,
    StreamlabsToken,
    TwitchToken,
}

impl SecretKey {
    pub const ALL: [Self; 4] = [
        Self::ObsPassword,
        Self::DiscordToken,
        Self::StreamlabsToken,
        Self::TwitchToken,
    ];

    /// Stable name for the entry in the system's credential storage.
    pub fn name(self) -> &'static str {
        match self {
            Self::ObsPassword => "obs-password",
            Self::DiscordToken => "discord-token",
            Self::StreamlabsToken => "streamlabs-token",
            Self::TwitchToken => "twitch-token",
        }
    }
}

/// Carries no detail from the storage, which could name the user or a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SecretStoreError {
    #[error("the credential storage is locked or missing")]
    Unavailable,
    #[error("the credential storage refused access")]
    AccessDenied,
    #[error("this system has no supported credential storage")]
    UnsupportedPlatform,
    #[error("the password or token is too long for the credential storage")]
    TooLong,
    #[error("the stored entry is not text that this program wrote")]
    Unreadable,
}

/// Credentials kept on this computer only, apart from `profiles.json`.
///
/// Implementations use storage that the system protects for the signed-in user, such as
/// Windows Credential Manager. They must not write to the profile file, to logs or to
/// anything that is synchronised or exported, and their `Debug` output must not show values.
pub trait SecretStore: fmt::Debug + Send {
    fn read(&self, key: SecretKey) -> Result<Option<Secret>, SecretStoreError>;
    /// Replaces the value that is there.
    fn write(&mut self, key: SecretKey, secret: Secret) -> Result<(), SecretStoreError>;
    /// Returns whether there was anything to delete.
    fn delete(&mut self, key: SecretKey) -> Result<bool, SecretStoreError>;
}

/// Forgets everything when the program ends. For tests, and for users who would rather type
/// the password each time.
#[derive(Default)]
pub struct MemorySecretStore {
    secrets: BTreeMap<SecretKey, Secret>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn read(&self, key: SecretKey) -> Result<Option<Secret>, SecretStoreError> {
        Ok(self.secrets.get(&key).cloned())
    }

    fn write(&mut self, key: SecretKey, secret: Secret) -> Result<(), SecretStoreError> {
        self.secrets.insert(key, secret);
        Ok(())
    }

    fn delete(&mut self, key: SecretKey) -> Result<bool, SecretStoreError> {
        Ok(self.secrets.remove(&key).is_some())
    }
}

/// Lists which credentials are stored, each value as `<redacted>`.
impl fmt::Debug for MemorySecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = f.debug_map();
        for key in self.secrets.keys() {
            map.entry(&key.name(), &format_args!("{REDACTED}"));
        }
        map.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_written_replaced_and_deleted() {
        let mut store: Box<dyn SecretStore> = Box::new(MemorySecretStore::new());
        for key in SecretKey::ALL {
            assert_eq!(store.read(key), Ok(None));
            store.write(key, Secret::new("first")).unwrap();
            store.write(key, Secret::new(key.name())).unwrap();
        }
        for key in SecretKey::ALL {
            assert_eq!(store.read(key).unwrap().unwrap().expose(), key.name());
            assert_eq!(store.delete(key), Ok(true));
            assert_eq!(store.delete(key), Ok(false));
            assert_eq!(store.read(key), Ok(None));
        }
    }

    #[test]
    fn debug_output_names_the_entry_but_not_its_value() {
        let mut store = MemorySecretStore::new();
        store
            .write(SecretKey::ObsPassword, Secret::new("hunter2"))
            .unwrap();
        assert_eq!(format!("{store:?}"), r#"{"obs-password": <redacted>}"#);
        let read = store.read(SecretKey::ObsPassword);
        assert_eq!(format!("{read:?}"), "Ok(Some(Secret(<redacted>)))");
        assert!(!format!("{store:#?} {read:#?}").contains("hunter2"));
    }
}
