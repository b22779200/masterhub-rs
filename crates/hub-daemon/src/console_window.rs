//! What closing the window of the console does: asked once, then remembered.
use crate::server::ApiResult;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// `keep`: the engine goes on, beside the clock. `quit`: everything ends. `ask`: not chosen yet.
const CHOICES: [&str; 3] = ["ask", "keep", "quit"];

pub(crate) struct ClosingChoice {
    path: PathBuf,
    chosen: &'static str,
}

fn known(choice: &Value) -> Option<&'static str> {
    let choice = choice.as_str()?;
    CHOICES.into_iter().find(|known| *known == choice)
}

impl ClosingChoice {
    pub fn open(config_path: &Path) -> Self {
        let path = config_path.with_file_name("window.json");
        let saved = fs::read(&path).ok();
        let saved: Option<Value> = saved.and_then(|raw| serde_json::from_slice(&raw).ok());
        let chosen = saved.and_then(|saved| known(&saved["on_close"]));
        Self {
            path,
            chosen: chosen.unwrap_or(CHOICES[0]),
        }
    }

    pub fn describe(&self) -> Value {
        json!({"on_close": self.chosen})
    }

    /// `{"on_close": "keep"}`
    pub fn put(&mut self, raw: &[u8]) -> ApiResult {
        const WRONG: (u16, &str) = (400, "沒有這種選項");
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let chosen = known(&body["on_close"]).ok_or(WRONG)?;
        let tmp = self.path.with_extension("tmp");
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))
            .and_then(|()| fs::write(&tmp, json!({"on_close": chosen}).to_string()))
            .and_then(|()| fs::rename(&tmp, &self.path))
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))?;
        self.chosen = chosen;
        Ok(self.describe())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_asked_until_chosen_and_then_remembered() {
        let folder = std::env::temp_dir().join(format!("masterhub-closing-{}", std::process::id()));
        let config = folder.join("profiles.json");
        let mut choice = ClosingChoice::open(&config);
        assert_eq!(choice.describe()["on_close"], "ask");
        for wrong in ["", "{}", r#"{"on_close":"stop"}"#, r#"{"on_close":1}"#] {
            assert_eq!(choice.put(wrong.as_bytes()).unwrap_err().0, 400);
        }
        choice.put(br#"{"on_close":"quit"}"#).unwrap();
        assert_eq!(ClosingChoice::open(&config).describe()["on_close"], "quit");
        fs::write(folder.join("window.json"), "broken").unwrap();
        assert_eq!(ClosingChoice::open(&config).describe()["on_close"], "ask");
        fs::remove_dir_all(folder).unwrap();
    }
}
