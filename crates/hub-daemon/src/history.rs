//! The last ten states of the settings, so that a change can be taken back days later.
//!
//! Every small edit is saved at once. So a state is kept only when the edits before it are some
//! time ago, or when much changes at a time.
use crate::server::ApiResult;
use hub_flow::AppConfig;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const KEEP: usize = 10;
const PAUSE: Duration = Duration::from_secs(10 * 60);
/// So many controls lost or changed at once are more than an edit.
const MUCH: usize = 4;

pub(crate) struct History {
    folder: PathBuf,
    edited: Option<Instant>,
}
/// Where they are, for the pictures that they still use.
pub(crate) fn folder(config_path: &Path) -> PathBuf {
    config_path.with_file_name("history")
}
impl History {
    pub fn open(config_path: &Path) -> Self {
        Self {
            folder: folder(config_path),
            edited: None,
        }
    }

    /// The newest first, by the time in milliseconds since 1970.
    fn times(&self) -> Vec<u64> {
        let files = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut times: Vec<u64> = files
            .filter_map(|file| {
                let name = file.file_name().into_string().ok()?;
                name.strip_suffix(".json")?.parse().ok()
            })
            .collect();
        times.sort_unstable_by(|a, b| b.cmp(a));
        times
    }
    fn path(&self, time: u64) -> PathBuf {
        self.folder.join(format!("{time}.json"))
    }
    pub fn read(&self, time: u64) -> Option<AppConfig> {
        serde_json::from_slice(&fs::read(self.path(time)).ok()?).ok()
    }

    /// Before `old` is replaced by `new`. What cannot be kept is no reason not to save.
    pub fn before(&mut self, old: &AppConfig, new: &AppConfig) {
        let paused = self.edited.is_none_or(|at| at.elapsed() > PAUSE);
        self.edited = Some(Instant::now());
        if paused || differs_much(old, new) {
            let _ = self.keep(old);
        }
    }

    /// The next change is kept in any case.
    pub fn forget_sitting(&mut self) {
        self.edited = None;
    }

    fn keep(&self, config: &AppConfig) -> std::io::Result<()> {
        let times = self.times();
        let newest = times.first().and_then(|time| self.read(*time));
        if newest.is_some_and(|newest| same(&newest, config)) {
            return Ok(());
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let now = now.map_or(0, |since| since.as_millis() as u64);
        // Never two with the same time, also when the clock was set back.
        let now = times.first().map_or(now, |newest| now.max(newest + 1));
        fs::create_dir_all(&self.folder)?;
        let tmp = self.folder.join("new.tmp");
        fs::write(&tmp, serde_json::to_vec(config)?)?;
        fs::rename(&tmp, self.path(now))?;
        for old in times.iter().skip(KEEP - 1) {
            let _ = fs::remove_file(self.path(*old));
        }
        Ok(())
    }

    pub fn list(&self, now: &AppConfig) -> ApiResult {
        let one = |time: u64| {
            let config = self.read(time)?;
            let keys: usize = config.profiles.iter().map(|p| p.bindings.len()).sum();
            let names: Vec<_> = config.profiles.iter().map(|p| &p.name).collect();
            Some(json!({"time": time, "bindings": keys, "names": names,
                "same": same(&config, now)}))
        };
        let times = self.times().into_iter();
        let states: Vec<Value> = times.filter_map(one).collect();
        Ok(json!({ "states": states }))
    }
}

/// Whether nothing would change; which page is in use does not count.
fn same(a: &AppConfig, b: &AppConfig) -> bool {
    a.profiles == b.profiles && a.picture_turns == b.picture_turns
}

fn differs_much(old: &AppConfig, new: &AppConfig) -> bool {
    let of = |id: &str| new.profiles.iter().find(|p| p.id == id);
    let mut lost = 0;
    for page in &old.profiles {
        let Some(now) = of(&page.id) else { return true };
        let gone = page.bindings.iter().filter(|b| !now.bindings.contains(b));
        lost += gone.count();
    }
    lost >= MUCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_is_kept_per_sitting_and_before_a_large_change() {
        let base = std::env::temp_dir().join(format!("masterhub-history-{}", std::process::id()));
        let mut history = History::open(&base.join("profiles.json"));
        let named = |name: &str| {
            let mut config = AppConfig::default_starter();
            config.profiles[0].name = name.into();
            config
        };
        let count = |history: &History| history.times().len();
        assert_eq!(history.list(&named("a")).unwrap()["states"], json!([]));
        history.before(&named("a"), &named("b"));
        history.before(&named("b"), &named("c"));
        assert_eq!(count(&history), 1, "the same sitting");
        let mut other = named("c");
        other.profiles[0].id = "other".into();
        history.before(&named("c"), &other);
        history.before(&named("c"), &other);
        assert_eq!(count(&history), 2, "once is enough");
        for n in 0..12 {
            history.edited = None;
            history.before(&named(&n.to_string()), &named("x"));
        }
        let states = history.list(&named("11")).unwrap();
        let states = states["states"].as_array().unwrap();
        assert_eq!(states.len(), KEEP);
        assert_eq!(states[0]["names"], json!(["11"]));
        assert_eq!(
            (&states[0]["same"], &states[1]["same"]),
            (&json!(true), &json!(false))
        );
        let time = states[9]["time"].as_u64().unwrap();
        assert_eq!(history.read(time).unwrap().profiles[0].name, "2");
        fs::write(history.path(time), "damaged").unwrap();
        let left = history.list(&named("x")).unwrap();
        assert_eq!(left["states"].as_array().unwrap().len(), KEEP - 1);
        fs::remove_dir_all(base).unwrap();
    }
}
