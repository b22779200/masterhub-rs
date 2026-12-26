//! How bright the screens of the modules are, and that they go dim when nobody uses the modules.
//!
//! Until the user sets something, the screens are left as they are. A module forgets it without
//! power, so the thread of `pictures.rs` sends it again after every reconnect.
use crate::server::ApiResult;
use hub_hal::ModuleModel;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Settings {
    keys: u8,
    dial: u8,
    /// Seconds without any movement, `None` for never.
    dim_after: Option<u64>,
    dim_to: u8,
}
impl Settings {
    fn from(body: &Value) -> Option<Self> {
        let percent = |name: &str| {
            let level = body[name].as_u64().filter(|n| (1..=100).contains(n));
            level.map(|n| n as u8)
        };
        Some(Self {
            keys: percent("keys")?,
            dial: percent("dial")?,
            dim_after: match &body["dim_after_seconds"] {
                Value::Null => None,
                value => Some(value.as_u64()?.clamp(10, 24 * 3600)),
            },
            dim_to: percent("dim_to")?,
        })
    }
    fn json(self) -> Value {
        json!({"keys": self.keys, "dial": self.dial, "dim_after_seconds": self.dim_after,
            "dim_to": self.dim_to})
    }
}

struct State {
    path: PathBuf,
    settings: Option<Settings>,
    touched: Instant,
    /// Whether everything goes off while nobody sits at the computer.
    follows: bool,
    /// Nobody does now.
    away: bool,
    /// Somebody pressed the key for it.
    off: bool,
    /// Everything that was asked for is on the modules.
    settled: bool,
}
const FOLLOWS: &str = "dark_when_away";
impl State {
    fn save(&self, settings: Option<Settings>, follows: bool) -> Result<(), (u16, &'static str)> {
        let mut all = settings.map_or_else(|| json!({}), Settings::json);
        all[FOLLOWS] = json!(follows);
        let tmp = self.path.with_extension("tmp");
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))
            .and_then(|()| fs::write(&tmp, all.to_string()))
            .and_then(|()| fs::rename(&tmp, &self.path))
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))
    }
}
pub(crate) struct Backlight(Mutex<State>);

