//! The light of the base tells the user something: an AI waits for an answer or has finished, a
//! limit is almost used up, or time is up. Each of them is asked for on its own.
//!
//! While nobody has asked for the first three, nothing is read for them.
use crate::accounts::Service;
use crate::agents::Doing;
use crate::gauges::Gauges;
use crate::server::ApiResult;
use hub_flow::Glow;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const PACE: Duration = Duration::from_secs(1);
/// How long it tells what has happened. Waiting is told until it is over.
const FINISHED: Duration = Duration::from_secs(20);
const LOW: Duration = Duration::from_secs(60);
const TRIAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum About {
    Waiting,
    Finished,
    Low,
}
impl About {
    const ALL: [Self; 3] = [Self::Waiting, Self::Finished, Self::Low];
    fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Finished => "finished",
            Self::Low => "low",
        }
    }
    /// They have to look different from each other and from the red of a timer.
    pub fn light(self) -> ([u8; 3], Glow) {
        let color = match self {
            Self::Waiting => [120, 80, 255],
            Self::Finished => [40, 220, 110],
            Self::Low => [255, 120, 0],
        };
        (color, Glow::Breathing)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Settings {
    waiting: bool,
    finished: bool,
    low: bool,
    /// At so many percent left, a limit is almost used up.
    below: u8,
    timer: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            waiting: false,
            finished: false,
            low: false,
            below: 10,
            timer: true,
        }
    }
}
impl Settings {
    fn from(body: &Value) -> Option<Self> {
        let on = |name: &str| body[name].as_bool();
        let below = body["below"].as_u64().filter(|n| (1..=50).contains(n))?;
        Some(Self {
            waiting: on("waiting")?,
            finished: on("finished")?,
            low: on("low")?,
            below: below as u8,
            timer: on("timer")?,
        })
    }
    fn json(self) -> Value {
        json!({"waiting": self.waiting, "finished": self.finished, "low": self.low,
            "below": self.below, "timer": self.timer})
    }
}

struct State {
    path: PathBuf,
    settings: Settings,
    looked: Option<Instant>,
    waiting: bool,
    /// What Claude Code and Codex did when they were looked at last.
    doing: [Option<Doing>; 2],
    /// Whether a limit was low, for each account.
    low: HashMap<(Service, u8, bool), bool>,
    until: HashMap<&'static str, Instant>,
    trial: Option<(About, Instant)>,
}

pub(crate) struct Alerts(Mutex<State>);

/// What one look at the computer has brought.
#[derive(Default)]
struct Seen {
    doing: [Option<Doing>; 2],
    limits: Vec<((Service, u8, bool), u8)>,
}

impl Alerts {
    pub fn open(config_path: &Path) -> Self {
        let path = config_path.with_file_name("alerts.json");
        let raw = fs::read(&path).ok();
        let saved: Option<Value> = raw.and_then(|raw| serde_json::from_slice(&raw).ok());
        Self(Mutex::new(State {
            path,
            settings: (saved.as_ref().and_then(Settings::from)).unwrap_or_default(),
            looked: None,
            waiting: false,
            doing: [None; 2],
            low: HashMap::new(),
            until: HashMap::new(),
            trial: None,
        }))
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the lights flash when time is up.
    pub fn timer(&self) -> bool {
        self.state().settings.timer
    }

    /// What the base has to tell now. Looks at the computer about once a second.
    pub fn look(&self, gauges: &Gauges, now: Instant) -> Option<About> {
        let mut state = self.state();
        let due = (state.looked).is_none_or(|at| now.saturating_duration_since(at) >= PACE);
        if due {
            state.looked = Some(now);
            let settings = state.settings;
            let seen = Seen {
                doing: if settings.waiting || settings.finished {
                    gauges.doing()
                } else {
                    [None; 2]
                },
                limits: if settings.low {
                    gauges.limits()
                } else {
                    Vec::new()
                },
            };
            state.take(&seen, now);
        }
        state.tell(now)
    }

    /// The same without looking.
    pub fn now(&self) -> Value {
        self.state().tell(Instant::now()).map_or(Value::Null, |it| {
            let ([r, g, b], _) = it.light();
            json!({"about": it.name(), "color": format!("#{r:02x}{g:02x}{b:02x}")})
        })
    }

    pub fn describe(&self) -> Value {
        self.state().settings.json()
    }
    pub fn put(&self, raw: &[u8]) -> ApiResult {
        let body = serde_json::from_slice(raw).ok();
        let settings = body.as_ref().and_then(Settings::from);
        let settings = settings.ok_or((400, "請選擇要不要提醒，剩餘額度請填 1 到 50"))?;
        let mut state = self.state();
        let tmp = state.path.with_extension("tmp");
        fs::create_dir_all(state.path.parent().unwrap_or(Path::new(".")))
            .and_then(|()| fs::write(&tmp, settings.json().to_string()))
            .and_then(|()| fs::rename(&tmp, &state.path))
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))?;
        if settings.below != state.settings.below {
            state.low.clear();
        }
        state.settings = settings;
        state.looked = None;
        Ok(settings.json())
    }
    /// `{"about": …}` shows it for a moment.
    pub fn try_out(&self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).unwrap_or_default();
        let about = About::ALL.into_iter().find(|it| body["about"] == it.name());
        let about = about.ok_or((400, "沒有這種提醒"))?;
        self.state().trial = Some((about, Instant::now() + TRIAL));
        Ok(json!({"seconds": TRIAL.as_secs()}))
    }
}

