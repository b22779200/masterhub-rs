use crate::command_line;
use crate::registry::{HkcuRunKey, RegistryBackend, RegistryError};
use serde::Serialize;
use std::fmt;
use std::path::Path;
use thiserror::Error;

/// Name of the entry in the startup list.
pub const VALUE_NAME: &str = "masterhub-rs";

/// Real devices, tray icon, no window.
pub const DAEMON_ARGS: [&str; 4] = ["--serve", "--mode", "native", "--tray"];

/// Windows does not run longer commands from this list.
const MAX_COMMAND_CHARS: usize = 260;

/// Holds no path, so it is safe to log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AutostartError {
    #[error("the location of this program is not known")]
    ProgramNotFound,
    #[error("the path must be complete, start with a drive letter and have no odd characters")]
    UnusablePath,
    #[error("the startup command is longer than the 260 characters that Windows runs")]
    CommandTooLong,
    #[error(transparent)]
    Registry(#[from] RegistryError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AutostartStatus {
    Disabled,
    Enabled,
    /// There is an entry, but it starts something else, for example the place where the
    /// program was before. [`AutostartManager::enable`] corrects it.
    Outdated,
}

/// Switches on and off that the background program starts when the user signs in.
///
/// It looks at the `Run` key only. When the user switches the entry off in the Windows Task
/// Manager, Windows keeps the entry and notes that elsewhere, so the status stays
/// [`AutostartStatus::Enabled`].
pub struct AutostartManager<B: RegistryBackend = HkcuRunKey> {
    backend: B,
    command: String,
}

impl AutostartManager {
    /// For the running program and the startup list of the signed-in user.
    ///
    /// `config` is the complete path of `profiles.json`. Give one whenever possible: Windows
    /// starts the program in a folder of its own choice, so the default, a file in the
    /// current folder, would not be the file that the user knows.
    pub fn for_this_program(config: Option<&Path>) -> Result<Self, AutostartError> {
        if !cfg!(windows) {
            return Err(RegistryError::UnsupportedPlatform.into());
        }
        let program = std::env::current_exe().map_err(|_| AutostartError::ProgramNotFound)?;
        Self::new(HkcuRunKey::new(), &program, config)
    }
}

impl<B: RegistryBackend> AutostartManager<B> {
    pub fn new(backend: B, program: &Path, config: Option<&Path>) -> Result<Self, AutostartError> {
        let program = usable_path(program)?;
        let mut args = DAEMON_ARGS.map(String::from).to_vec();
        if let Some(config) = config {
            args.push("--config".to_string());
            args.push(usable_path(config)?.to_string());
        }
        let command = command_line::join(program, &args);
        if command.encode_utf16().count() > MAX_COMMAND_CHARS {
            return Err(AutostartError::CommandTooLong);
        }
        Ok(Self { backend, command })
    }

    /// What Windows runs. It holds the path of the program, so keep it out of logs.
    pub fn command(&self) -> &str {
        &self.command
    }

    pub fn status(&self) -> Result<AutostartStatus, AutostartError> {
        Ok(match self.backend.read(VALUE_NAME) {
            Ok(None) => AutostartStatus::Disabled,
            Ok(Some(command)) if command == self.command => AutostartStatus::Enabled,
            Ok(Some(_)) | Err(RegistryError::Unreadable) => AutostartStatus::Outdated,
            Err(error) => return Err(error.into()),
        })
    }

    /// Also corrects an outdated entry.
    pub fn enable(&mut self) -> Result<(), AutostartError> {
        Ok(self.backend.write(VALUE_NAME, &self.command)?)
    }

    /// Returns whether it was switched on before. Other entries stay as they are.
    pub fn disable(&mut self) -> Result<bool, AutostartError> {
        Ok(self.backend.delete(VALUE_NAME)?)
    }
}

/// Leaves out the command, because it holds a path.
impl<B: RegistryBackend> fmt::Debug for AutostartManager<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutostartManager")
            .field("backend", &self.backend)
            .finish_non_exhaustive()
    }
}