impl Backlight {
    pub fn open(config_path: &Path) -> Self {
        let path = config_path.with_file_name("backlight.json");
        let raw = fs::read(&path).ok();
        let saved: Option<Value> = raw.and_then(|raw| serde_json::from_slice(&raw).ok());
        let follows = saved.as_ref().and_then(|saved| saved[FOLLOWS].as_bool());
        Self(Mutex::new(State {
            path,
            settings: saved.as_ref().and_then(Settings::from),
            touched: Instant::now(),
            follows: follows.unwrap_or(true),
            away: false,
            off: false,
            settled: false,
        }))
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// The level that a screen should have now, `None` to leave it alone.
    pub fn wanted(&self, model: &ModuleModel, now: Instant) -> Option<u8> {
        let state = self.state();
        let settings = state.settings?;
        let level = if *model == ModuleModel::M131E {
            settings.dial
        } else {
            settings.keys
        };
        let quiet = now.saturating_duration_since(state.touched);
        let dim = (settings.dim_after).is_some_and(|after| quiet >= Duration::from_secs(after));
        Some(if dim {
            level.min(settings.dim_to)
        } else {
            level
        })
    }
    /// Somebody uses a module. Whether the screens were dim or off.
    pub fn touch(&self) -> bool {
        let mut state = self.state();
        let quiet = state.touched.elapsed().as_secs();
        state.touched = Instant::now();
        let after = state.settings.and_then(|settings| settings.dim_after);
        std::mem::take(&mut state.off) || after.is_some_and(|after| quiet >= after)
    }
    /// Whether the screens and lights are off altogether.
    pub fn is_dark(&self) -> bool {
        let state = self.state();
        state.off || state.away && state.follows
    }
    /// Until somebody uses a module.
    pub fn switch_off(&self) {
        let mut state = self.state();
        (state.off, state.settled) = (true, false);
    }
    /// Nobody sits at the computer, or somebody is back.
    pub fn set_away(&self, away: bool) {
        let mut state = self.state();
        (state.away, state.settled, state.touched) = (away, false, Instant::now());
        state.off &= away;
    }
    pub fn settle(&self, settled: bool) {
        self.state().settled = settled;
    }
    /// Whether it is dark on the modules as well.
    pub fn has_settled(&self) -> bool {
        self.state().settled
    }
    pub fn follows(&self) -> bool {
        self.state().follows
    }
    /// `{"on": …}`
    pub fn follow(&self, raw: &[u8]) -> ApiResult {
        let body: Option<Value> = serde_json::from_slice(raw).ok();
        let on = body.and_then(|body| body["on"].as_bool());
        let on = on.ok_or((400, "請填要或不要"))?;
        let mut state = self.state();
        state.save(state.settings, on)?;
        state.follows = on;
        Ok(json!({"on": on}))
    }
    /// `null` until the user has set something.
    pub fn describe(&self) -> Value {
        self.state().settings.map_or(Value::Null, Settings::json)
    }
    pub fn put(&self, raw: &[u8]) -> ApiResult {
        let body = serde_json::from_slice(raw).ok();
        let settings = body.as_ref().and_then(Settings::from);
        let settings = settings.ok_or((400, "亮度請填 1 到 100"))?;
        let mut state = self.state();
        state.save(Some(settings), state.follows)?;
        (state.settings, state.touched) = (Some(settings), Instant::now());
        Ok(settings.json())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screens_go_dim_after_a_while_and_come_back() {
        let folder = std::env::temp_dir().join(format!("masterhub-light-{}", std::process::id()));
        let config = folder.join("profiles.json");
        let light = Backlight::open(&config);
        let (keys, dial) = (ModuleModel::M4315, ModuleModel::M131E);
        let later = Instant::now() + Duration::from_secs(9000);
        assert_eq!(light.wanted(&keys, later), None, "left alone");
        assert!(!folder.exists() && light.describe().is_null());
        let set = json!({"keys": 80, "dial": 5, "dim_after_seconds": 60, "dim_to": 10}).to_string();
        for bad in [
            "{}",
            "x",
            &set.replace("80", "0"),
            &set.replace("80", "101"),
        ] {
            assert_eq!(light.put(bad.as_bytes()).unwrap_err().0, 400);
        }
        light.put(set.as_bytes()).unwrap();
        let light = Backlight::open(&config);
        let now = Instant::now();
        let at = |model, seconds| light.wanted(model, now + Duration::from_secs(seconds));
        assert_eq!((at(&keys, 0), at(&keys, 61)), (Some(80), Some(10)));
        assert_eq!(at(&dial, 61), Some(5), "never brighter than before");
        assert!(!light.touch());
        light.put(set.replace("60", "null").as_bytes()).unwrap();
        assert_eq!(at(&keys, 9000), Some(80));

        // Off by the key until something is touched, and off while nobody is there.
        assert!(!light.is_dark());
        light.switch_off();
        assert!(light.is_dark() && light.touch() && !light.is_dark() && !light.touch());
        light.set_away(true);
        assert!(
            !light.touch() && light.is_dark(),
            "nobody is there to see it"
        );
        light.switch_off();
        light.set_away(false);
        assert!(!light.is_dark());
        assert_eq!(light.follow(b"{}").unwrap_err().0, 400);
        light.follow(br#"{"on": false}"#).unwrap();
        let light = Backlight::open(&config);
        light.set_away(true);
        assert!(!light.is_dark() && !light.follows());
        assert_eq!(light.wanted(&keys, now), Some(80), "nothing else is lost");
        fs::remove_dir_all(folder).unwrap();
    }
}
