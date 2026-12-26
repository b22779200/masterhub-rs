//! What Claude Code and Codex are doing on this computer, for a key or the dial.
//!
//! It only reads what these programs write down for themselves, and changes none of their settings:
//! Claude Code keeps one small file for each running session with its `status` (the same as
//! `claude agents --json`), and Codex a log of each conversation. Only the status and the times are
//! kept; what was said is not looked at, stored or shown.
//!
//! How much of an account is left comes from Orca, if that is installed; nothing else tells it
//! without signing in.
use hub_win32::sensors::clock_at;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How often the files are read, and how long after the last question.
const PACE: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(8);
/// The accounts change slowly, and asking starts a program.
const USAGE_PACE: Duration = Duration::from_secs(300);
/// Finished work is news for this long.
const NEWS_MS: u64 = 10 * 60 * 1000;
/// Work that has written nothing for this long has ended without saying so.
const SILENCE_MS: u64 = 30 * 60 * 1000;
/// Of a long log only the end is read.
const TAIL: u64 = 512 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub(crate) enum Doing {
    /// Not running, or nothing known.
    Closed,
    Idle,
    Done,
    Busy,
    /// It cannot go on without the user.
    Waiting,
}
impl Doing {
    fn name(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Idle => "idle",
            Self::Done => "done",
            Self::Busy => "busy",
            Self::Waiting => "waiting",
        }
    }
}

/// What matters most of all sessions of one program, and how many do that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Agent {
    pub doing: Doing,
    pub count: u8,
}
impl Agent {
    fn of(all: &[Doing]) -> Self {
        let doing = all.iter().copied().max().unwrap_or(Doing::Closed);
        let count = all.iter().filter(|one| **one == doing).count();
        Self {
            doing,
            count: count.min(99) as u8,
        }
    }
    pub fn json(self) -> Value {
        json!({"doing": self.doing.name(), "count": self.count})
    }
}

/// When a limit begins again: the time if that is within a day, otherwise the date.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reset {
    Time(u8, u8),
    Date(u8, u8),
}
impl Reset {
    fn of(moment: u64, now: u64) -> Option<Self> {
        let left = moment.checked_sub(now)?;
        let there = clock_at(moment)?;
        Some(if left < 24 * 60 * 60 * 1000 {
            Self::Time(there.hour, there.minute)
        } else {
            Self::Date(there.month, there.day)
        })
    }
    pub fn text(self) -> String {
        match self {
            Self::Time(hour, minute) => format!("{hour:02}:{minute:02}"),
            Self::Date(month, day) => format!("{month}/{day}"),
        }
    }
}

/// What is left of one limit of an account, in percent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Limit {
    pub left: u8,
    pub resets: Option<Reset>,
}
impl Limit {
    fn of(limit: &Value, now: u64) -> Option<Self> {
        let used = limit["usedPercent"].as_f64()?;
        let resets = limit["resetsAt"].as_f64().map(|at| at as u64);
        Some(Self {
            left: 100 - used.round().clamp(0.0, 100.0) as u8,
            resets: resets.and_then(|at| Reset::of(at, now)),
        })
    }
    fn json(self) -> Value {
        json!({"left": self.left, "resets": self.resets.map(Reset::text)})
    }
}

