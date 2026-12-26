//! Which language everything is in: the one of Windows until the user chooses another one.
use crate::server::ApiResult;
use hub_flow::AppConfig;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const AUTO: &str = "auto";

pub(crate) struct Language {
    path: PathBuf,
    /// The language of this computer.
    system: &'static str,
    chosen: Option<&'static str>,
}

/// The language of Windows, such as `de-AT`.
pub(crate) fn of_this_computer() -> Option<String> {
    hub_win32::language::of_windows()
}

fn known(code: &str) -> Option<&'static str> {
    let mut all = hub_lang::all().map(|(code, _)| code);
    all.find(|known| *known == code)
}

impl Language {
    pub fn open(config_path: &Path, system: Option<String>) -> Self {
        let path = config_path.with_file_name("language.json");
        let saved = fs::read(&path).ok();
        let saved: Option<Value> = saved.and_then(|raw| serde_json::from_slice(&raw).ok());
        let chosen = saved.and_then(|saved| known(saved["language"].as_str()?));
        let system = system.map_or(hub_lang::ORIGINAL, |locale| hub_lang::nearest(&locale));
        hub_lang::choose(chosen.unwrap_or(system));
        Self {
            path,
            system,
            chosen,
        }
    }

    pub fn describe(&self) -> Value {
        let all = hub_lang::all().map(|(code, name)| json!({"code": code, "name": name}));
        json!({"chosen": self.chosen.unwrap_or(AUTO), "system": self.system,
            "languages": all.collect::<Vec<_>>(), "texts": hub_lang::texts(hub_lang::current())})
    }

    /// `{"language": "de"}`, or `auto` for the one of Windows. Tells the one before.
    pub fn put(&mut self, raw: &[u8]) -> Result<&'static str, (u16, &'static str)> {
        const WRONG: (u16, &str) = (400, "沒有這種語言");
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let chosen = match body["language"].as_str().ok_or(WRONG)? {
            AUTO => None,
            code => Some(known(code).ok_or(WRONG)?),
        };
        let tmp = self.path.with_extension("tmp");
        let text = json!({"language": chosen.unwrap_or(AUTO)}).to_string();
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))
            .and_then(|()| fs::write(&tmp, text))
            .and_then(|()| fs::rename(&tmp, &self.path))
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))?;
        let before = hub_lang::current();
        self.chosen = chosen;
        hub_lang::choose(chosen.unwrap_or(self.system));
        Ok(before)
    }
}

/// `/api/language/de`: the texts of one language, to look at it without choosing it.
pub(crate) fn texts(code: &str) -> ApiResult {
    hub_lang::texts(code).ok_or((404, "沒有這種語言"))
}

/// Keys and pages that still have the name that the program gave them get it in the language in
/// use. Names of the user stay. Tells whether anything has changed.
pub(crate) fn rename(config: &mut AppConfig, before: &str) -> bool {
    let now = hub_lang::current();
    let mut changed = false;
    let mut follow = |name: &mut String, first: &str| {
        if let Some(new) = hub_lang::renamed(name, first, before, now).filter(|new| new != name) {
            *name = new;
            changed = true;
        }
    };
    for profile in &mut config.profiles {
        follow(&mut profile.name, "");
        for binding in &mut profile.bindings {
            let first = crate::pictures::usual_name(&binding.action);
            follow(&mut binding.label, first);
        }
    }
    changed
}
