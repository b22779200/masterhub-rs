use std::fmt;
use thiserror::Error;

/// Windows adds `Local\` in front, which means: once per signed-in session.
pub const DAEMON_INSTANCE_NAME: &str = "masterhub-rs-daemon";

const MAX_NAME_CHARS: usize = 100;

/// Holds no path, so it is safe to log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum InstanceError {
    #[error("the program is already running")]
    AlreadyRunning,
    #[error("the name may only have letters, digits, '.', '_' and '-'")]
    InvalidName,
    #[error("the system could not check whether the program is already running")]
    Unavailable,
}

/// Proof that this is the only running copy. Keep it for as long as the program runs.
///
/// The system lets go of it when the program ends in any way, a crash included, so nothing
/// is left behind that would block the next start. Windows uses a named mutex, other systems
/// a locked file.
#[must_use = "dropping the guard lets a second copy start"]
pub struct SingleInstanceGuard {
    _held: platform::Held,
}

impl SingleInstanceGuard {
    /// For the background program.
    pub fn acquire() -> Result<Self, InstanceError> {
        Self::acquire_named(DAEMON_INSTANCE_NAME)
    }

    /// For another program or a test, which must not get in the way of the real one.
    pub fn acquire_named(name: &str) -> Result<Self, InstanceError> {
        // A backslash would lead to another namespace on Windows, a slash to another folder.
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        if name.is_empty() || name.len() > MAX_NAME_CHARS || !name.chars().all(is_plain) {
            return Err(InstanceError::InvalidName);
        }
        platform::acquire(name).map(|held| Self { _held: held })
    }
}

impl fmt::Debug for SingleInstanceGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SingleInstanceGuard")
    }
}

#[cfg(windows)]
mod platform {
    use super::InstanceError;
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{
        GetLastError, SetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, NO_ERROR,
    };
    use windows::Win32::System::Threading::CreateMutexW;

    /// Closes the handle when dropped. The mutex is never owned, its existence is the sign.
    pub(super) type Held = OwnedHandle;

    pub(super) fn acquire(name: &str) -> Result<Held, InstanceError> {
        let name = HSTRING::from(format!("Local\\{name}"));
        // SAFETY: `name` is null-terminated and outlives the call. `GetLastError` directly
        // follows on the same thread. The new handle has no other owner.
        let (handle, existed) = unsafe {
            SetLastError(NO_ERROR);
            let handle = CreateMutexW(None, false, &name).map_err(|error| {
                // It exists, but was made by a copy that runs with other rights.
                if error.code() == ERROR_ACCESS_DENIED.to_hresult() {
                    InstanceError::AlreadyRunning
                } else {
                    InstanceError::Unavailable
                }
            })?;
            let existed = GetLastError() == ERROR_ALREADY_EXISTS;
            (OwnedHandle::from_raw_handle(handle.0), existed)
        };
        if existed {
            Err(InstanceError::AlreadyRunning)
        } else {
            Ok(handle)
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::InstanceError;
    use std::fs::{File, TryLockError};
    use std::path::PathBuf;

    /// Unlocked when closed. The empty file stays: deleting it could let two copies in.
    pub(super) type Held = File;

    pub(super) fn acquire(name: &str) -> Result<Held, InstanceError> {
        let folder = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|folder| folder.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let file = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(folder.join(format!("{name}.lock")))
            .map_err(|_| InstanceError::Unavailable)?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(TryLockError::WouldBlock) => Err(InstanceError::AlreadyRunning),
            Err(TryLockError::Error(_)) => Err(InstanceError::Unavailable),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(test: &str) -> String {
        format!("masterhub-rs-self-test-{test}-{}", std::process::id())
    }

    #[test]
    fn the_second_is_refused_until_the_first_is_dropped() {
        let name = name("twice");
        let first = SingleInstanceGuard::acquire_named(&name).unwrap();
        for _ in 0..2 {
            let second = SingleInstanceGuard::acquire_named(&name);
            assert_eq!(second.unwrap_err(), InstanceError::AlreadyRunning);
        }
        drop(first);
        let again = SingleInstanceGuard::acquire_named(&name).unwrap();
        // The guard may move to another thread, and ends there.
        std::thread::spawn(move || drop(again)).join().unwrap();
        let _ = SingleInstanceGuard::acquire_named(&name).unwrap();
    }

    #[test]
    fn only_one_of_many_wins_the_race() {
        let name = name("race");
        let start = std::sync::Barrier::new(8);
        let results: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        start.wait();
                        SingleInstanceGuard::acquire_named(&name)
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    }

    #[test]
    fn other_names_do_not_interfere_and_odd_names_are_refused() {
        let _one = SingleInstanceGuard::acquire_named(&name("one")).unwrap();
        let _two = SingleInstanceGuard::acquire_named(&name("two")).unwrap();
        for bad in ["", "Global\\x", "../x", "a b", "名稱", &"x".repeat(101)] {
            let refused = SingleInstanceGuard::acquire_named(bad);
            assert_eq!(refused.unwrap_err(), InstanceError::InvalidName, "{bad}");
        }
    }
}
