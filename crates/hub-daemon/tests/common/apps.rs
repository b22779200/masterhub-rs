//! Discord and Streamlabs Desktop as far as the daemon needs them, over pipes in memory.
use hub_integrations::{
    encode_streamlabs_line, DiscordFrame, DiscordFrameDecoder, DiscordOpcode, PipeConnector,
    PipeStream, StreamlabsLineDecoder,
};
use serde_json::{json, Value};
use std::io::{self, ErrorKind, Read, Write};
use std::sync::{Arc, Mutex};

pub const APP_ID: &str = "100000000000000001";
pub const TOKEN: &str = "fixture-token";

/// Both apps start and stop together. The clones share everything.
#[derive(Clone, Default)]
pub struct FakeApps(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    /// Counts the starts. An open pipe belongs to one of them.
    run: usize,
    is_running: bool,
    is_muted: bool,
    log: Vec<String>,
}

impl FakeApps {
    pub fn set_running(&self, is_running: bool) {
        let mut state = self.0.lock().unwrap();
        state.is_running = is_running;
        state.run += usize::from(is_running);
    }
    /// What the apps were told to do, oldest first.
    pub fn log(&self) -> Vec<String> {
        self.0.lock().unwrap().log.clone()
    }
    pub fn pipes(&self) -> Arc<dyn Fn() -> Box<dyn PipeConnector> + Send + Sync> {
        let apps = self.clone();
        Arc::new(move || Box::new(apps.clone()))
    }
}

impl PipeConnector for FakeApps {
    fn open(&mut self, name: &str) -> io::Result<Box<dyn PipeStream>> {
        let run = {
            let state = self.0.lock().unwrap();
            if !state.is_running {
                return Err(ErrorKind::NotFound.into());
            }
            state.run
        };
        let app = match name {
            "discord-ipc-0" => Decoder::Discord(DiscordFrameDecoder::new()),
            "slobs" => Decoder::Streamlabs(StreamlabsLineDecoder::new()),
            _ => return Err(ErrorKind::NotFound.into()),
        };
        Ok(Box::new(Pipe {
            apps: self.clone(),
            run,
            app,
            arriving: Vec::new(),
        }))
    }
}

enum Decoder {
    Discord(DiscordFrameDecoder),
    Streamlabs(StreamlabsLineDecoder),
}

struct Pipe {
    apps: FakeApps,
    run: usize,
    app: Decoder,
    arriving: Vec<u8>,
}

impl Pipe {
    fn is_open(&self) -> bool {
        let state = self.apps.0.lock().unwrap();
        state.is_running && state.run == self.run
    }
}

impl Read for Pipe {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if !self.is_open() {
            return Ok(0);
        }
        if self.arriving.is_empty() {
            return Err(ErrorKind::WouldBlock.into());
        }
        let count = self.arriving.len().min(buffer.len());
        buffer[..count].copy_from_slice(&self.arriving[..count]);
        self.arriving.drain(..count);
        Ok(count)
    }
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if !self.is_open() {
            return Err(ErrorKind::BrokenPipe.into());
        }
        let mut state = self.apps.0.lock().unwrap();
        match &mut self.app {
            Decoder::Discord(decoder) => {
                decoder.push(bytes);
                while let Some(frame) = decoder.next_frame().unwrap() {
                    let answer = discord(&mut state, &frame);
                    let frame = DiscordFrame::new(DiscordOpcode::Frame, answer.to_string());
                    self.arriving.extend(frame.encode().unwrap());
                }
            }
            Decoder::Streamlabs(decoder) => {
                decoder.push(bytes);
                while let Some(line) = decoder.next_line().unwrap() {
                    let answer = streamlabs(&mut state, &serde_json::from_str(&line).unwrap());
                    let line = encode_streamlabs_line(&answer.to_string()).unwrap();
                    self.arriving.extend(line);
                }
            }
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn discord(state: &mut State, frame: &DiscordFrame) -> Value {
    let message: Value = serde_json::from_str(&frame.payload).unwrap();
    if frame.opcode == DiscordOpcode::Handshake {
        assert_eq!(message["client_id"], APP_ID);
        return json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } });
    }
    let (evt, data) = match message["cmd"].as_str().unwrap() {
        "AUTHENTICATE" if message["args"]["access_token"] == TOKEN => (Value::Null, json!({})),
        "AUTHENTICATE" => {
            state.log.push("refused".into());
            (json!("ERROR"), json!({ "code": 4009 }))
        }
        "GET_VOICE_SETTINGS" => (
            Value::Null,
            json!({ "mute": false, "deaf": false, "mode": { "type": "VOICE_ACTIVITY" } }),
        ),
        "SET_VOICE_SETTINGS" => {
            state.log.push(message["args"].to_string());
            (Value::Null, json!({}))
        }
        other => panic!("unexpected {other}"),
    };
    json!({ "cmd": message["cmd"], "evt": evt, "data": data, "nonce": message["nonce"] })
}

/// Knows one scene and one microphone. A stream takes for ever to start.
fn streamlabs(state: &mut State, request: &Value) -> Value {
    let argument = &request["params"]["args"][0];
    let method = request["method"].as_str().unwrap();
    let result = match method {
        "auth" => json!(argument == TOKEN),
        "getScenes" => json!([{ "id": "scene_1", "name": "直播場景" }]),
        "makeSceneActive" => {
            state.log.push(format!("makeSceneActive {argument}"));
            json!(true)
        }
        "getSources" => {
            json!([{ "name": "麥克風", "resourceId": "mic_1", "muted": state.is_muted }])
        }
        "setMuted" => {
            state.is_muted = argument.as_bool().unwrap();
            state.log.push(format!("setMuted {argument}"));
            Value::Null
        }
        "toggleStreaming" => {
            state.log.push(method.into());
            json!({ "_type": "SUBSCRIPTION", "emitter": "PROMISE", "resourceId": "p1" })
        }
        "toggleRecording" => {
            state.log.push(method.into());
            Value::Null
        }
        other => panic!("unexpected {other}"),
    };
    json!({ "jsonrpc": "2.0", "id": request["id"], "result": result })
}
