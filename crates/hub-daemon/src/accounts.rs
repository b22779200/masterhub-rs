//! How much of the AI accounts is left, asked from the official program of each service.
//!
//! The programs are Claude Code (`claude`), Codex (`codex`) and Antigravity (`agy`). Each one signs
//! in by itself and keeps its own credentials: nothing here reads, stores or sends them. An
//! additional account is a folder of its own that is handed to the program.
//!
//! Nothing is asked unless something shows it, and what the programs say besides the limits is
//! dropped.
use crate::server::ApiResult;
use hub_win32::helper::{Helper, Next, Trouble};
use hub_win32::sensors::clock_at;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long after the last question something still counts as shown.
const PATIENCE: Duration = Duration::from_secs(8);
/// How long a program may take to answer.
const ANSWER: Duration = Duration::from_secs(30);
/// Asked by hand, not more often than this.
const BY_HAND: Duration = Duration::from_secs(15);
/// How long the user may take to sign in.
const SIGN_IN: Duration = Duration::from_secs(15 * 60);
/// What a program says about the time can be a little old already.
const LATE: u64 = 2 * 3600 * 1000;
/// Marks a folder that was made here.
const OURS: &str = "masterhub-account.txt";
const HOUR: Duration = Duration::from_secs(3600);
/// Older than this says nothing any more, in milliseconds.
const OLD: u64 = 24 * 3600 * 1000;
/// What the user can choose, in minutes. 0 is only by hand.
const PACES: [u64; 7] = [0, 1, 5, 10, 15, 30, 60];
/// `agy` is not asked more often.
const AGY_PACE: u64 = 2;
const MOST_ACCOUNTS: usize = 12;
/// The account that the program itself uses.
const USUAL: u32 = 0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Service {
    Claude,
    Codex,
    Antigravity,
}
use Service::{Antigravity, Claude, Codex};
impl Service {
    pub const ALL: [Self; 3] = [Claude, Codex, Antigravity];
    fn name(self) -> &'static str {
        match self {
            Claude => "claude",
            Codex => "codex",
            Antigravity => "antigravity",
        }
    }
    fn named(name: &Value) -> Option<Self> {
        let name = name.as_str()?;
        Self::ALL.into_iter().find(|service| service.name() == name)
    }
    /// What tells the program to use another folder. Antigravity has no such thing.
    fn variable(self) -> Option<&'static str> {
        match self {
            Claude => Some("CLAUDE_CONFIG_DIR"),
            Codex => Some("CODEX_HOME"),
            Antigravity => None,
        }
    }
    /// Where the program keeps its things for this user, unless it was told otherwise.
    fn usual_folder(self) -> Option<PathBuf> {
        let folder = match self {
            Claude => ".claude",
            Codex => ".codex",
            Antigravity => return None,
        };
        let told = self.variable().and_then(std::env::var_os);
        told.map(PathBuf::from)
            .or_else(|| Some(user_folder()?.join(folder)))
    }
    fn login(self) -> &'static [&'static str] {
        match self {
            Claude => &["auth", "login"],
            Codex | Antigravity => &["login"],
        }
    }
    fn logout(self) -> &'static [&'static str] {
        match self {
            Claude => &["auth", "logout"],
            Codex | Antigravity => &["logout"],
        }
    }
}

fn user_folder() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

/* ---------- limits ---------- */

/// How long it takes until a limit begins again, in minutes that have begun.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Reset(pub u32);
impl Reset {
    fn of(moment: u64, now: u64) -> Option<Self> {
        let left = moment.checked_sub(now)?.div_ceil(60 * 1000);
        Some(Self(u32::try_from(left).ok()?))
    }
    /// `5D14H`, `3H07M` or `45M`.
    pub fn text(self) -> String {
        let (hours, minutes) = (self.0 / 60, self.0 % 60);
        match (hours / 24, hours % 24) {
            (0, 0) => format!("{minutes}M"),
            (0, hours) => format!("{hours}H{minutes:02}M"),
            (days, hours) => format!("{days}D{hours:02}H"),
        }
    }
}

/// The name of an account as far as there is room for it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Nick([u8; 48], u8);
impl Nick {
    pub fn new(name: &str) -> Self {
        let mut end = name.len().min(48);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        let mut bytes = [0; 48];
        bytes[..end].copy_from_slice(&name.as_bytes()[..end]);
        Self(bytes, end as u8)
    }
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.0[..usize::from(self.1)]).unwrap_or_default()
    }
}
impl std::fmt::Debug for Nick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

/// One of several accounts of a service: its name, and its number for the colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Whose {
    pub name: Nick,
    pub at: u8,
}

/// What is left of one limit of an account, in percent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Limit {
    pub left: u8,
    pub resets: Option<Reset>,
}
impl Limit {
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
    pub fn json(self) -> Value {
        json!({"session": self.session.map(Limit::json), "week": self.week.map(Limit::json)})
    }
}