/// Both limits of an account: the one of five hours and the one of a week.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Usage {
    pub session: Option<Limit>,
    pub week: Option<Limit>,
}
impl Usage {
    fn of(limits: &Value, now: u64) -> Option<Self> {
        let session = Limit::of(&limits["session"], now);
        let week = Limit::of(&limits["weekly"], now);
        (session.is_some() || week.is_some()).then_some(Self { session, week })
    }
    pub fn json(self) -> Value {
        json!({"session": self.session.map(Limit::json), "week": self.week.map(Limit::json)})
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum About {
    Claude,
    Codex,
    Usage,
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct News {
    pub claude: Option<Agent>,
    pub codex: Option<Agent>,
    pub claude_usage: Option<Usage>,
    pub codex_usage: Option<Usage>,
    pub antigravity_usage: Option<Usage>,
}

#[derive(Default)]
struct Shared {
    /// When somebody asked for each of [`About`].
    asked: [Option<Instant>; 3],
    news: News,
}

/// Reads only while something shows it, on a thread of its own.
pub(crate) struct Agents {
    shared: Arc<Mutex<Shared>>,
    simulated: bool,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}
impl Agents {
    pub fn new(simulated: bool, computer: bool) -> Self {
        let mut agents = Self {
            shared: Arc::default(),
            simulated,
            stop: None,
            thread: None,
        };
        if !simulated && computer {
            let (stop, stopped) = mpsc::channel();
            let shared = Arc::clone(&agents.shared);
            let name = std::thread::Builder::new().name("agents".into());
            agents.thread = name.spawn(move || watch(&shared, &stopped)).ok();
            agents.stop = Some(stop);
        }
        agents
    }

    #[cfg(test)]
    pub fn pretend(&self, claude: Agent) {
        lock(&self.shared).news.claude = Some(claude);
    }

    pub fn latest(&self, about: About) -> News {
        if self.simulated {
            let agent = |doing, count| Some(Agent { doing, count });
            let usage = |session, week| {
                let limit = |left, resets| {
                    let resets = Some(resets);
                    Some(Limit { left, resets })
                };
                Some(Usage {
                    session: limit(session, Reset::Time(18, 30)),
                    week: limit(week, Reset::Date(12, 31)),
                })
            };
            return News {
                claude: agent(Doing::Busy, 2),
                codex: agent(Doing::Done, 1),
                claude_usage: usage(58, 71),
                codex_usage: usage(96, 22),
                antigravity_usage: usage(84, 7),
            };
        }
        let mut shared = lock(&self.shared);
        shared.asked[about as usize] = Some(Instant::now());
        shared.news
    }
}
impl Drop for Agents {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn watch(shared: &Mutex<Shared>, stopped: &mpsc::Receiver<()>) {
    let mut logs = Logs::default();
    let mut usage: Option<Instant> = None;
    let mut wait = Duration::ZERO;
    while stopped.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
        wait = Duration::from_millis(250);
        let asked = (lock(shared).asked).map(|at| at.is_some_and(|at| at.elapsed() < PATIENCE));
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |now| now.as_millis() as u64);
        if asked[About::Claude as usize] {
            let claude = claude_folder().map(|folder| {
                claude(&folder.join("sessions"), now, |pid| {
                    hub_win32::foreground::process_is_running(pid)
                })
            });
            lock(shared).news.claude = claude;
            wait = PACE;
        }
        if asked[About::Codex as usize] {
            let codex = logs.look(&codex_folders(), now);
            lock(shared).news.codex = Some(codex);
            wait = PACE;
        }
        if asked[About::Usage as usize] && usage.is_none_or(|at| at.elapsed() > USAGE_PACE) {
            usage = Some(Instant::now());
            let limits = ask_orca();
            let limits = limits
                .as_ref()
                .map(|answer| &answer["result"]["rateLimits"]);
            let mut shared = lock(shared);
            let of = |name: &str| limits.and_then(|limits| Usage::of(&limits[name], now));
            shared.news.claude_usage = of("claude");
            shared.news.codex_usage = of("codex");
            shared.news.antigravity_usage = of("antigravity");
        }
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

/* ---------- Claude Code ---------- */

fn claude_folder() -> Option<PathBuf> {
    let own = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    own.or_else(|| Some(home()?.join(".claude")))
}

fn claude(folder: &Path, now: u64, is_running: impl Fn(u32) -> bool) -> Agent {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let files = files.filter(|file| file.path().extension().is_some_and(|e| e == "json"));
    let session = |path: PathBuf| {
        let session: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        let pid = u32::try_from(session["pid"].as_u64()?).ok()?;
        let since = |name: &str| session[name].as_u64().unwrap_or(0);
        let (began, changed) = (since("startedAt"), since("statusUpdatedAt"));
        let doing = match session["status"].as_str()? {
            "waiting" => Doing::Waiting,
            "busy" => Doing::Busy,
            // A new one is idle as well, but has finished nothing.
            _ if changed > began + 5000 && now.saturating_sub(changed) < NEWS_MS => Doing::Done,
            _ => Doing::Idle,
        };
        is_running(pid).then_some(doing)
    };
    let all: Vec<_> = files.filter_map(|file| session(file.path())).collect();
    Agent::of(&all)
}

/* ---------- Codex ---------- */

/// Its own folder, and those of the accounts that Orca keeps.
fn codex_folders() -> Vec<PathBuf> {
    let own = std::env::var_os("CODEX_HOME").map(PathBuf::from);
    let usual = home().map(|home| home.join(".codex"));
    let mut folders: Vec<_> = own.into_iter().chain(usual).collect();
    if let Some(data) = std::env::var_os("APPDATA") {
        let accounts = fs::read_dir(PathBuf::from(data).join("orca").join("codex-accounts"));
        let accounts = accounts.into_iter().flatten().flatten();
        folders.extend(accounts.map(|account| account.path().join("home")));
    }
    folders.sort();
    folders.dedup();
    folders
}

struct Log {
    /// Up to here it is read.
    read: u64,
    /// Whether the last word was that it has begun, `None` before there was one.
    busy: Option<bool>,
}
#[derive(Default)]
struct Logs(HashMap<PathBuf, Log>);
impl Logs {
    fn look(&mut self, folders: &[PathBuf], now: u64) -> Agent {
        let mut all = Vec::new();
        let mut there = Vec::new();
        for path in folders.iter().flat_map(|folder| recent_logs(folder)) {
            let Ok(about) = fs::metadata(&path) else {
                continue;
            };
            let changed = about.modified().ok();
            let changed = changed.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
            let quiet = now.saturating_sub(changed.map_or(0, |at| at.as_millis() as u64));
            if quiet > SILENCE_MS {
                continue;
            }
            let log = self.0.entry(path.clone()).or_insert(Log {
                read: about.len().saturating_sub(TAIL),
                busy: None,
            });
            if about.len() != log.read {
                let _ = read_on(&path, log);
            }
            all.push(match log.busy {
                Some(false) if quiet < NEWS_MS => Doing::Done,
                Some(false) => Doing::Idle,
                // So much was written since it began that the beginning is out of sight.
                Some(true) | None => Doing::Busy,
            });
            there.push(path);
        }
        self.0.retain(|path, _| there.contains(path));
        Agent::of(&all)
    }
}

/// Reads what was added, whole lines only.
fn read_on(path: &Path, log: &mut Log) -> std::io::Result<()> {
    let mut file = File::open(path)?;
    if file.metadata()?.len() < log.read {
        log.read = 0;
    }
    file.seek(SeekFrom::Start(log.read))?;
    let mut added = Vec::new();
    file.take(4 * TAIL).read_to_end(&mut added)?;
    let whole = added.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
    for line in added[..whole].split(|b| *b == b'\n') {
        // What people wrote has its quotation marks escaped, so it never looks like this.
        let says = |what: &[u8]| {
            let begin = &line[..line.len().min(300)];
            begin.windows(what.len()).any(|part| part == what)
        };
        if !says(br#""type":"event_msg""#) {
            continue;
        }
        if says(br#""type":"task_started""#) {
            log.busy = Some(true);
        } else if says(br#""type":"task_complete""#) || says(br#""type":"turn_aborted""#) {
            log.busy = Some(false);
        }
    }
    log.read += whole as u64;
    Ok(())
}

/// The logs of the last days on which one was begun: `sessions/2026/12/26/rollout-….jsonl`.
fn recent_logs(folder: &Path) -> Vec<PathBuf> {
    let inside = |folder: &PathBuf| {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut names: Vec<_> = entries.map(|entry| entry.path()).collect();
        names.sort();
        names.reverse();
        names
    };
    let years = inside(&folder.join("sessions"));
    let months = years.iter().take(2).flat_map(inside).take(2);
    let days = months.flat_map(|month| inside(&month)).take(5);
    let logs = days.flat_map(|day| inside(&day));
    logs.filter(|path| path.extension().is_some_and(|e| e == "jsonl"))
        .take(400)
        .collect()
}

/* ---------- accounts ---------- */

#[cfg(windows)]
fn ask_orca() -> Option<Value> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Only from where it is installed, so that no other program with this name is started.
    let programs = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs");
    let orca = programs.join(r"orca\resources\bin\orca.exe");
    let mut orca = std::process::Command::new(orca)
        .args(["account", "list", "--json"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    let mut output = orca.stdout.take()?;
    let (send, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = output.read_to_end(&mut text);
        let _ = send.send(text);
    });
    let text = answer.recv_timeout(Duration::from_secs(20));
    if text.is_err() {
        let _ = orca.kill();
    }
    let _ = orca.wait();
    serde_json::from_slice(&text.ok()?).ok()
}
#[cfg(not(windows))]
fn ask_orca() -> Option<Value> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn folder(name: &str) -> PathBuf {
        let name = format!("masterhub-agents-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_session_that_needs_the_user_comes_first() {
        let folder = folder("claude");
        let now = 100_000_000;
        let look = |running: fn(u32) -> bool| claude(&folder, now, running);
        let agent = |doing, count| Agent { doing, count };
        assert_eq!(look(|_| true), agent(Doing::Closed, 0));
        let session = |pid: u32, status: &str, changed: u64| {
            let session = json!({"pid": pid, "status": status, "startedAt": 1000, "statusUpdatedAt": changed});
            fs::write(folder.join(format!("{pid}.json")), session.to_string()).unwrap();
        };
        session(1, "idle", 1000);
        fs::write(folder.join("1.abc.key"), "secret").unwrap();
        fs::write(folder.join("7.json"), "{half").unwrap();
        assert_eq!(look(|_| true), agent(Doing::Idle, 1));
        session(2, "idle", now - 1000);
        assert_eq!(look(|_| true), agent(Doing::Done, 1));
        session(3, "busy", now);
        session(4, "busy", now);
        assert_eq!(look(|_| true), agent(Doing::Busy, 2));
        session(5, "waiting", now);
        assert_eq!(look(|_| true), agent(Doing::Waiting, 1));
        assert_eq!(look(|pid| pid < 5), agent(Doing::Busy, 2), "5 has ended");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_log_tells_whether_codex_works() {
        let folder = folder("codex");
        let day = folder.join("sessions/2026/12/26");
        fs::create_dir_all(&day).unwrap();
        let path = day.join("rollout-a.jsonl");
        let mut file = File::create(&path).unwrap();
        let mut logs = Logs::default();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let now = now.as_millis() as u64;
        let mut say = |text: &str| file.write_all(text.as_bytes()).unwrap();
        let event = |what: &str| {
            format!(r#"{{"timestamp":"t","type":"event_msg","payload":{{"type":"{what}"}}}}"#)
        };
        let folders = [folder.clone()];
        say(&(event("task_started") + "\n"));
        let quoted = event("task_complete").replace('"', r#"\""#);
        say(&format!(
            "{{\"type\":\"response_item\",\"text\":\"{quoted}\"}}\n"
        ));
        assert_eq!(logs.look(&folders, now).doing, Doing::Busy);
        // Only half of the line is there yet.
        say(&event("task_complete"));
        assert_eq!(logs.look(&folders, now).doing, Doing::Busy);
        say("\n");
        assert_eq!(logs.look(&folders, now).doing, Doing::Done);
        assert_eq!(logs.look(&folders, now + NEWS_MS + 5000).doing, Doing::Idle);
        let later = now + SILENCE_MS + 5000;
        assert_eq!(logs.look(&folders, later).doing, Doing::Closed);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn both_limits_say_what_is_left_and_when_they_begin_again() {
        const DAY: u64 = 24 * 60 * 60 * 1000;
        let now = 1_798_000_000_000;
        let limits = json!({"session": {"usedPercent": 26, "resetsAt": now + DAY / 8},
            "weekly": {"usedPercent": 93.4, "resetsAt": now + 3 * DAY}});
        let usage = Usage::of(&limits, now).unwrap();
        let (session, week) = (usage.session.unwrap(), usage.week.unwrap());
        assert_eq!((session.left, week.left), (74, 7));
        // Only Windows is asked for the local time.
        if cfg!(windows) {
            assert!(matches!(session.resets, Some(Reset::Time(..))), "{usage:?}");
            assert!(matches!(week.resets, Some(Reset::Date(..))), "{usage:?}");
        }
        let only = json!({"session": {"usedPercent": 140, "resetsAt": now - 1}, "weekly": null});
        let left = |left| Limit { left, resets: None };
        let only = Usage::of(&only, now).unwrap();
        assert_eq!((only.session, only.week), (Some(left(0)), None));
        assert_eq!(Usage::of(&json!({"session": null}), now), None);
        assert_eq!(Reset::Time(9, 5).text(), "09:05");
    }
}
