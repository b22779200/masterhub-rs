//! Talks to the engine, and starts it if it does not run.
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The answer of a healthy engine is short.
const LONGEST_ANSWER: u64 = 64 * 1024;
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Engine {
    pub port: u16,
    pub native: bool,
}

/// Why there is no engine. The text is for the user.
#[derive(Debug)]
pub struct Trouble(pub String);

impl Engine {
    pub fn url(self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    /// Where the engine keeps the settings. The start scripts use the same folder.
    pub fn folder(self) -> Option<PathBuf> {
        let mode = if self.native { "native" } else { "virtual" };
        Some(base()?.join(format!("{mode}-{}", self.port)))
    }

    fn ask(self, method: &str, path: &str, body: &str) -> Option<Value> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(500)).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let port = self.port;
        let length = body.len();
        // In one piece: whoever answers after the first piece and hangs up would lose the answer.
        let request = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}");
        stream.write_all(request.as_bytes()).ok()?;
        let mut answer = Vec::new();
        stream.take(LONGEST_ANSWER).read_to_end(&mut answer).ok()?;
        body_of(&answer)
    }

    /// The mode of the engine that answers, and nothing for another program on this port.
    fn running_mode(self) -> Option<String> {
        let health = self.ask("GET", "/api/health", "")?;
        health["version"].as_str()?;
        Some(health["mode"].as_str()?.to_owned())
    }

    pub fn runs(self) -> bool {
        self.running_mode().is_some()
    }

    /// The engine that runs already decides about the mode. Starting it again must not turn a
    /// trial without a device into one that takes over the modules.
    pub fn as_it_runs(self) -> Self {
        let native = self.running_mode().map(|mode| mode != "virtual");
        Self {
            native: native.unwrap_or(self.native),
            ..self
        }
    }

    fn start(self) -> Result<Child, Trouble> {
        let missing =
            || Trouble(hub_lang::tr("找不到 hub-daemon.exe，請重新安裝 MasterHub。").into());
        let own = std::env::current_exe().map_err(|_| missing())?;
        let folder = self.folder().ok_or_else(missing)?;
        std::fs::create_dir_all(&folder)
            .map_err(|_| Trouble(hub_lang::tr("設定沒有存成功，請確認磁碟還有空間").into()))?;
        Command::new(own.with_file_name("hub-daemon.exe"))
            .args(["--serve", "--mode"])
            .arg(if self.native { "native" } else { "virtual" })
            .args(["--port", &self.port.to_string(), "--tray", "--config"])
            .arg(folder.join("profiles.json"))
            .current_dir(own.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| missing())
    }

    /// Returns once the engine answers.
    pub fn make_sure(self) -> Result<(), Trouble> {
        if self.runs() {
            return Ok(());
        }
        let mut child = self.start()?;
        let since = Instant::now();
        while since.elapsed() < PATIENCE {
            if self.runs() {
                return Ok(());
            }
            if matches!(child.try_wait(), Ok(Some(_))) {
                // It refuses a second one in the same session, whatever its port.
                return Err(Trouble(hub_lang::tr("MasterHub 沒有啟動成功。可能已經有另一份在執行：請從右下角圖示選「完全結束」，再打開一次。").into()));
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        let _ = child.kill();
        Err(Trouble(hub_lang::tr("引擎在 30 秒內沒有準備好。").into()))
    }

    /// Ends the engine the usual way, which gives the modules back. True once it is gone.
    pub fn quit(self) -> bool {
        if !self.runs() {
            return true;
        }
        self.ask("POST", "/api/tray/command", r#"{"command":"shutdown"}"#);
        let since = Instant::now();
        while since.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(200));
            if !self.runs() {
                return true;
            }
        }
        false
    }
}

/// The folder of everything that this program keeps.
pub fn base() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("masterhub-rs"))
}

fn body_of(answer: &[u8]) -> Option<Value> {
    let answer = std::str::from_utf8(answer).ok()?;
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let status = head.split(' ').nth(1)?;
    (status == "200").then(|| serde_json::from_str(body).ok())?
}

/// The language chosen in the console, or that of Windows.
pub fn choose_language(folder: Option<&Path>) {
    let saved = folder.and_then(|folder| std::fs::read(folder.join("language.json")).ok());
    let saved: Option<Value> = saved.and_then(|raw| serde_json::from_slice(&raw).ok());
    let chosen = saved.is_some_and(|s| s["language"].as_str().is_some_and(hub_lang::choose));
    if !chosen {
        let system = hub_win32::language::of_windows();
        hub_lang::choose(system.map_or(hub_lang::ORIGINAL, |code| hub_lang::nearest(&code)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn answering(answer: &'static str, times: usize) -> Engine {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(times) {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 1024]);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        Engine {
            port,
            native: false,
        }
    }

    #[test]
    fn knows_the_engine_from_another_program() {
        let engine = answering(
            "HTTP/1.1 200 Response\r\nConnection: close\r\n\r\n{\"version\":\"1\",\"mode\":\"virtual\"}",
            1,
        );
        assert!(engine.runs());
        for other in [
            "HTTP/1.1 200 OK\r\n\r\n<html>",
            "HTTP/1.1 200 OK\r\n\r\n{\"version\":\"1\"}",
            "HTTP/1.1 403 No\r\n\r\n{\"version\":\"1\",\"mode\":\"x\"}",
            "nonsense",
            "",
        ] {
            assert!(!answering(other, 1).runs(), "{other}");
        }
    }

    #[test]
    fn keeps_the_mode_of_the_engine_that_runs() {
        for (mode, native) in [("virtual", false), ("native", true)] {
            let answer =
                format!("HTTP/1.1 200 OK\r\n\r\n{{\"version\":\"1\",\"mode\":\"{mode}\"}}");
            let engine = answering(answer.leak(), 1);
            let asked = Engine {
                native: !native,
                ..engine
            };
            assert_eq!(asked.as_it_runs().native, native, "{mode}");
        }
        // Without an engine it is as asked for.
        let nobody = answering("", 1);
        assert!(!nobody.as_it_runs().native);
    }

    #[test]
    fn quitting_waits_until_the_engine_is_gone() {
        // Asked whether it runs, told to end, and then it is not there any more.
        let engine = answering(
            "HTTP/1.1 200 Response\r\n\r\n{\"version\":\"1\",\"mode\":\"virtual\"}",
            2,
        );
        assert!(engine.quit());
        assert!(engine.quit(), "there is nothing to end");
    }
}