/// A limit as a program told it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Told {
    left: u8,
    /// In milliseconds since 1970.
    resets: Option<u64>,
}
impl Told {
    fn used(percent: f64, resets: Option<u64>) -> Self {
        let left = 100 - percent.round().clamp(0.0, 100.0) as u8;
        Self { left, resets }
    }
    /// `None` once it has begun again: how much is left then is not known yet.
    fn at(self, now: u64) -> Option<Limit> {
        if self.resets.is_some_and(|at| at <= now) {
            return None;
        }
        let resets = self.resets.and_then(|at| Reset::of(at, now));
        Some(Limit {
            left: self.left,
            resets,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Answer {
    session: Option<Told>,
    week: Option<Told>,
}
impl Answer {
    fn known(self) -> Option<Self> {
        (self.session.is_some() || self.week.is_some()).then_some(self)
    }
    fn at(self, now: u64) -> Option<Usage> {
        let limit = |told: Option<Told>| told.and_then(|told| told.at(now));
        let (session, week) = (limit(self.session), limit(self.week));
        (session.is_some() || week.is_some()).then_some(Usage { session, week })
    }
}

/* ---------- what the programs say ---------- */

/// The answer of `claude -p /usage`. The text is made for people:
/// `Current session: 56% used · 3h 37m of 5h · resets Dec 26, 6pm (Asia/Taipei)`.
fn claude_answer(text: &str, now: u64) -> Option<Answer> {
    let limit = |beginning: &str| {
        let mut lines = text.lines().map(str::trim);
        let line = lines.find_map(|line| line.strip_prefix(beginning))?;
        let (percent, rest) = line.trim_start().split_once('%')?;
        if !rest.trim_start().starts_with("used") {
            return None;
        }
        let resets = rest.split_once("resets ").map(|(_, when)| when);
        let resets = resets.and_then(|when| moment_of(when, now));
        Some(Told::used(percent.trim().parse().ok()?, resets))
    };
    Answer {
        session: limit("Current session:"),
        week: limit("Current week (all models):"),
    }
    .known()
}

/// `Dec 26, 6:59pm (…)` or `6pm (…)`, by the clock of this computer, in milliseconds since 1970.
fn moment_of(text: &str, now: u64) -> Option<u64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const MINUTE: u64 = 60 * 1000;
    let text = text.split('(').next()?.trim();
    let (date, time) = match text.rsplit_once(", ") {
        Some((date, time)) => (Some(date), time),
        None => (None, text),
    };
    let date = match date {
        Some(date) => {
            let (month, day) = date.split_once(' ')?;
            let month = MONTHS.iter().position(|name| *name == month)? as u8 + 1;
            // A year may follow.
            let day = day.split(',').next()?;
            Some((month, day.trim().parse::<u8>().ok()?))
        }
        None => None,
    };
    let (time, afternoon) = match time.trim() {
        time if time.ends_with("am") => (time.strip_suffix("am")?, false),
        time => (time.strip_suffix("pm")?, true),
    };
    let (hour, minute) = time.trim().split_once(':').unwrap_or((time.trim(), "0"));
    let (hour, minute) = (hour.parse::<u8>().ok()?, minute.parse::<u8>().ok()?);
    if !(1..=12).contains(&hour) || minute > 59 {
        return None;
    }
    let hour = hour % 12 + if afternoon { 12 } else { 0 };
    // The moment at which the clock shows this, which may just be over. It is searched because
    // clocks are changed.
    let first = now.saturating_sub(LATE);
    let first = first - first % MINUTE;
    let shows = |at: &u64| clock_at(*at).is_some_and(|clock| clock.minute == minute);
    let first = (0..60).map(|n| first + n * MINUTE).find(shows)?;
    (0..24 * 9).map(|n| first + n * 60 * MINUTE).find(|at| {
        clock_at(*at).is_some_and(|clock| {
            clock.hour == hour
                && clock.minute == minute
                && date.is_none_or(|date| date == (clock.month, clock.day))
        })
    })
}

/// The result of `account/rateLimits/read`. An account can have only one of the two windows.
fn codex_answer(result: &Value) -> Option<Answer> {
    let mut answer = Answer::default();
    for name in ["primary", "secondary"] {
        let window = &result["rateLimits"][name];
        let Some(used) = window["usedPercent"].as_f64() else {
            continue;
        };
        let resets = window["resetsAt"].as_u64().map(|at| at * 1000);
        let told = Some(Told::used(used, resets));
        let minutes = window["windowDurationMins"].as_u64();
        match minutes.unwrap_or(if name == "primary" { 300 } else { 10080 }) {
            0..=1440 => answer.session = told,
            _ => answer.week = told,
        }
    }
    answer.known()
}

/// The answer of `agy usage --json`. Its first group are the models of Google itself.
fn agy_answer(report: &Value) -> Option<Answer> {
    let groups = report["command"]["data"]["groups"].as_array()?;
    let google = |group: &&Value| group["name"].as_str().is_some_and(|n| n.contains("Gemini"));
    let group = groups.iter().find(google).or_else(|| groups.first())?;
    let window = |name: &str| {
        let buckets = group["buckets"].as_array()?;
        let bucket = buckets.iter().find(|bucket| bucket["window"] == name)?;
        let left = bucket["remaining_fraction"].as_f64()?;
        let resets = bucket["reset_time"].as_str().and_then(utc);
        Some(Told::used(100.0 - left * 100.0, resets))
    };
    Answer {
        session: window("5h"),
        week: window("weekly"),
    }
    .known()
}

/// `2026-12-26T22:07:59Z`, in milliseconds since 1970.
fn utc(text: &str) -> Option<u64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let numbers = |text: &str, by: char| -> Option<[u64; 3]> {
        let parts: Option<Vec<_>> = text.split(by).map(|n| n.parse().ok()).collect();
        parts?.try_into().ok()
    };
    let [year, month, day] = numbers(date, '-')?;
    let [hour, minute, second] = numbers(time.split('.').next()?, ':')?;
    if !(1970..9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Years that begin in March have the day of the leap year at their end.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    let days = days.checked_sub(719_468)?;
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000)
}

/* ---------- asking ---------- */

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum State {
    #[default]
    Unknown,
    Fine,
    /// The program is not installed.
    Missing,
    SignedOut,
    /// It took the question for a task, which costs some of the account. It is not asked again
    /// before it has changed.
    TooOld,
    Failed,
}
impl State {
    fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Fine => "fine",
            Self::Missing => "missing",
            Self::SignedOut => "signed_out",
            Self::TooOld => "too_old",
            Self::Failed => "failed",
        }
    }
}

/// Where a program is: in one of the folders of `PATH` or where its installer puts it. Only whole
/// paths count, so that nothing in the current folder is started.
fn program(service: Service) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<_> = std::env::split_paths(&path).collect();
    let known = [
        ("USERPROFILE", r".local\bin"),
        ("LOCALAPPDATA", r"agy\bin"),
        ("APPDATA", "npm"),
    ];
    folders.extend(known.iter().filter_map(|(variable, inside)| {
        Some(PathBuf::from(std::env::var_os(variable)?).join(inside))
    }));
    folders.retain(|folder| folder.is_absolute());
    find_program(service, &folders)
}
fn find_program(service: Service, folders: &[PathBuf]) -> Option<PathBuf> {
    // npm puts only scripts into the folder; the program is among its modules.
    let places: &[&str] = match service {
        Claude => &[
            "claude.exe",
            r"node_modules\@anthropic-ai\claude-code\bin\claude.exe",
        ],
        Codex => &[
            "codex.exe",
            r"node_modules\@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe",
            r"node_modules\@openai\codex\node_modules\@openai\codex-win32-arm64\vendor\aarch64-pc-windows-msvc\bin\codex.exe",
        ],
        Antigravity => &["agy.exe"],
    };
    let all = (folders.iter()).flat_map(|folder| places.iter().map(|place| folder.join(place)));
    all.into_iter().find(|file| file.is_file())
}

/// When a program was changed, to notice a new version.
fn version_of(program: &Path) -> u64 {
    let changed = fs::metadata(program).and_then(|about| about.modified());
    changed.map_or(0, milliseconds)
}
fn milliseconds(time: SystemTime) -> u64 {
    let since = time.duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}
fn now() -> u64 {
    milliseconds(SystemTime::now())
}

/// Everything that is needed to start the program for one account.
struct Call {
    service: Service,
    program: PathBuf,
    variables: Vec<(&'static str, Option<OsString>)>,
    /// An empty folder, so that the program finds no project.
    place: PathBuf,
}
impl Call {
    fn new(service: Service, program: PathBuf, folder: Option<&Path>, place: &Path) -> Self {
        // With a key the programs would tell about that, and use it, instead of the subscription.
        let mut variables = vec![
            ("ANTHROPIC_API_KEY", None),
            ("ANTHROPIC_AUTH_TOKEN", None),
            ("OPENAI_API_KEY", None),
            ("CLAUDECODE", None),
            ("AGY_CLI_DISABLE_AUTO_UPDATE", Some("true".into())),
        ];
        if let (Some(folder), Some(variable)) = (folder, service.variable()) {
            variables.push((variable, Some(folder.into())));
        }
        Self {
            service,
            program,
            variables,
            place: place.to_owned(),
        }
    }
    fn helper<'a>(&'a self, args: &'a [&'a str]) -> Helper<'a> {
        Helper {
            program: &self.program,
            args,
            variables: &self.variables,
            folder: &self.place,
        }
    }

    fn ask(&self, stop: &AtomicBool) -> Result<Answer, State> {
        match self.service {
            Claude => self.ask_claude(stop),
            Codex => self.ask_codex(stop),
            Antigravity => self.ask_agy(stop),
        }
    }

    /// The exit code and what it said.
    fn read(&self, args: &[&str], stop: &AtomicBool) -> Result<(Option<i32>, String), State> {
        let mut text = String::new();
        let goes_on = || !stop.load(Ordering::Acquire);
        let ended = self.helper(args).talk(None, ANSWER, goes_on, |line| {
            text.push_str(line);
            text.push('\n');
            Next::Listen
        });
        Ok((ended.map_err(trouble)?, text))
    }

    fn ask_claude(&self, stop: &AtomicBool) -> Result<Answer, State> {
        // The limits are part of the program and cost nothing. Should a version take the question
        // for a task, it may use no tools and almost nothing of the account.
        let args = [
            "-p",
            "/usage",
            "--output-format",
            "json",
            "--no-session-persistence",
            "--safe-mode",
            "--tools",
            "",
            "--strict-mcp-config",
            "--model",
            "haiku",
            "--max-budget-usd",
            "0.01",
        ];
        let (_, text) = self.read(&args, stop)?;
        let report: Value = serde_json::from_str(&text).map_err(|_| State::Failed)?;
        claude_report(&report, now())
    }

    fn ask_codex(&self, stop: &AtomicBool) -> Result<Answer, State> {
        let hello = json!({"id": 1, "method": "initialize", "params": {"clientInfo":
            {"name": "masterhub", "title": "Starlatch", "version": env!("CARGO_PKG_VERSION")}}});
        let mut answer = Err(State::Failed);
        let goes_on = || !stop.load(Ordering::Acquire);
        let ended =
            self.helper(&["app-server"])
                .talk(Some(&hello.to_string()), ANSWER, goes_on, |line| {
                    let said: Value = serde_json::from_str(line).unwrap_or_default();
                    match said["id"].as_u64() {
                        Some(1) if said["result"].is_object() => {
                            let question = json!({"id": 2, "method": "account/rateLimits/read"});
                            Next::Say(format!("{}\n{question}", json!({"method": "initialized"})))
                        }
                        Some(2) => {
                            answer = codex_report(&said);
                            Next::Enough
                        }
                        Some(1) => Next::Enough,
                        _ => Next::Listen,
                    }
                });
        ended.map_err(trouble)?;
        answer
    }

    fn ask_agy(&self, stop: &AtomicBool) -> Result<Answer, State> {
        // Without an account, `usage` could begin to sign in.
        if self.read(&["login", "--status"], stop)?.0 != Some(0) {
            return Err(State::SignedOut);
        }
        let (_, text) = self.read(&["usage", "--json"], stop)?;
        let report: Value = serde_json::from_str(&text).map_err(|_| State::Failed)?;
        agy_answer(&report).ok_or(State::Failed)
    }
}

