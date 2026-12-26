//! Runs a program of somebody else without a window, reads what it says and lets it end in time.
//! Whatever the program has started ends with it.
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// More than this is not read.
const MOST: u64 = 1024 * 1024;

/// What to do after a line.
pub enum Next {
    Listen,
    Say(String),
    /// Enough was heard; the program is not needed any more.
    Enough,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    DidNotStart,
    TookTooLong,
    /// `keep_on` said no.
    Stopped,
}

/// A program and how it is started.
pub struct Helper<'a> {
    pub program: &'a Path,
    pub args: &'a [&'a str],
    /// `None` takes a variable away.
    pub variables: &'a [(&'a str, Option<OsString>)],
    pub folder: &'a Path,
}
impl Helper<'_> {
    fn command(&self) -> Command {
        let mut command = Command::new(self.program);
        command.args(self.args).current_dir(self.folder);
        for (name, value) in self.variables {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        command
    }

    /// Says `first`, if there is something to say, and hands over every line of the answer. The
    /// exit code is `None` when the program was not needed until its end.
    pub fn talk(
        &self,
        first: Option<&str>,
        patience: Duration,
        keep_on: impl Fn() -> bool,
        mut hear: impl FnMut(&str) -> Next,
    ) -> Result<Option<i32>, Trouble> {
        let mut command = self.command();
        command
            .stdin(match first {
                Some(_) => Stdio::piped(),
                None => Stdio::null(),
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        without_window(&mut command);
        let child = command.spawn().map_err(|_| Trouble::DidNotStart)?;
        let mut child = Running {
            family: Family::of(&child),
            child,
        };
        let mut mouth = child.child.stdin.take();
        let mut say = |text: &str| {
            if let Some(mouth) = &mut mouth {
                // If it has gone, there is no more answer either.
                let _ = writeln!(mouth, "{text}").and_then(|()| mouth.flush());
            }
        };
        if let Some(first) = first {
            say(first);
        }
        let output = child.child.stdout.take().ok_or(Trouble::DidNotStart)?;
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            let mut output = BufReader::new(output.take(MOST));
            let mut line = Vec::new();
            while matches!(output.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                let text = String::from_utf8_lossy(&line).trim_end().to_owned();
                line.clear();
                if send.send(text).is_err() {
                    break;
                }
            }
        });
        let started = Instant::now();
        let in_time = || match () {
            () if !keep_on() => Err(Trouble::Stopped),
            () if started.elapsed() > patience => Err(Trouble::TookTooLong),
            () => Ok(()),
        };
        const STEP: Duration = Duration::from_millis(100);
        loop {
            in_time()?;
            match lines.recv_timeout(STEP) {
                Ok(line) => match hear(&line) {
                    Next::Listen => {}
                    Next::Say(text) => say(&text),
                    Next::Enough => return Ok(None),
                },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        loop {
            if let Ok(Some(status)) = child.child.try_wait() {
                return Ok(status.code());
            }
            in_time()?;
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Opens the program in a window of its own, where the user goes on with it.
    pub fn show(&self) -> std::io::Result<Child> {
        let mut command = self.command();
        with_window(&mut command);
        command.spawn()
    }
}

struct Running {
    child: Child,
    /// Ends with this value, and everything in it.
    #[allow(dead_code)]
    family: Family,
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(windows)]
fn without_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
}
#[cfg(windows)]
fn with_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(windows::Win32::System::Threading::CREATE_NEW_CONSOLE.0);
}
#[cfg(not(windows))]
fn without_window(_: &mut Command) {}
#[cfg(not(windows))]
fn with_window(_: &mut Command) {}

/// The program and all that it starts.
#[cfg(windows)]
struct Family(Option<windows::Win32::Foundation::HANDLE>);
#[cfg(windows)]
impl Family {
    fn of(child: &Child) -> Self {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        // SAFETY: `limits` is of the type and size that this kind of information has, the handle of
        // the child is open as long as the child, and the job is closed once, here or in `drop`.
        unsafe {
            let Ok(job) = CreateJobObjectW(None, None) else {
                return Self(None);
            };
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ready = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
            .and_then(|()| AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())));
            if ready.is_err() {
                let _ = CloseHandle(job);
                return Self(None);
            }
            Self(Some(job))
        }
    }
}
#[cfg(windows)]
impl Drop for Family {
    fn drop(&mut self) {
        if let Some(job) = self.0.take() {
            // SAFETY: The handle is ours and is closed only here.
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(job) };
        }
    }
}
#[cfg(not(windows))]
struct Family;
#[cfg(not(windows))]
impl Family {
    fn of(_: &Child) -> Self {
        Self
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn shell<T>(line: &str, with: impl FnOnce(Helper) -> T) -> T {
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let variables = [("MH_WORD", Some("hello".into())), ("PATHEXT", None)];
        with(Helper {
            program: &system.join(r"System32\cmd.exe"),
            args: &["/d", "/c", line],
            variables: &variables,
            folder: &system,
        })
    }

    #[test]
    fn it_hears_the_answer_and_the_exit_code() {
        let mut heard = Vec::new();
        let code = shell("echo %MH_WORD%& exit 3", |helper| {
            helper.talk(
                None,
                Duration::from_secs(20),
                || true,
                |line| {
                    heard.push(line.to_owned());
                    Next::Listen
                },
            )
        });
        assert_eq!((code, heard), (Ok(Some(3)), vec!["hello".to_owned()]));
    }

    #[test]
    fn it_answers_back_and_goes_when_it_has_enough() {
        let mut heard = Vec::new();
        let patience = Duration::from_secs(20);
        let line =
            "set /p A=& call echo got %^A%& set /p B=& call echo then %^B%& ping -n 60 127.0.0.1";
        let started = Instant::now();
        let ended = shell(line, |helper| {
            helper.talk(
                Some("one"),
                patience,
                || true,
                |line| {
                    heard.push(line.to_owned());
                    match heard.len() {
                        1 => Next::Say("two".into()),
                        _ => Next::Enough,
                    }
                },
            )
        });
        assert_eq!(ended, Ok(None));
        assert_eq!(heard, ["got one", "then two"]);
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn it_does_not_wait_for_ever() {
        let wait = |patience, keep_on: bool| {
            shell("ping -n 60 127.0.0.1", |helper| {
                helper.talk(None, patience, || keep_on, |_| Next::Listen)
            })
        };
        assert_eq!(
            wait(Duration::from_millis(300), true),
            Err(Trouble::TookTooLong)
        );
        assert_eq!(wait(Duration::from_secs(20), false), Err(Trouble::Stopped));
    }
}