/// `C:\folder\file`. Written for Windows paths on every system, so it can be tested anywhere.
fn usable_path(path: &Path) -> Result<&str, AutostartError> {
    let path = path.to_str().ok_or(AutostartError::UnusablePath)?;
    // Windows sometimes gives the long form for the same place.
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let is_complete =
        matches!(path.as_bytes(), [drive, b':', b'\\', _, ..] if drive.is_ascii_alphabetic());
    // None of these can be in a Windows file name. A quote would end the path early.
    let is_odd = path.contains(|c: char| c.is_control() || "\"<>|*?/".contains(c));
    // Windows could put the value of a variable in the place of `%name%`.
    let has_variable = path.matches('%').count() >= 2;
    if is_complete && !is_odd && !has_variable {
        Ok(path)
    } else {
        Err(AutostartError::UnusablePath)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryRegistry;

    const PROGRAM: &str = r"C:\Program Files\MasterHUB RS\hub-daemon.exe";

    fn manager(
        program: &str,
        config: Option<&str>,
    ) -> Result<AutostartManager<MemoryRegistry>, AutostartError> {
        let backend = MemoryRegistry::new();
        AutostartManager::new(backend, Path::new(program), config.map(Path::new))
    }

    #[test]
    fn it_is_switched_on_and_off_again() {
        let mut manager = manager(PROGRAM, None).unwrap();
        manager.backend.write("OtherApp", "other.exe").unwrap();
        assert_eq!(manager.status(), Ok(AutostartStatus::Disabled));
        assert_eq!(manager.disable(), Ok(false));
        for _ in 0..2 {
            manager.enable().unwrap();
            assert_eq!(manager.status(), Ok(AutostartStatus::Enabled));
        }
        let expected =
            r#""C:\Program Files\MasterHUB RS\hub-daemon.exe" --serve --mode native --tray"#;
        assert_eq!(
            manager.backend.read(VALUE_NAME),
            Ok(Some(expected.to_string()))
        );
        assert_eq!(manager.disable(), Ok(true));
        assert_eq!(manager.status(), Ok(AutostartStatus::Disabled));
        let other = manager.backend.read("OtherApp");
        assert_eq!(other, Ok(Some("other.exe".to_string())));
    }

    #[test]
    fn an_entry_for_another_place_is_noticed_and_corrected() {
        let mut old = manager(r"D:\Old\hub-daemon.exe", None).unwrap();
        old.enable().unwrap();
        let mut new = manager(PROGRAM, None).unwrap();
        new.backend = old.backend;
        assert_eq!(new.status(), Ok(AutostartStatus::Outdated));
        new.enable().unwrap();
        assert_eq!(new.status(), Ok(AutostartStatus::Enabled));
    }

    #[test]
    fn a_config_path_is_quoted_when_it_needs_to_be() {
        let command = |config| manager(r"C:\hub.exe", Some(config)).unwrap().command;
        let start = r#""C:\hub.exe" --serve --mode native --tray --config "#;
        assert_eq!(
            command(r"D:\hub\profiles.json"),
            format!(r"{start}D:\hub\profiles.json")
        );
        assert_eq!(
            command(r"D:\我的 設定\profiles.json"),
            format!(r#"{start}"D:\我的 設定\profiles.json""#)
        );
        assert_eq!(
            command(r"\\?\D:\hub\profiles.json"),
            command(r"D:\hub\profiles.json")
        );
    }

    #[test]
    fn paths_that_could_start_something_else_are_refused() {
        for bad in [
            "",
            "hub-daemon.exe",
            r".\hub-daemon.exe",
            r"C:hub-daemon.exe",
            r"C:\",
            r"\\server\share\hub-daemon.exe",
            r"\\?\UNC\server\share\hub-daemon.exe",
            r"\\.\C:\hub-daemon.exe",
            "/usr/bin/hub-daemon",
            "C:\\a\" --evil \"\\hub.exe",
            "C:\\a\nb\\hub.exe",
            "C:\\a\0b\\hub.exe",
            r"C:\%TEMP%\hub-daemon.exe",
        ] {
            let program = manager(bad, None).map(|m| m.command);
            assert_eq!(program, Err(AutostartError::UnusablePath), "{bad}");
            let config = manager(PROGRAM, Some(bad)).map(|m| m.command);
            assert_eq!(config, Err(AutostartError::UnusablePath), "{bad}");
        }
        assert!(manager(r"C:\100% legal & 'safe'\hub.exe", None).is_ok());
    }

    #[test]
    fn commands_that_windows_would_not_run_are_refused() {
        let path = |chars: usize| format!(r"C:\{}", "長".repeat(chars - 3));
        // Two quotes and the arguments with their spaces.
        let rest = 2 + r" --serve --mode native --tray".len();
        assert!(manager(&path(260 - rest), None).is_ok());
        let too_long = manager(&path(261 - rest), None).map(|m| m.command);
        assert_eq!(too_long, Err(AutostartError::CommandTooLong));
    }

    #[test]
    fn registry_errors_reach_the_caller() {
        #[derive(Debug)]
        struct Broken(RegistryError);
        impl RegistryBackend for Broken {
            fn read(&self, _: &str) -> Result<Option<String>, RegistryError> {
                Err(self.0)
            }
            fn write(&mut self, _: &str, _: &str) -> Result<(), RegistryError> {
                Err(self.0)
            }
            fn delete(&mut self, _: &str) -> Result<bool, RegistryError> {
                Err(self.0)
            }
        }
        let error = RegistryError::AccessDenied;
        let mut manager = AutostartManager::new(Broken(error), Path::new(PROGRAM), None).unwrap();
        assert_eq!(manager.status(), Err(error.into()));
        assert_eq!(manager.enable(), Err(error.into()));
        assert_eq!(manager.disable(), Err(error.into()));
        // An entry of another type is there, and `enable` replaces it.
        manager.backend = Broken(RegistryError::Unreadable);
        assert_eq!(manager.status(), Ok(AutostartStatus::Outdated));
    }

    #[test]
    fn debug_output_shows_no_path() {
        let mut manager = manager(PROGRAM, None).unwrap();
        manager.enable().unwrap();
        assert_eq!(
            format!("{manager:?}"),
            r#"AutostartManager { backend: {"masterhub-rs"}, .. }"#
        );
    }
}