fn trouble(trouble: Trouble) -> State {
    match trouble {
        Trouble::DidNotStart | Trouble::TookTooLong | Trouble::Stopped => State::Failed,
    }
}

fn claude_report(report: &Value, now: u64) -> Result<Answer, State> {
    let spent = report["total_cost_usd"].as_f64().unwrap_or(0.0) > 0.0;
    if spent || report["num_turns"].as_u64().unwrap_or(0) > 0 {
        return Err(State::TooOld);
    }
    if report["is_error"] == true {
        return Err(State::Failed);
    }
    let text = report["result"].as_str().ok_or(State::Failed)?;
    if let Some(answer) = claude_answer(text, now) {
        return Ok(answer);
    }
    // Without a subscription it tells what the session has cost instead.
    let subscribed = text.contains("subscription");
    Err(if subscribed {
        State::Failed
    } else {
        State::SignedOut
    })
}

fn codex_report(said: &Value) -> Result<Answer, State> {
    if let Some(answer) = codex_answer(&said["result"]) {
        return Ok(answer);
    }
    let error = said["error"]["message"].as_str().unwrap_or_default();
    let signed_out = error.contains("authentication") || error.contains("log in");
    Err(if signed_out {
        State::SignedOut
    } else {
        State::Failed
    })
}

/* ---------- accounts ---------- */

#[derive(Clone, PartialEq, Debug)]
struct Account {
    service: Service,
    /// [`USUAL`] or a number that is used only once.
    id: u32,
    name: String,
    /// A folder that was there before. Otherwise it is one of ours.
    folder: Option<PathBuf>,
}
impl Account {
    fn usual(service: Service, name: &str) -> Self {
        Self {
            service,
            id: USUAL,
            name: name.to_owned(),
            folder: None,
        }
    }
    fn from(value: &Value) -> Option<Self> {
        let service = Service::named(&value["service"])?;
        service.variable()?;
        Some(Self {
            service,
            id: u32::try_from(value["id"].as_u64()?)
                .ok()
                .filter(|id| *id != USUAL)?,
            name: value["name"].as_str()?.chars().take(40).collect(),
            folder: value["folder"].as_str().map(PathBuf::from),
        })
    }
    fn json(&self) -> Value {
        let folder = self.folder.as_ref().map(|folder| folder.to_string_lossy());
        json!({"service": self.service.name(), "id": self.id, "name": self.name, "folder": folder})
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Settings {
    minutes: u64,
    on: [bool; 3],
    /// Which account the keys and the dial show.
    shown: [u32; 3],
    accounts: Vec<Account>,
    /// What the user calls the account that each program itself uses.
    usual_names: [String; 3],
    next_id: u32,
    /// The version of Claude Code that cannot tell its limits.
    refused: u64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            minutes: 5,
            on: [true; 3],
            shown: [USUAL; 3],
            accounts: Vec::new(),
            usual_names: Default::default(),
            next_id: 1,
            refused: 0,
        }
    }
}
impl Settings {
    fn from(value: &Value) -> Self {
        let usual = Self::default();
        let accounts = value["accounts"].as_array().into_iter().flatten();
        let mut accounts: Vec<_> = accounts.filter_map(Account::from).collect();
        accounts.truncate(MOST_ACCOUNTS);
        let above = accounts.iter().map(|account| account.id + 1).max();
        let mut settings = Self {
            minutes: (value["minutes"].as_u64())
                .filter(|minutes| PACES.contains(minutes))
                .unwrap_or(usual.minutes),
            on: Service::ALL.map(|service| value["on"][service.name()] != false),
            shown: Service::ALL
                .map(|service| value["shown"][service.name()].as_u64())
                .map(|id| id.and_then(|id| u32::try_from(id).ok()).unwrap_or(USUAL)),
            usual_names: Service::ALL.map(|service| {
                let name = value["usual_names"][service.name()].as_str();
                name.unwrap_or_default().chars().take(40).collect()
            }),
            next_id: (value["next_id"].as_u64())
                .and_then(|id| u32::try_from(id).ok())
                .unwrap_or(1)
                .max(above.unwrap_or(1)),
            refused: value["refused"].as_u64().unwrap_or(0),
            accounts,
        };
        settings.tidy();
        settings
    }
    /// What is shown has to be there.
    fn tidy(&mut self) {
        for service in Service::ALL {
            let shown = self.shown[service as usize];
            if self.account(service, shown).is_none() {
                self.shown[service as usize] = USUAL;
            }
        }
    }
    fn json(&self) -> Value {
        let accounts: Vec<_> = self.accounts.iter().map(Account::json).collect();
        let each = |of: &dyn Fn(usize) -> Value| -> Value {
            let all = Service::ALL.map(|service| (service.name().to_owned(), of(service as usize)));
            Value::Object(all.into_iter().collect())
        };
        json!({"minutes": self.minutes, "on": each(&|n| json!(self.on[n])),
            "shown": each(&|n| json!(self.shown[n])), "accounts": accounts,
            "usual_names": each(&|n| json!(self.usual_names[n])),
            "next_id": self.next_id, "refused": self.refused})
    }
    fn usual(&self, service: Service) -> Account {
        Account::usual(service, &self.usual_names[service as usize])
    }
    fn account(&self, service: Service, id: u32) -> Option<Account> {
        if id == USUAL {
            return Some(self.usual(service));
        }
        let mut accounts = self.accounts.iter();
        let account = accounts.find(|account| account.service == service && account.id == id);
        account.cloned()
    }
    fn all(&self) -> Vec<Account> {
        let of = |service: Service| {
            let more = self.accounts.iter().filter(move |a| a.service == service);
            std::iter::once(self.usual(service)).chain(more.cloned())
        };
        Service::ALL.into_iter().flat_map(of).collect()
    }
}

/// What is known of one account.
#[derive(Clone, Default, Debug)]
struct Known {
    state: State,
    /// When something wanted to show it.
    asked: Option<Instant>,
    /// When the program was asked.
    tried: Option<Instant>,
    failures: u32,
    /// The user does not want to wait.
    at_once: bool,
    /// The last answer and when it came.
    answer: Option<(u64, Answer)>,
}
impl Known {
    fn is_due(&self, pace: Option<Duration>) -> bool {
        let Some(tried) = self.tried else {
            return self.at_once || pace.is_some();
        };
        self.at_once || pace.is_some_and(|pace| tried.elapsed() >= wait_after(pace, self.failures))
    }
    fn take(&mut self, answer: Result<Answer, State>, now: u64) {
        match answer {
            Ok(answer) => {
                (self.state, self.failures) = (State::Fine, 0);
                self.answer = Some((now, answer));
            }
            Err(state) => {
                self.state = state;
                self.failures = self.failures.saturating_add(1);
                // It may belong to somebody else.
                if state == State::SignedOut {
                    self.answer = None;
                }
            }
        }
    }
    fn usage(&self, now: u64) -> Option<Usage> {
        let (at, answer) = self.answer?;
        (now.saturating_sub(at) < OLD).then(|| answer.at(now))?
    }
}

