//! The switch "start when I sign in", as the settings page sees it.
use hub_autostart::{
    AutostartError, AutostartManager, AutostartStatus, HkcuRunKey, RegistryBackend, RegistryError,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

type ApiResult = Result<Value, (u16, &'static str)>;

/// An [`AutostartManager`] with any backend.
pub trait AutostartSwitch: Send {
    fn status(&self) -> Result<AutostartStatus, AutostartError>;
    fn set(&mut self, enabled: bool) -> Result<(), AutostartError>;
}

impl<B: RegistryBackend> AutostartSwitch for AutostartManager<B> {
    fn status(&self) -> Result<AutostartStatus, AutostartError> {
        AutostartManager::status(self)
    }

    fn set(&mut self, enabled: bool) -> Result<(), AutostartError> {
        if enabled {
            self.enable()
        } else {
            self.disable().map(drop)
        }
    }
}

/// Makes the switch once the complete path of the configuration is known.
pub type AutostartFactory =
    Box<dyn FnOnce(&Path) -> Result<Box<dyn AutostartSwitch>, AutostartError>>;

/// The startup list of the signed-in user.
pub(crate) fn of_this_user(config: &Path) -> Result<Box<dyn AutostartSwitch>, AutostartError> {
    if !cfg!(windows) {
        return unsupported(config);
    }
    let program = std::env::current_exe().map_err(|_| AutostartError::ProgramNotFound)?;
    let program = without_window(program);
    let manager = AutostartManager::new(HkcuRunKey::new(), &program, Some(config))?;
    Ok(Box::new(manager))
}

/// The program next to the daemon that starts it without a black window. A build from source
/// can lack it, and then the daemon itself has to do.
fn without_window(daemon: PathBuf) -> PathBuf {
    let background = daemon.with_file_name("hub-daemon-background.exe");
    if background.is_file() {
        background
    } else {
        daemon
    }
}

/// For callers that must not get near the real startup list.
pub(crate) fn unsupported(_: &Path) -> Result<Box<dyn AutostartSwitch>, AutostartError> {
    Err(RegistryError::UnsupportedPlatform.into())
}

pub(crate) struct Autostart(Result<Box<dyn AutostartSwitch>, AutostartError>);

impl Autostart {
    pub(crate) fn new(make: AutostartFactory, config: &Path) -> Self {
        Self(make(config))
    }

    pub(crate) fn status(&self) -> ApiResult {
        let status = self.0.as_ref().map_err(|e| *e).and_then(|s| s.status());
        match status {
            Ok(status) => Ok(json!({ "status": status })),
            Err(AutostartError::Registry(RegistryError::UnsupportedPlatform)) => {
                Ok(json!({ "status": "unsupported" }))
            }
            Err(error) => Err(explain(error)),
        }
    }

    pub(crate) fn configure(&mut self, body: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(body).map_err(|_| (400, "invalid JSON"))?;
        let enabled = body
            .as_object()
            .filter(|fields| fields.len() == 1)
            .and_then(|fields| fields.get("enabled")?.as_bool())
            .ok_or((400, "enabled must be true or false"))?;
        let switch = self.0.as_mut().map_err(|e| explain(*e))?;
        switch.set(enabled).map_err(explain)?;
        // What Windows has now, not what was asked for.
        self.status()
    }
}

/// Shown to the user as it is.
fn explain(error: AutostartError) -> (u16, &'static str) {
    match error {
        AutostartError::ProgramNotFound => (503, "找不到程式所在的位置，請重新啟動後再試。"),
        AutostartError::UnusablePath => (
            422,
            "程式或設定檔所在的資料夾不能用來自動啟動，請移到這台電腦的磁碟後再試。",
        ),
        AutostartError::CommandTooLong => (
            422,
            "程式或設定檔所在的資料夾名稱太長，請移到較短的位置後再試。",
        ),
        AutostartError::Registry(RegistryError::UnsupportedPlatform) => {
            (501, "這台電腦不支援開機自動啟動。")
        }
        AutostartError::Registry(RegistryError::AccessDenied) => (
            503,
            "Windows 不允許變更這項設定，這台電腦可能由公司或學校管理。",
        ),
        AutostartError::Registry(RegistryError::Unavailable | RegistryError::Unreadable) => {
            (503, "暫時無法讀取或變更這項設定，請稍後再試。")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Broken(AutostartError);
    impl AutostartSwitch for Broken {
        fn status(&self) -> Result<AutostartStatus, AutostartError> {
            Err(self.0)
        }
        fn set(&mut self, _: bool) -> Result<(), AutostartError> {
            Err(self.0)
        }
    }

    #[test]
    fn the_background_program_is_used_when_it_is_there() {
        let folder =
            std::env::temp_dir().join(format!("masterhub-autostart-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let daemon = folder.join("hub-daemon.exe");
        assert_eq!(without_window(daemon.clone()), daemon);
        let background = folder.join("hub-daemon-background.exe");
        std::fs::write(&background, "").unwrap();
        assert_eq!(without_window(daemon), background);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_failure_has_a_sentence_for_the_user() {
        for (error, code) in [
            (AutostartError::ProgramNotFound, 503),
            (AutostartError::UnusablePath, 422),
            (AutostartError::CommandTooLong, 422),
            (RegistryError::AccessDenied.into(), 503),
            (RegistryError::Unavailable.into(), 503),
        ] {
            // Once when the switch cannot be made, once when it does not work.
            for made in [Err(error), Ok(Box::new(Broken(error)) as Box<_>)] {
                let mut autostart = Autostart(made);
                let change = autostart.configure(br#"{"enabled":true}"#).unwrap_err();
                assert_eq!(autostart.status().unwrap_err(), change);
                assert_eq!(change.0, code);
                assert!(change.1.ends_with('。') && !change.1.contains('\\'));
            }
        }
        let mut unsupported = Autostart::new(Box::new(unsupported), Path::new("x"));
        assert_eq!(unsupported.status().unwrap()["status"], "unsupported");
        assert_eq!(
            unsupported.configure(br#"{"enabled":true}"#).unwrap_err().0,
            501
        );
    }
}
