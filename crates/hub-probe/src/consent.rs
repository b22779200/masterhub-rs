//! Real modules are only opened after a person has read what will be sent and typed a code.
use hub_win32::console::ConsolePrompt;
use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(120);
const TRIES: usize = 3;

/// Everything hub-probe may send. `hub-cmh` refuses the rest.
const LIST: &str = "
────────────────────────────────────────
接下來會對接上的模組送出這些指令：
  1. 切換軟體控制（15 鍵面板、螢幕旋鈕），結束時切回內建模式
  2. 讀取韌體版本與螢幕亮度
  3. 讀取推桿目前的位置（5 推桿）
  4. 傳送測試圖片（15 鍵面板、螢幕旋鈕）
  5. 調整螢幕亮度，結束時恢復原本亮度
  6. 改變燈光效果、顏色與亮度，不會存進模組
不會更新韌體，不會寫入永久記憶或出廠設定。
面板切到軟體控制後，畫面會先變黑，這是正常的。

This will switch the modules to software control, read firmware version, backlight and fader
positions, and may send pictures, backlight and light settings. Nothing is stored in a module.
────────────────────────────────────────
";

/// Proof that someone agreed. Only [`ask`] makes one.
pub struct Consent(());

pub trait Window {
    fn print(&mut self, text: &str) -> std::io::Result<()>;
    fn read_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>>;
}
impl Window for ConsolePrompt {
    fn print(&mut self, text: &str) -> std::io::Result<()> {
        ConsolePrompt::print(self, text)
    }
    fn read_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
        ConsolePrompt::read_line(self, timeout)
    }
}

pub fn ask() -> Result<Consent, &'static str> {
    let mut window =
        ConsolePrompt::open().map_err(|_| "refused: nobody can confirm without a window")?;
    let code = 1000 + RandomState::new().hash_one(std::process::id()) % 9000;
    ask_in(&mut window, &code.to_string())
}

fn ask_in(window: &mut impl Window, code: &str) -> Result<Consent, &'static str> {
    const NO_WINDOW: &str = "refused: the window cannot be used";
    window.print(LIST).map_err(|_| NO_WINDOW)?;
    for _ in 0..TRIES {
        window
            .print(&format!(
                "同意請輸入 {code} 再按 Enter；不同意直接按 Enter。Type {code} to agree: "
            ))
            .map_err(|_| NO_WINDOW)?;
        match window.read_line(PATIENCE).map_err(|_| NO_WINDOW)? {
            None => return Err("refused: nobody confirmed in time"),
            Some(line) if line.trim() == code => return Ok(Consent(())),
            Some(line) if line.trim().is_empty() => return Err("refused: not confirmed"),
            Some(_) => {}
        }
    }
    Err("refused: the code was wrong")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Script(Vec<Option<&'static str>>, String);
    impl Window for Script {
        fn print(&mut self, text: &str) -> std::io::Result<()> {
            self.1 += text;
            Ok(())
        }
        fn read_line(&mut self, _: Duration) -> std::io::Result<Option<String>> {
            assert!(!self.0.is_empty(), "asked too often");
            Ok(self.0.remove(0).map(String::from))
        }
    }

    #[test]
    fn only_the_right_code_is_consent() {
        for (typed, agreed) in [
            (vec![Some("1234\r\n")], true),
            (vec![Some("1243\r\n"), Some(" 1234 \r\n")], true),
            (vec![Some("\r\n")], false),
            // Ctrl+C and Ctrl+Z give an empty line.
            (vec![Some("")], false),
            (vec![None], false),
            (vec![Some("y"), Some("yes"), Some("12345")], false),
        ] {
            let mut window = Script(typed.clone(), String::new());
            assert_eq!(ask_in(&mut window, "1234").is_ok(), agreed, "{typed:?}");
            // Whoever is asked has seen the whole list first.
            assert!(window.1.starts_with(LIST));
        }
        for word in ["軟體控制", "韌體版本", "推桿", "圖片", "亮度", "燈光"] {
            assert!(LIST.contains(word));
        }
    }
}