/// After every failure twice as long, up to an hour.
fn wait_after(pace: Duration, failures: u32) -> Duration {
    (pace * (1 << failures.min(6))).min(HOUR.max(pace))
}

struct Inner {
    path: PathBuf,
    settings: Settings,
    known: Vec<((Service, u32), Known)>,
    /// The account for which the program signs in now.
    signing_in: Option<(Service, u32)>,
}
impl Inner {
    fn known(&mut self, service: Service, id: u32) -> &mut Known {
        let key = (service, id);
        let at = self.known.iter().position(|(other, _)| *other == key);
        let at = at.unwrap_or_else(|| {
            self.known.push((key, Known::default()));
            self.known.len() - 1
        });
        &mut self.known[at].1
    }
    fn pace(&self, service: Service) -> Option<Duration> {
        let minutes = match (self.settings.minutes, service) {
            (0, _) => return None,
            (minutes, Antigravity) => minutes.max(AGY_PACE),
            (minutes, _) => minutes,
        };
        Some(Duration::from_secs(minutes * 60))
    }
    /// The next account that something shows and whose limits are not fresh.
    fn next(&mut self) -> Option<Account> {
        let mut all = self.settings.all().into_iter();
        all.find(|account| {
            let key = (account.service, account.id);
            let pace = self.pace(account.service);
            let on = self.settings.on[account.service as usize] && self.signing_in != Some(key);
            let known = self.known(account.service, account.id);
            on && known.asked.is_some_and(|at| at.elapsed() < PATIENCE) && known.is_due(pace)
        })
    }
    fn save(&self, settings: &Settings) -> Result<(), (u16, &'static str)> {
        let tmp = self.path.with_extension("tmp");
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))
            .and_then(|()| fs::write(&tmp, settings.json().to_string()))
            .and_then(|()| fs::rename(&tmp, &self.path))
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))
    }
    fn change(&mut self, settings: Settings) -> Result<(), (u16, &'static str)> {
        self.save(&settings)?;
        self.settings = settings;
        Ok(())
    }
    fn folder(&self, account: &Account) -> Option<PathBuf> {
        if account.id == USUAL {
            return None;
        }
        let own = || self.own_folder(account);
        Some(account.folder.clone().unwrap_or_else(own))
    }
    fn all_folders(&self) -> PathBuf {
        self.path.with_file_name("ai-accounts")
    }
    /// Makes the folder of a new account and marks it as ours.
    fn make_folder(&self, account: &Account) -> std::io::Result<()> {
        fs::create_dir_all(self.all_folders())?;
        let folder = self.own_folder(account);
        // Not one that is there already, whoever made it.
        fs::create_dir(&folder)?;
        fs::write(folder.join(OURS), mark_of(account))
    }
    /// The folder of an account if it was made here and nothing leads somewhere else.
    fn made_here(&self, account: &Account) -> Option<PathBuf> {
        let folder = self.own_folder(account);
        let mark = folder.join(OURS);
        let real = is_real(&self.all_folders()) && is_real(&folder) && is_real(&mark);
        let ours = real && fs::read_to_string(mark).is_ok_and(|text| text == mark_of(account));
        ours.then_some(folder)
    }
    fn own_folder(&self, account: &Account) -> PathBuf {
        let name = format!("{}-{}", account.service.name(), account.id);
        self.all_folders().join(name)
    }
    fn call(&self, account: &Account) -> Option<Call> {
        let place = self.all_folders().join("empty");
        fs::create_dir_all(&place).ok()?;
        let program = program(account.service)?;
        let folder = self.folder(account);
        Some(Call::new(
            account.service,
            program,
            folder.as_deref(),
            &place,
        ))
    }
}

fn mark_of(account: &Account) -> String {
    let (service, id) = (account.service.name(), account.id);
    format!("MasterHUB made this folder for the account {service}-{id} and removes it with it.\n")
}
/// Whether it is there and no link of any kind.
fn is_real(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|about| !about.file_type().is_symlink())
}

/// Looks again whose folder it is: signing out takes a while, and it may be another one by now.
fn remove_folder(inner: &Mutex<Inner>, account: &Account) {
    let folder = lock(inner).made_here(account);
    if let Some(folder) = folder {
        let _ = fs::remove_dir_all(folder);
    }
}

