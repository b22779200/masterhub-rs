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
}
pub(crate) struct Backlight(Mutex<State>);

impl Backlight {
    pub fn open(config_path: &Path) -> Self {
        let path = config_path.with_file_name("backlight.json");
        let raw = fs::read(&path).ok();
        let settings = raw.and_then(|raw| serde_json::from_slice(&raw).ok());
        Self(Mutex::new(State {
            path,
            settings: settings.as_ref().and_then(Settings::from),
            touched: Instant::now(),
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
    /// Somebody uses a module. Whether the screens were dim.
    pub fn touch(&self) -> bool {
        let mut state = self.state();
        let quiet = state.touched.elapsed().as_secs();
        state.touched = Instant::now();
        let after = state.settings.and_then(|settings| settings.dim_after);
        after.is_some_and(|after| quiet >= after)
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
        let tmp = state.path.with_extension("tmp");
        fs::create_dir_all(state.path.parent().unwrap_or(Path::new(".")))
            .and_then(|()| fs::write(&tmp, settings.json().to_string()))
            .and_then(|()| fs::rename(&tmp, &state.path))
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))?;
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
        fs::remove_dir_all(folder).unwrap();
    }
}
