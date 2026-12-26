//! What Claude Code and Codex are doing on this computer, for a key or the dial.
//!
//! It only reads what these programs write down for themselves, and changes none of their settings:
//! Claude Code keeps one small file for each running session with its `status` (the same as
//! `claude agents --json`), and Codex a log of each conversation. Only the status and the times are
//! kept; what was said is not looked at, stored or shown.
use crate::accounts::{Accounts, Service};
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum About {
    Claude,
    Codex,
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct News {
    pub claude: Option<Agent>,
    pub codex: Option<Agent>,
}

#[derive(Default)]
struct Shared {
    /// When somebody asked for each of [`About`].
    asked: [Option<Instant>; 2],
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
    pub fn new(simulated: bool, computer: bool, accounts: &Arc<Accounts>) -> Self {
        let mut agents = Self {
            shared: Arc::default(),
            simulated,
            stop: None,
            thread: None,
        };
        if !simulated && computer {
            let (stop, stopped) = mpsc::channel();
            let shared = Arc::clone(&agents.shared);
            let accounts = Arc::clone(accounts);
            let name = std::thread::Builder::new().name("agents".into());
            agents.thread = name.spawn(move || watch(&shared, &accounts, &stopped)).ok();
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
            return News {
                claude: agent(Doing::Busy, 2),
                codex: agent(Doing::Done, 1),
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

fn watch(shared: &Mutex<Shared>, accounts: &Accounts, stopped: &mpsc::Receiver<()>) {
    let mut logs = Logs::default();
    let mut wait = Duration::ZERO;
    while stopped.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
        wait = Duration::from_millis(250);
        let asked = (lock(shared).asked).map(|at| at.is_some_and(|at| at.elapsed() < PATIENCE));
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |now| now.as_millis() as u64);
        if asked[About::Claude as usize] {
            let folders = accounts.folders(Service::Claude);
            let claude = claude(&folders, now, |pid| {
                hub_win32::foreground::process_is_running(pid)
            });
            lock(shared).news.claude = Some(claude);
            wait = PACE;
        }
        if asked[About::Codex as usize] {
            let codex = logs.look(&accounts.folders(Service::Codex), now);
            lock(shared).news.codex = Some(codex);
            wait = PACE;
        }
    }
}

/* ---------- Claude Code ---------- */

fn claude(folders: &[PathBuf], now: u64, is_running: impl Fn(u32) -> bool) -> Agent {
    let inside = |folder: &PathBuf| fs::read_dir(folder.join("sessions"));
    let files = folders.iter().flat_map(inside).flatten().flatten();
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
        let root = folder("claude");
        let folder = root.join("sessions");
        fs::create_dir_all(&folder).unwrap();
        let folders = [root.clone(), root.join("not-there")];
        let now = 100_000_000;
        let look = |running: fn(u32) -> bool| claude(&folders, now, running);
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
        fs::remove_dir_all(root).unwrap();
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
}