pub(crate) struct Accounts {
    inner: Arc<Mutex<Inner>>,
    simulated: bool,
    computer: bool,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl Accounts {
    pub fn open(config_path: &Path, simulated: bool, computer: bool) -> Self {
        let path = config_path.with_file_name("ai-accounts.json");
        let saved = fs::read(&path).ok();
        let saved: Option<Value> = saved.and_then(|raw| serde_json::from_slice(&raw).ok());
        let settings = saved.as_ref().map(Settings::from).unwrap_or_default();
        let inner = Arc::new(Mutex::new(Inner {
            path,
            settings,
            known: Vec::new(),
            signing_in: None,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let mut thread = None;
        if !simulated && computer {
            let (inner, stop) = (Arc::clone(&inner), Arc::clone(&stop));
            let name = std::thread::Builder::new().name("ai-accounts".into());
            thread = name.spawn(move || watch(&inner, &stop)).ok();
        }
        Self {
            inner,
            simulated,
            computer,
            stop,
            thread,
        }
    }

    /// What is left of this account, or of the one that was chosen for all keys and the dial.
    /// Whose it is counts only where there are several.
    pub fn latest(&self, service: Service, id: Option<u32>) -> (Option<Whose>, Option<Usage>) {
        let inner = &mut *lock(&self.inner);
        let id = id.unwrap_or(inner.settings.shown[service as usize]);
        let all = self.of(inner, service, Some(id));
        let one = all.iter().find(|(other, ..)| *other == id);
        let several = all.len() > 1;
        one.map_or((None, None), |(_, whose, usage)| {
            (several.then_some(*whose), *usage)
        })
    }

    /// What is left of the first accounts of this service.
    pub fn compare(&self, service: Service) -> [Option<(Whose, Option<Usage>)>; 3] {
        let inner = &mut *lock(&self.inner);
        let mut all = self.of(inner, service, None).into_iter().take(3);
        [(); 3].map(|()| all.next().map(|(_, whose, usage)| (whose, usage)))
    }
    /// `only`: the one that somebody wants to see. Without it, the first ones.
    fn of(
        &self,
        inner: &mut Inner,
        service: Service,
        only: Option<u32>,
    ) -> Vec<(u32, Whose, Option<Usage>)> {
        let on = inner.settings.on[service as usize];
        let all = inner.settings.all().into_iter();
        let all: Vec<_> = all.filter(|a| a.service == service).collect();
        let mut told = Vec::new();
        for (at, account) in all.into_iter().enumerate() {
            let name = match account.name.as_str() {
                "" => hub_lang::tr("原本"),
                name => name,
            };
            let whose = Whose {
                name: Nick::new(name),
                at: at as u8,
            };
            let wanted = only.map_or(at < 3, |id| id == account.id);
            let usage = match (on && wanted, self.simulated) {
                (false, _) => None,
                (true, true) => Some(pretended(service, at)),
                (true, false) => {
                    let known = inner.known(service, account.id);
                    known.asked = Some(Instant::now());
                    known.usage(now())
                }
            };
            told.push((account.id, whose, usage));
        }
        told
    }

    /// Where the programs write down what they do: the usual folder and those of the accounts.
    pub fn folders(&self, service: Service) -> Vec<PathBuf> {
        let inner = lock(&self.inner);
        let more = inner.settings.accounts.iter();
        let more = more.filter(|account| account.service == service);
        let more = more.filter_map(|account| inner.folder(account));
        let mut folders: Vec<_> = service.usual_folder().into_iter().chain(more).collect();
        folders.sort();
        folders.dedup();
        folders
    }

    /// Everything for the page. While the page is open, all accounts are kept fresh.
    pub fn describe(&self) -> Value {
        let mut inner = lock(&self.inner);
        let now = now();
        let mut accounts = Vec::new();
        for account in inner.settings.all() {
            let key = (account.service, account.id);
            let signing_in = inner.signing_in == Some(key);
            let known = inner.known(account.service, account.id);
            known.asked = Some(Instant::now());
            let (state, usage) = if self.simulated {
                (
                    State::Fine,
                    Some(pretended(account.service, account.id as usize)),
                )
            } else {
                (known.state, known.usage(now))
            };
            let at = known.answer.and_then(|(at, _)| clock_at(at));
            let at = at.map(|at| format!("{:02}:{:02}", at.hour, at.minute));
            accounts.push(json!({"service": account.service.name(), "id": account.id,
                "name": account.name, "own": account.folder.is_none(), "state": state.name(),
                "usage": usage.map(Usage::json), "at": at, "signing_in": signing_in}));
        }
        let settings = inner.settings.json();
        json!({"minutes": settings["minutes"], "paces": PACES, "on": settings["on"],
            "shown": settings["shown"], "accounts": accounts, "simulated": self.simulated})
    }

    /// Changes only what is mentioned: `minutes`, `on` and `shown`.
    pub fn configure(&self, raw: &[u8]) -> ApiResult {
        const WRONG: (u16, &str) = (400, "沒有這種設定");
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let mut inner = lock(&self.inner);
        let mut settings = inner.settings.clone();
        if !body["minutes"].is_null() {
            let minutes = body["minutes"].as_u64().ok_or(WRONG)?;
            settings.minutes = Some(minutes).filter(|n| PACES.contains(n)).ok_or(WRONG)?;
        }
        for service in Service::ALL {
            let on = &body["on"][service.name()];
            if !on.is_null() {
                settings.on[service as usize] = on.as_bool().ok_or(WRONG)?;
            }
            let shown = &body["shown"][service.name()];
            if !shown.is_null() {
                let id = shown.as_u64().and_then(|id| u32::try_from(id).ok());
                let id = id.filter(|id| settings.account(service, *id).is_some());
                settings.shown[service as usize] = id.ok_or(WRONG)?;
            }
        }
        inner.change(settings)?;
        drop(inner);
        Ok(self.describe())
    }

    /// Asks again without waiting, unless that has just been done.
    pub fn refresh(&self) -> ApiResult {
        let mut inner = lock(&self.inner);
        for ((service, _), known) in &mut inner.known {
            let pause = match service {
                Antigravity => Duration::from_secs(AGY_PACE * 60),
                _ => BY_HAND,
            };
            known.at_once |= known.tried.is_none_or(|at| at.elapsed() >= pause);
        }
        drop(inner);
        Ok(self.describe())
    }

    /// `folder`: one that the program uses already. Without it the account gets one of its own.
    pub fn add(&self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).unwrap_or_default();
        let service = Service::named(&body["service"]).ok_or((400, "沒有這種設定"))?;
        let variable = service.variable();
        variable.ok_or((400, "反重力目前只能用一個帳號"))?;
        let name = name_in(&body)?;
        let folder = match body["folder"].as_str().map(str::trim) {
            None | Some("") => None,
            Some(folder) => Some(existing_folder(service, folder)?),
        };
        let mut inner = lock(&self.inner);
        let mut settings = inner.settings.clone();
        if settings.accounts.len() >= MOST_ACCOUNTS {
            return Err((409, "帳號太多了，請先移除不用的"));
        }
        if folder.is_some() && settings.accounts.iter().any(|a| a.folder == folder) {
            return Err((409, "這個資料夾已經加過了"));
        }
        let mut account = Account {
            service,
            id: settings.next_id,
            name,
            folder,
        };
        if account.folder.is_none() {
            // A number whose folder is there already belongs to something else.
            while fs::symlink_metadata(inner.own_folder(&account)).is_ok() {
                account.id += 1;
            }
            let made = inner.make_folder(&account);
            made.map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))?;
        }
        let id = account.id;
        settings.next_id = id + 1;
        settings.accounts.push(account);
        inner.change(settings)?;
        drop(inner);
        let mut all = self.describe();
        all["added"] = json!(id);
        Ok(all)
    }

    pub fn rename(&self, raw: &[u8]) -> ApiResult {
        let account = self.named(raw)?;
        let body: Value = serde_json::from_slice(raw).unwrap_or_default();
        let name = name_in(&body)?;
        let mut inner = lock(&self.inner);
        let mut settings = inner.settings.clone();
        if account.id == USUAL {
            settings.usual_names[account.service as usize] = name;
        } else {
            let mut all = settings.accounts.iter_mut();
            let one = all.find(|a| (a.service, a.id) == (account.service, account.id));
            one.ok_or((404, "找不到這個帳號，請重新整理"))?.name = name;
        }
        inner.change(settings)?;
        drop(inner);
        Ok(self.describe())
    }

    /// Opens the program where the user signs in. Nothing of that passes through here.
    pub fn sign_in(&self, raw: &[u8]) -> ApiResult {
        let account = self.named(raw)?;
        self.only_on_this_computer()?;
        let mut inner = lock(&self.inner);
        if inner.signing_in.is_some() {
            return Err((409, "已經有一個登入視窗，請先完成或關掉它"));
        }
        let call = inner.call(&account);
        let call = call.ok_or((422, "這台電腦還沒安裝這家的官方程式"))?;
        let window = call.helper(account.service.login()).show();
        let mut window = window.map_err(|_| (500, "登入視窗打不開，請再試一次"))?;
        let key = (account.service, account.id);
        inner.signing_in = Some(key);
        drop(inner);
        let (inner, stop) = (Arc::clone(&self.inner), Arc::clone(&self.stop));
        std::thread::spawn(move || {
            let begun = Instant::now();
            while matches!(window.try_wait(), Ok(None)) {
                if stop.load(Ordering::Acquire) || begun.elapsed() > SIGN_IN {
                    // Only the program itself: the browser that it opened is the user's.
                    let _ = window.kill();
                    let _ = window.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let mut inner = lock(&inner);
            inner.signing_in = None;
            let known = inner.known(key.0, key.1);
            (known.at_once, known.failures) = (true, 0);
        });
        Ok(self.describe())
    }

    /// Forgets an account. One of ours is signed out, and its folder goes with it.
    pub fn remove(&self, raw: &[u8]) -> ApiResult {
        let account = self.named(raw)?;
        if account.id == USUAL {
            return Err((400, "這是官方程式自己的帳號，不能從這裡移除"));
        }
        let mut inner = lock(&self.inner);
        let key = (account.service, account.id);
        if inner.signing_in == Some(key) {
            return Err((409, "已經有一個登入視窗，請先完成或關掉它"));
        }
        let mut settings = inner.settings.clone();
        settings.accounts.retain(|a| (a.service, a.id) != key);
        settings.tidy();
        inner.change(settings)?;
        inner.known.retain(|(other, _)| *other != key);
        if account.folder.is_none() && inner.made_here(&account).is_some() {
            let call = inner.call(&account);
            let may_ask = self.computer && !self.simulated;
            let inner = Arc::clone(&self.inner);
            std::thread::spawn(move || {
                if let Some(call) = call.filter(|_| may_ask) {
                    let never = AtomicBool::new(false);
                    let _ = call.read(account.service.logout(), &never);
                }
                remove_folder(&inner, &account);
            });
        }
        drop(inner);
        Ok(self.describe())
    }

    fn named(&self, raw: &[u8]) -> Result<Account, (u16, &'static str)> {
        const WRONG: (u16, &str) = (404, "找不到這個帳號，請重新整理");
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let service = Service::named(&body["service"]).ok_or(WRONG)?;
        let id = body["id"].as_u64().and_then(|id| u32::try_from(id).ok());
        let settings = &lock(&self.inner).settings;
        settings.account(service, id.ok_or(WRONG)?).ok_or(WRONG)
    }
    fn only_on_this_computer(&self) -> Result<(), (u16, &'static str)> {
        match self.computer && !self.simulated {
            true => Ok(()),
            false => Err((422, "虛擬體驗不能登入帳號")),
        }
    }
}
impl Drop for Accounts {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn name_in(body: &Value) -> Result<String, (u16, &'static str)> {
    let name = body["name"].as_str().unwrap_or_default().trim();
    let fits = !name.is_empty() && name.chars().count() <= 40;
    let plain = fits && !name.chars().any(char::is_control);
    plain
        .then(|| name.to_owned())
        .ok_or((400, "請幫這個帳號取個名字"))
}

/// A folder on this computer in which the program has been used.
fn existing_folder(service: Service, folder: &str) -> Result<PathBuf, (u16, &'static str)> {
    let path = PathBuf::from(folder.trim_matches('"'));
    let bytes = path.as_os_str().as_encoded_bytes();
    let on_a_drive = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if !on_a_drive || !path.is_absolute() || !path.is_dir() {
        return Err((400, "找不到這個資料夾，請填完整的位置"));
    }
    let signs: &[&str] = match service {
        Claude => &[".credentials.json", ".claude.json", "sessions"],
        _ => &["auth.json", "config.toml", "sessions"],
    };
    if !signs.iter().any(|sign| path.join(sign).exists()) {
        return Err((400, "這個資料夾不是這家官方程式用過的"));
    }
    Ok(path)
}

/// `at`: a further account of the service, which has other numbers.
fn pretended(service: Service, at: usize) -> Usage {
    let (session, week) = match service {
        _ if at > 0 => (33, 64),
        Claude => (58, 71),
        Codex => (96, 22),
        Antigravity => (84, 7),
    };
    let limit = |left, resets| {
        let resets = Some(resets);
        Some(Limit { left, resets })
    };
    Usage {
        session: limit(session, Reset(3 * 60 + 7)),
        week: limit(week, Reset((5 * 24 + 14) * 60)),
    }
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks one program after the other.
fn watch(inner: &Mutex<Inner>, stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        let mut state = lock(inner);
        let Some(account) = state.next() else {
            drop(state);
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let call = state.call(&account);
        let refused = state.settings.refused;
        let known = state.known(account.service, account.id);
        (known.tried, known.at_once) = (Some(Instant::now()), false);
        drop(state);
        let version = call.as_ref().map_or(0, |call| version_of(&call.program));
        let answer = match &call {
            None => Err(State::Missing),
            Some(_) if account.service == Claude && refused == version && version > 0 => {
                Err(State::TooOld)
            }
            Some(call) => call.ask(stop),
        };
        let mut state = lock(inner);
        if answer == Err(State::TooOld) && refused != version {
            let mut settings = state.settings.clone();
            settings.refused = version;
            // If it cannot be saved it is still known until the end.
            let _ = state.save(&settings);
            state.settings = settings;
        }
        // It may have been removed meanwhile.
        if state
            .settings
            .account(account.service, account.id)
            .is_some()
        {
            let known = state.known(account.service, account.id);
            known.take(answer, now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 24 * 3600 * 1000;
    const NOW: u64 = 1_798_272_000_000;
    fn told(left: u8, resets: Option<u64>) -> Option<Told> {
        Some(Told { left, resets })
    }
    fn folder(name: &str) -> PathBuf {
        let name = format!("masterhub-accounts-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
    fn open(folder: &Path, simulated: bool) -> Accounts {
        Accounts::open(&folder.join("profiles.json"), simulated, false)
    }
    fn say(value: Value) -> Vec<u8> {
        value.to_string().into_bytes()
    }

    #[test]
    fn claude_tells_people_and_us() {
        let text = "You are currently using your subscription to power your Claude Code usage\n\n\
            Current session: 56% used · 3h 37m of 5h · resets Dec 26, 6:30pm (Asia/Taipei)\n\
            Current week (all models): 48% used · day 7 of 7 · resets Dec 28, 8am (Asia/Taipei)\n\
            Last 24h · 1570 requests · 8 sessions\n  78%  Start fresh";
        let answer = claude_answer(text, NOW).unwrap();
        let (session, week) = (answer.session.unwrap(), answer.week.unwrap());
        assert_eq!((session.left, week.left), (44, 52));
        // Only Windows is asked for the local time.
        if cfg!(windows) {
            let clock = |told: Told| {
                let clock = clock_at(told.resets.unwrap()).unwrap();
                (clock.month, clock.day, clock.hour, clock.minute)
            };
            assert_eq!(clock(session), (12, 26, 18, 30));
            assert_eq!(clock(week), (12, 28, 8, 0));
            let today = clock_at(moment_of("12am", NOW).unwrap()).unwrap();
            assert_eq!((today.hour, today.minute), (0, 0));
        }
        let fresh = claude_answer("Current session: 0% used", NOW).unwrap();
        assert_eq!((fresh.session, fresh.week), (told(100, None), None));
        for text in [
            "",
            "Current session: soon",
            "Current session: 5% left",
            "Total cost: 5% used",
        ] {
            assert_eq!(claude_answer(text, NOW), None, "{text}");
        }
        for text in [
            "13pm",
            "0am",
            "5:60pm",
            "Foo 3, 5pm",
            "Dec x, 5pm",
            "18:00",
            "",
        ] {
            assert_eq!(moment_of(text, NOW), None, "{text}");
        }
    }

    #[test]
    fn a_question_that_costs_something_is_not_asked_again() {
        let report = |turns: u64, cost: f64, text: &str| {
            let report = json!({"num_turns": turns, "total_cost_usd": cost, "result": text});
            claude_report(&report, NOW).map(|answer| answer.session.unwrap().left)
        };
        assert_eq!(report(0, 0.0, "Current session: 10% used"), Ok(90));
        assert_eq!(
            report(1, 0.0, "Current session: 10% used"),
            Err(State::TooOld)
        );
        assert_eq!(report(0, 0.12, "It is a path."), Err(State::TooOld));
        let costs = "Estimated cost:        $0.0000";
        assert_eq!(report(0, 0.0, costs), Err(State::SignedOut));
        let later = "You are currently using your subscription";
        assert_eq!(report(0, 0.0, later), Err(State::Failed));
    }

    #[test]
    fn codex_says_how_long_each_window_is() {
        let window = |used: u64, minutes: u64| json!({"usedPercent": used, "windowDurationMins": minutes, "resetsAt": NOW / 1000 + 60});
        let limits = |first: Value, second: Value| json!({"result": {"rateLimits": {"primary": first, "secondary": second}}});
        let at = Some(NOW + 60_000);
        let both = codex_report(&limits(window(40, 300), window(10, 10080))).unwrap();
        assert_eq!((both.session, both.week), (told(60, at), told(90, at)));
        let week = codex_report(&limits(window(3, 10080), Value::Null)).unwrap();
        assert_eq!((week.session, week.week), (None, told(97, at)));
        let nothing = codex_report(&limits(Value::Null, Value::Null));
        assert_eq!(nothing, Err(State::Failed));
        let text = "codex account authentication required to read rate limits";
        let error = codex_report(&json!({"id": 2, "error": {"code": -32600, "message": text}}));
        assert_eq!(error, Err(State::SignedOut));
    }

    #[test]
    fn antigravity_shows_the_models_of_google() {
        let bucket = |window: &str, left: f64, at: Value| json!({"window": window, "remaining_fraction": left, "reset_time": at});
        let other =
            json!({"name": "Claude and GPT models", "buckets": [bucket("5h", 1.0, Value::Null)]});
        let google = json!({"name": "Gemini Models", "buckets": [
            bucket("weekly", 0.1095, json!("2026-12-26T22:07:59Z")), bucket("5h", 0.918, Value::Null)]});
        let report = |groups: Value| json!({"command": {"data": {"groups": groups}}});
        let answer = agy_answer(&report(json!([other, google]))).unwrap();
        assert_eq!(answer.session, told(92, None));
        assert_eq!(answer.week, told(11, Some(1_798_322_879_000)));
        assert_eq!(agy_answer(&report(json!([]))), None);
        assert_eq!(utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(utc("2028-02-29T12:00:01.5Z"), Some(1_835_438_401_000));
        for wrong in [
            "2026-13-01T00:00:00Z",
            "2026-12-26",
            "0001-01-01T00:00:00Z",
            "xZ",
        ] {
            assert_eq!(utc(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_limit_that_has_begun_again_is_unknown() {
        let answer = Answer {
            session: told(20, Some(NOW + 1000)),
            week: told(70, Some(NOW + 3 * DAY)),
        };
        let mut known = Known::default();
        assert_eq!(known.usage(NOW), None);
        known.take(Ok(answer), NOW);
        let usage = known.usage(NOW).unwrap();
        assert_eq!(
            (usage.session.unwrap().left, usage.week.unwrap().left),
            (20, 70)
        );
        assert_eq!(usage.week.unwrap().resets, Some(Reset(3 * 24 * 60)));
        assert_eq!(usage.session.unwrap().resets, Some(Reset(1)));
        // What was heard stays when the next question fails, but not for ever.
        known.take(Err(State::Failed), NOW + 2000);
        let usage = known.usage(NOW + 2000).unwrap();
        assert_eq!((usage.session, usage.week.unwrap().left), (None, 70));
        assert_eq!(known.usage(NOW + DAY), None);
        known.take(Err(State::SignedOut), NOW + 3000);
        assert_eq!(known.usage(NOW + 3000), None);
        let texts = [1, 59, 60, 187, 1439, 1440, 8040].map(|minutes| Reset(minutes).text());
        assert_eq!(
            texts,
            ["1M", "59M", "1H00M", "3H07M", "23H59M", "1D00H", "5D14H"]
        );
    }

    #[test]
    fn failures_are_followed_by_longer_waits() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        let waits = [0, 1, 2, 5, 40].map(|n| wait_after(minutes(5), n));
        assert_eq!(waits, [5, 10, 20, 60, 60].map(minutes));
        let ago = |seconds: u64| Instant::now().checked_sub(Duration::from_secs(seconds));
        let mut known = Known::default();
        assert!(known.is_due(Some(minutes(5))) && !known.is_due(None));
        known.tried = ago(6 * 60);
        assert!(known.is_due(Some(minutes(5))) && !known.is_due(None));
        known.failures = 1;
        assert!(!known.is_due(Some(minutes(5))));
        known.at_once = true;
        assert!(known.is_due(Some(minutes(5))) && known.is_due(None));
    }

    #[test]
    fn only_what_is_shown_and_wanted_is_asked() {
        let folder = folder("next");
        let accounts = open(&folder, false);
        let next = || lock(&accounts.inner).next().map(|account| account.service);
        assert_eq!(next(), None);
        assert_eq!(accounts.latest(Codex, None), (None, None));
        assert_eq!(next(), Some(Codex));
        accounts
            .configure(&say(json!({"on": {"codex": false}})))
            .unwrap();
        // The page, which shows all of them, has just been answered.
        assert_eq!(next(), Some(Claude));
        accounts
            .configure(&say(json!({"on": {"codex": true}, "minutes": 0})))
            .unwrap();
        assert_eq!(next(), None);
        accounts.refresh().unwrap();
        assert_eq!(next(), Some(Claude));
        lock(&accounts.inner).signing_in = Some((Claude, USUAL));
        assert_eq!(next(), Some(Codex));
        assert_eq!(lock(&accounts.inner).pace(Antigravity), None);
        lock(&accounts.inner).settings.minutes = 1;
        let pace = lock(&accounts.inner).pace(Antigravity);
        assert_eq!(pace, Some(Duration::from_secs(120)));
        drop(accounts);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn accounts_are_added_chosen_and_removed() {
        let folder = folder("add");
        let accounts = open(&folder, false);
        let add = |value: Value| accounts.add(&say(value));
        let wrong = |value: Value| add(value).unwrap_err().0;
        assert_eq!(wrong(json!({"service": "codex", "name": " "})), 400);
        assert_eq!(wrong(json!({"service": "antigravity", "name": "a"})), 400);
        assert_eq!(wrong(json!({"service": "other", "name": "a"})), 400);
        let used = folder.join("used");
        fs::create_dir_all(&used).unwrap();
        let existing = json!({"service": "codex", "name": "work", "folder": used});
        assert_eq!(wrong(existing.clone()), 400, "nothing of Codex is in there");
        for place in ["used", r"\\server\share\codex", r"\\?\C:\", "C:"] {
            let there = json!({"service": "codex", "name": "a", "folder": place});
            assert_eq!(wrong(there), 400, "{place}");
        }
        fs::write(used.join("auth.json"), "{}").unwrap();
        if cfg!(windows) {
            assert_eq!(add(existing.clone()).unwrap()["added"], 1);
            assert_eq!(wrong(existing), 409);
            assert!(accounts.folders(Codex).contains(&used));
        }
        let added = add(json!({"service": "claude", "name": "home"})).unwrap()["added"].clone();
        let own = folder.join("ai-accounts").join(format!("claude-{added}"));
        assert!(accounts.folders(Claude).contains(&own));
        assert!(own.is_dir());
        let choose = json!({"shown": {"claude": added}, "minutes": 15});
        assert_eq!(
            accounts.configure(&say(choose)).unwrap()["shown"]["claude"],
            added
        );
        for wrong in [
            json!({"minutes": 2}),
            json!({"shown": {"codex": 99}}),
            json!({"on": {"codex": 1}}),
        ] {
            assert_eq!(accounts.configure(&say(wrong)).unwrap_err().0, 400);
        }
        drop(accounts);

        let accounts = open(&folder, false);
        let all = accounts.describe();
        assert_eq!(
            (&all["minutes"], &all["shown"]["claude"]),
            (&json!(15), &added)
        );
        // It shows no folder, which could hold the name of the user.
        assert!(!all.to_string().contains("used"));
        let of = |id: &Value| say(json!({"service": "claude", "id": id}));
        assert_eq!(accounts.remove(&of(&json!(0))).unwrap_err().0, 400);
        assert_eq!(accounts.remove(&of(&json!(77))).unwrap_err().0, 404);
        let left = accounts.remove(&of(&added)).unwrap();
        assert_eq!(left["shown"]["claude"], 0);
        for _ in 0..200 {
            if !own.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!own.exists());
        if cfg!(windows) {
            let codex = say(json!({"service": "codex", "id": 1}));
            accounts.remove(&codex).unwrap();
            assert!(used.join("auth.json").exists(), "this folder is not ours");
        }
        let again = add_id(&accounts);
        assert!(again > added.as_u64().unwrap());
        drop(accounts);
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn only_folders_that_were_made_here_are_removed() {
        let folder = folder("ours");
        let accounts = open(&folder, false);
        let all = folder.join("ai-accounts");
        let foreign = all.join("claude-1");
        fs::create_dir_all(&foreign).unwrap();
        fs::write(foreign.join("own.txt"), "x").unwrap();
        // The number of a folder that was there before is not used.
        assert_eq!(add_id(&accounts), 2);
        let remove = |id: u64| {
            let one = say(json!({"service": "claude", "id": id}));
            accounts.remove(&one).unwrap();
            std::thread::sleep(Duration::from_millis(300));
        };
        // Without the mark it is left alone.
        fs::remove_file(all.join("claude-2").join(OURS)).unwrap();
        remove(2);
        assert!(all.join("claude-2").is_dir());
        // The same when the folder with all of them leads somewhere else.
        assert_eq!(add_id(&accounts), 3);
        let elsewhere = folder.join("elsewhere");
        fs::rename(&all, &elsewhere).unwrap();
        #[cfg(windows)]
        {
            let made = std::process::Command::new("cmd")
                .args(["/d", "/c", "mklink", "/J"])
                .args([&all, &elsewhere])
                .output();
            assert!(made.unwrap().status.success());
            assert!(all.join("claude-3").join(OURS).exists());
        }
        remove(3);
        assert!(elsewhere.join("claude-3").is_dir());
        assert!(elsewhere.join("claude-1").join("own.txt").exists());
        drop(accounts);
        let _ = fs::remove_dir(&all);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_that_was_replaced_while_signing_out_is_kept() {
        let folder = folder("replaced");
        let accounts = open(&folder, false);
        let id = add_id(&accounts);
        let account = Account {
            service: Claude,
            id: u32::try_from(id).unwrap(),
            name: String::new(),
            folder: None,
        };
        let own = lock(&accounts.inner).own_folder(&account);
        let moved = folder.join("moved");
        fs::rename(&own, &moved).unwrap();
        fs::create_dir(&own).unwrap();
        fs::write(own.join("other.txt"), "x").unwrap();
        remove_folder(&accounts.inner, &account);
        assert!(own.join("other.txt").exists() && moved.join(OURS).exists());
        // With the right one back it is removed.
        fs::rename(&own, folder.join("other")).unwrap();
        fs::rename(&moved, &own).unwrap();
        remove_folder(&accounts.inner, &account);
        assert!(!own.exists());
        drop(accounts);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn a_reset_that_is_just_over_is_not_tomorrow() {
        let now = moment_of("4pm", NOW).unwrap();
        let clock = clock_at(now).unwrap();
        let earlier = [
            "3:59pm",
            &format!("Dec {}, 3:59pm (Asia/Taipei)", clock.day),
        ]
        .map(|text| moment_of(text, now));
        assert_eq!(earlier, [Some(now - 60_000); 2]);
        let old = claude_answer("Current session: 100% used, resets 3:59pm", now).unwrap();
        assert_eq!(old.at(now), None);
        assert_eq!(moment_of("8:59pm", now), Some(now + 299 * 60_000));
    }

    #[test]
    fn antigravity_is_asked_by_hand_every_two_minutes_at_most() {
        let folder = folder("by-hand");
        let accounts = open(&folder, false);
        accounts.describe();
        let ago = |seconds: u64| Instant::now().checked_sub(Duration::from_secs(seconds));
        for (_, known) in &mut lock(&accounts.inner).known {
            known.tried = ago(20);
        }
        accounts.refresh().unwrap();
        let at_once = |service| lock(&accounts.inner).known(service, USUAL).at_once;
        assert_eq!(
            [Claude, Codex, Antigravity].map(at_once),
            [true, true, false]
        );
        drop(accounts);
        let _ = fs::remove_dir_all(folder);
    }

    fn add_id(accounts: &Accounts) -> u64 {
        let added = accounts.add(&say(json!({"service": "claude", "name": "next"})));
        added.unwrap()["added"].as_u64().unwrap()
    }

    #[test]
    fn nothing_is_started_for_the_virtual_device() {
        let folder = folder("virtual");
        let accounts = open(&folder, true);
        assert!(accounts.thread.is_none());
        assert_eq!(
            accounts.latest(Claude, None),
            (None, Some(pretended(Claude, 0)))
        );
        let usual = say(json!({"service": "claude", "id": 0}));
        assert_eq!(accounts.sign_in(&usual).unwrap_err().0, 422);
        accounts
            .configure(&say(json!({"on": {"claude": false}})))
            .unwrap();
        assert_eq!(accounts.latest(Claude, None), (None, None));
        drop(accounts);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_key_can_show_an_account_of_its_own() {
        let folder = folder("own");
        let accounts = open(&folder, true);
        // There is only one, so nothing says whose it is.
        assert_eq!(accounts.latest(Claude, Some(USUAL)).0, None);
        let id = add_id(&accounts) as u32;
        let name = |id| {
            let (whose, usage) = accounts.latest(Claude, id);
            (usage.unwrap().session.unwrap().left, whose.unwrap())
        };
        let (first, second) = (name(None), name(Some(id)));
        assert_eq!((first.0, first.1.at), (58, 0));
        assert_eq!((second.0, second.1.at), (33, 1));
        assert_eq!(
            (first.1.name.text(), second.1.name.text()),
            ("原本", "next")
        );
        let call = |id: u32, name: &str| {
            accounts.rename(&say(json!({"service": "claude", "id": id, "name": name})))
        };
        call(USUAL, " 公司 ").unwrap();
        call(id, &"長".repeat(40)).unwrap();
        for wrong in ["", " ", "a\nb", &"長".repeat(41)] {
            assert_eq!(call(id, wrong).unwrap_err().0, 400);
        }
        assert_eq!(call(77, "x").unwrap_err().0, 404);
        assert_eq!(name(Some(id)).1.name.text(), "長".repeat(16));
        let all = accounts.compare(Claude);
        assert!(all[2].is_none() && all[1].unwrap().0.at == 1);
        // One that is gone shows nothing, not somebody else's.
        assert_eq!(accounts.latest(Claude, Some(77)), (None, None));
        drop(accounts);
        let accounts = open(&folder, true);
        let (whose, _) = accounts.latest(Claude, Some(USUAL));
        assert_eq!(whose.unwrap().name.text(), "公司");
        drop(accounts);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn broken_settings_become_usual_ones() {
        let settings = Settings::from(
            &json!({"minutes": 3, "on": {"codex": "x"}, "shown": {"codex": 9},
            "accounts": [{"service": "codex", "id": 0, "name": "a"}, {"service": "antigravity", "id": 2, "name": "a"}, 5,
                {"service": "claude", "id": 4, "name": "ok"}]}),
        );
        assert_eq!((settings.minutes, settings.shown), (5, [0; 3]));
        assert_eq!((settings.accounts.len(), settings.next_id), (1, 5));
        assert_eq!(Settings::from(&settings.json()), settings);
    }

    #[test]
    fn programs_are_found_where_they_are_installed() {
        let folder = folder("programs");
        let npm = folder.join("npm");
        let inside = npm.join("node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin");
        fs::create_dir_all(&inside).unwrap();
        fs::write(npm.join("codex.cmd"), "").unwrap();
        fs::write(inside.join("codex.exe"), "").unwrap();
        let folders = [folder.join("none"), npm];
        assert_eq!(find_program(Claude, &folders), None);
        if cfg!(windows) {
            let found = find_program(Codex, &folders).unwrap();
            assert!(found.is_file() && found.ends_with("codex.exe"));
        }
        fs::remove_dir_all(folder).unwrap();
    }

    /// Asks the programs of this computer: `cargo test -p hub-daemon real_programs -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the programs and their accounts"]
    fn real_programs() {
        let folder = folder("real");
        for service in Service::ALL {
            let call = Call::new(service, program(service).unwrap(), None, &folder);
            let started = Instant::now();
            let answer = call.ask(&AtomicBool::new(false));
            println!("{service:?} {answer:?} {:?}", started.elapsed());
            println!("{:?}", answer.unwrap().at(now()));
            if service.variable().is_some() {
                let empty = folder.join(service.name());
                fs::create_dir_all(&empty).unwrap();
                let call = Call::new(service, program(service).unwrap(), Some(&empty), &folder);
                assert_eq!(call.ask(&AtomicBool::new(false)), Err(State::SignedOut));
            }
        }
        let _ = fs::remove_dir_all(folder);
    }
}