impl State {
    fn take(&mut self, seen: &Seen, now: Instant) {
        self.waiting = self.settings.waiting && seen.doing.contains(&Some(Doing::Waiting));
        for (before, doing) in self.doing.iter_mut().zip(seen.doing) {
            // What was finished before the first look is no news.
            if self.settings.finished
                && doing == Some(Doing::Done)
                && before.is_some_and(|before| matches!(before, Doing::Busy | Doing::Waiting))
            {
                self.until.insert(About::Finished.name(), now + FINISHED);
            }
            *before = doing;
        }
        for (whose, left) in &seen.limits {
            let low = *left <= self.settings.below;
            if self.low.insert(*whose, low) != Some(low) && low {
                self.until.insert(About::Low.name(), now + LOW);
            }
        }
    }

    fn tell(&self, now: Instant) -> Option<About> {
        if let Some((about, until)) = self.trial {
            if now < until {
                return Some(about);
            }
        }
        let news = |about: About, wanted: bool| {
            wanted && (self.until.get(about.name())).is_some_and(|until| now < *until)
        };
        if self.waiting {
            Some(About::Waiting)
        } else if news(About::Low, self.settings.low) {
            Some(About::Low)
        } else if news(About::Finished, self.settings.finished) {
            Some(About::Finished)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &str = r#"{"waiting":true,"finished":true,"low":true,"below":10,"timer":false}"#;

    fn opened(name: &str) -> (Alerts, PathBuf) {
        let name = format!("masterhub-alerts-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        (Alerts::open(&folder.join("profiles.json")), folder)
    }
    fn after(alerts: &Alerts, seen: &Seen, now: Instant) -> Option<About> {
        let mut state = alerts.state();
        state.take(seen, now);
        state.tell(now)
    }
    fn doing(claude: Doing, codex: Doing) -> Seen {
        Seen {
            doing: [Some(claude), Some(codex)],
            ..Seen::default()
        }
    }

    #[test]
    fn nothing_is_told_until_it_is_asked_for() {
        let (alerts, folder) = opened("off");
        let now = Instant::now();
        assert!(alerts.timer(), "as it always was");
        assert_eq!(
            after(&alerts, &doing(Doing::Busy, Doing::Waiting), now),
            None
        );
        assert_eq!(after(&alerts, &doing(Doing::Done, Doing::Done), now), None);
        assert!(!folder.exists());
        for bad in ["", "{}", &ALL.replace("10", "0"), &ALL.replace("10", "51")] {
            assert_eq!(alerts.put(bad.as_bytes()).unwrap_err().0, 400);
        }
        alerts.put(ALL.as_bytes()).unwrap();
        let alerts = Alerts::open(&folder.join("profiles.json"));
        assert!(!alerts.timer() && alerts.describe()["low"] == true);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn waiting_lasts_and_the_others_are_news_for_a_while() {
        let (alerts, folder) = opened("news");
        alerts.put(ALL.as_bytes()).unwrap();
        let now = Instant::now();
        let later = |seconds| now + Duration::from_secs(seconds);
        let done = doing(Doing::Done, Doing::Idle);
        assert_eq!(after(&alerts, &done, now), None, "finished long ago");
        let waiting = doing(Doing::Waiting, Doing::Busy);
        assert_eq!(after(&alerts, &waiting, now), Some(About::Waiting));
        assert_eq!(after(&alerts, &waiting, later(900)), Some(About::Waiting));
        let done = doing(Doing::Busy, Doing::Done);
        assert_eq!(after(&alerts, &done, later(901)), Some(About::Finished));
        assert_eq!(after(&alerts, &done, later(922)), None);

        // Each limit is told when it gets low, and again only after it was not.
        let limit = |left| Seen {
            limits: vec![((Service::Claude, 0, false), left)],
            ..Seen::default()
        };
        assert_eq!(after(&alerts, &limit(11), later(1000)), None);
        assert_eq!(after(&alerts, &limit(10), later(1001)), Some(About::Low));
        assert_eq!(after(&alerts, &limit(4), later(1062)), None);
        assert_eq!(after(&alerts, &limit(100), later(1100)), None);
        assert_eq!(after(&alerts, &limit(3), later(1200)), Some(About::Low));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn each_can_be_tried_out() {
        let (alerts, _) = opened("trial");
        assert!(alerts.now().is_null());
        assert_eq!(alerts.try_out(br#"{"about":"x"}"#).unwrap_err().0, 400);
        for about in About::ALL {
            let body = json!({"about": about.name()}).to_string();
            alerts.try_out(body.as_bytes()).unwrap();
            assert_eq!(alerts.now()["about"], about.name());
        }
        assert_eq!(alerts.now()["color"], "#ff7800");
    }
}
