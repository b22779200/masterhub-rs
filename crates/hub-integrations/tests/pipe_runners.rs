//! The runners for Discord and Streamlabs, over pipes in memory and, on Windows, over real
//! named pipes. Neither app is needed.

use hub_integrations::{
    encode_streamlabs_line, ActionResult, ConnectionError, ConnectionState, DiscordAction,
    DiscordFrame, DiscordFrameDecoder, DiscordOpcode, DiscordPipeRunner, IntegrationAction,
    IntegrationError, MemorySecretStore, PipeConnector, PipeStream, PipeTimeouts, Secret,
    SecretKey, SecretStore, StreamlabsAction, StreamlabsLineDecoder, StreamlabsPipeRunner,
};
use serde_json::{json, Value};
use std::io::{self, ErrorKind, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const APP: &str = "100000000000000001";
const TOKEN: &str = "example-token";
const PRIVATE: &str = r"C:\Users\example\secret";
const MIC: &str = r#"AudioSource["mic_1"]"#;

/// Runs out in the tests, but is long enough for what has to work before.
fn quick() -> PipeTimeouts {
    PipeTimeouts {
        connect: Duration::from_millis(600),
        reply: Duration::from_millis(400),
        background: Duration::from_millis(100),
    }
}

fn patient() -> PipeTimeouts {
    PipeTimeouts {
        connect: Duration::from_secs(20),
        reply: Duration::from_secs(20),
        background: Duration::from_secs(20),
    }
}

// ---- The apps ----

/// Turns the bytes that arrive into the bytes of the answers.
trait App: Send {
    fn answer(&mut self, bytes: &[u8]) -> Vec<u8>;
}

/// Discord as far as these tests need it. `reply` gets the command and its arguments and
/// returns the data, an error code, or nothing at all.
struct MockDiscord<F> {
    decoder: DiscordFrameDecoder,
    reply: F,
}

type DiscordReply = Option<Result<Value, u16>>;

fn discord<F>(reply: F) -> MockDiscord<F>
where
    F: FnMut(&str, &Value) -> DiscordReply + Send,
{
    MockDiscord {
        decoder: DiscordFrameDecoder::new(),
        reply,
    }
}

impl<F: FnMut(&str, &Value) -> DiscordReply + Send> App for MockDiscord<F> {
    fn answer(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.decoder.push(bytes);
        let mut out = Vec::new();
        while let Some(frame) = self.decoder.next_frame().unwrap() {
            let message: Value = serde_json::from_str(&frame.payload).unwrap();
            if frame.opcode == DiscordOpcode::Handshake {
                assert_eq!(message, json!({ "v": 1, "client_id": APP }));
                let ready = json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } });
                out.extend(discord_bytes(DiscordOpcode::Frame, &ready));
                continue;
            }
            let cmd = message["cmd"].as_str().unwrap();
            let (evt, data) = match (self.reply)(cmd, &message["args"]) {
                Some(Ok(data)) => (Value::Null, data),
                Some(Err(code)) => (json!("ERROR"), json!({ "code": code, "message": PRIVATE })),
                None => continue,
            };
            let nonce = &message["nonce"];
            let answer = json!({ "cmd": cmd, "evt": evt, "data": data, "nonce": nonce });
            out.extend(discord_bytes(DiscordOpcode::Frame, &answer));
        }
        out
    }
}

fn discord_bytes(opcode: DiscordOpcode, payload: &Value) -> Vec<u8> {
    let frame = DiscordFrame::new(opcode, payload.to_string());
    frame.encode().unwrap()
}

/// Accepts [`TOKEN`] and keeps the microphone state.
fn working_discord() -> MockDiscord<impl FnMut(&str, &Value) -> DiscordReply + Send> {
    let mut muted = false;
    discord(move |cmd, args| {
        Some(match cmd {
            "AUTHENTICATE" if args["access_token"] == TOKEN => Ok(json!({ "user": PRIVATE })),
            "AUTHENTICATE" => Err(4009),
            "GET_VOICE_SETTINGS" => Ok(json!({ "mute": muted })),
            "SET_VOICE_SETTINGS" => {
                assert_eq!(args["mute"], !muted);
                muted = !muted;
                Ok(json!({ "mute": muted }))
            }
            "SELECT_VOICE_CHANNEL" => Err(4005),
            other => panic!("unexpected {other}"),
        })
    })
}

/// Streamlabs. `reply` gets the method and its arguments and returns the messages to send.
struct MockStreamlabs<F> {
    decoder: StreamlabsLineDecoder,
    reply: F,
}

fn streamlabs<F>(reply: F) -> MockStreamlabs<F>
where
    F: FnMut(&str, &Value, &Value) -> Vec<Value> + Send,
{
    MockStreamlabs {
        decoder: StreamlabsLineDecoder::new(),
        reply,
    }
}

impl<F: FnMut(&str, &Value, &Value) -> Vec<Value> + Send> App for MockStreamlabs<F> {
    fn answer(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.decoder.push(bytes);
        let mut out = Vec::new();
        while let Some(line) = self.decoder.next_line().unwrap() {
            let request: Value = serde_json::from_str(&line).unwrap();
            let method = request["method"].as_str().unwrap();
            for message in (self.reply)(method, &request["params"]["args"], &request["id"]) {
                out.extend(encode_streamlabs_line(&message.to_string()).unwrap());
            }
        }
        out
    }
}

fn result(id: &Value, result: Value) -> Vec<Value> {
    vec![json!({ "jsonrpc": "2.0", "id": id, "result": result })]
}

/// Knows one microphone. A stream starts in the background and reports its end if `ends`.
fn working_streamlabs(
    ends: bool,
) -> MockStreamlabs<impl FnMut(&str, &Value, &Value) -> Vec<Value> + Send> {
    let mut muted = false;
    streamlabs(move |method, args, id| match method {
        "auth" => result(id, json!(args[0] == TOKEN)),
        "getSources" => result(
            id,
            json!([{ "name": "麥克風", "resourceId": MIC, "muted": muted }]),
        ),
        "setMuted" => {
            muted = args[0].as_bool().unwrap();
            result(id, Value::Null)
        }
        "toggleStreaming" => {
            let promise =
                json!({ "_type": "SUBSCRIPTION", "emitter": "PROMISE", "resourceId": "p1" });
            let mut messages = result(id, promise);
            if ends {
                let end = json!({ "_type": "EVENT", "emitter": "PROMISE", "resourceId": "p1" });
                messages.extend(result(&Value::Null, end));
            }
            messages
        }
        other => panic!("unexpected {other}"),
    })
}

// ---- The pipes in memory ----

/// Cuts everything into small pieces and says "not now" before each of them.
struct MemoryPipe {
    app: Box<dyn App>,
    arriving: Vec<u8>,
    is_open: bool,
    has_room: bool,
    is_ready: bool,
}

impl MemoryPipe {
    fn new(app: impl App + 'static) -> Self {
        Self {
            app: Box::new(app),
            arriving: Vec::new(),
            is_open: true,
            has_room: true,
            is_ready: false,
        }
    }

    fn not_now(&mut self) -> io::Result<()> {
        self.is_ready = !self.is_ready;
        if self.is_ready {
            return Err(ErrorKind::WouldBlock.into());
        }
        Ok(())
    }
}

/// The test keeps one side of it.
#[derive(Clone)]
struct Shared(Arc<Mutex<MemoryPipe>>);

impl Read for Shared {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut pipe = self.0.lock().unwrap();
        if pipe.arriving.is_empty() {
            return if pipe.is_open {
                Err(ErrorKind::WouldBlock.into())
            } else {
                Ok(0)
            };
        }
        pipe.not_now()?;
        let count = pipe.arriving.len().min(buffer.len()).min(97);
        buffer[..count].copy_from_slice(&pipe.arriving[..count]);
        pipe.arriving.drain(..count);
        Ok(count)
    }
}

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut pipe = self.0.lock().unwrap();
        if !pipe.is_open {
            return Err(io::Error::new(ErrorKind::BrokenPipe, PRIVATE));
        }
        if !pipe.has_room {
            return Err(ErrorKind::WouldBlock.into());
        }
        pipe.not_now()?;
        let count = bytes.len().min(61);
        let answer = pipe.app.answer(&bytes[..count]);
        pipe.arriving.extend(answer);
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Opens the pipe under one name. Every other name gives the error, with a private text.
struct Memory {
    name: &'static str,
    pipe: Shared,
    others: ErrorKind,
    /// How often the right one is busy first.
    busy: usize,
    tried: Arc<Mutex<Vec<String>>>,
}

impl PipeConnector for Memory {
    fn open(&mut self, name: &str) -> io::Result<Box<dyn PipeStream>> {
        self.tried.lock().unwrap().push(name.to_string());
        if name != self.name {
            return Err(io::Error::new(self.others, PRIVATE));
        }
        if self.busy > 0 {
            self.busy -= 1;
            return Err(io::Error::new(ErrorKind::ResourceBusy, PRIVATE));
        }
        Ok(Box::new(self.pipe.clone()))
    }
}

fn memory(name: &'static str, app: impl App + 'static) -> (Memory, Shared) {
    let pipe = Shared(Arc::new(Mutex::new(MemoryPipe::new(app))));
    let connector = Memory {
        name,
        pipe: pipe.clone(),
        others: ErrorKind::NotFound,
        busy: 0,
        tried: Arc::default(),
    };
    (connector, pipe)
}

fn discord_runner(connector: Memory, token: &str, timeouts: PipeTimeouts) -> DiscordPipeRunner {
    DiscordPipeRunner::new(APP, Some(Secret::new(token)))
        .unwrap()
        .with_timeouts(timeouts)
        .with_connector(Box::new(connector))
}

fn streamlabs_runner(connector: Memory, timeouts: PipeTimeouts) -> StreamlabsPipeRunner {
    StreamlabsPipeRunner::new(None)
        .with_timeouts(timeouts)
        .with_connector(Box::new(connector))
}

const TOGGLE_MUTE: IntegrationAction = IntegrationAction::Discord(DiscordAction::ToggleMute);
const TOGGLE_STREAM: IntegrationAction =
    IntegrationAction::Streamlabs(StreamlabsAction::ToggleStream);

fn toggle_mic() -> IntegrationAction {
    IntegrationAction::Streamlabs(StreamlabsAction::ToggleSourceMute {
        source: "麥克風".to_string(),
    })
}

/// Everything a log could show.
fn shown(diagnostics: &impl std::fmt::Debug, runner: &impl std::fmt::Debug) -> String {
    format!("{diagnostics:?} {runner:?}")
}

fn assert_clean(text: &str) {
    for private in ["Users", "example", "secret", TOKEN, APP, "麥克風", "pipe\\"] {
        assert!(!text.contains(private), "{private} in {text}");
    }
}

// ---- Discord ----

#[test]
fn discord_signs_in_and_runs_actions() {
    let (connector, pipe) = memory("discord-ipc-0", working_discord());
    let mut runner = discord_runner(connector, TOKEN, patient());
    assert_eq!(runner.state(), ConnectionState::Disconnected);
    runner.connect().unwrap();
    assert_eq!(runner.state(), ConnectionState::Ready);
    // The stand-in checks that each one reads the state that the one before it left.
    for _ in 0..3 {
        runner.run(&TOGGLE_MUTE).unwrap();
    }
    let ids: Vec<_> = (0..3)
        .map(|_| runner.execute(&TOGGLE_MUTE).unwrap())
        .collect();
    let mut results = Vec::new();
    while results.len() < 3 {
        runner.poll(Duration::from_secs(5)).unwrap();
        results.extend(std::iter::from_fn(|| runner.next_result()));
    }
    let expected: Vec<_> = (ids.into_iter())
        .map(|id| ActionResult { id, result: Ok(()) })
        .collect();
    assert_eq!(results, expected);

    let enter = DiscordAction::SelectVoiceChannel {
        channel_id: "100000000000000002".to_string(),
    };
    let refused = runner.run(&IntegrationAction::Discord(enter)).unwrap_err();
    assert_eq!(refused, IntegrationError::Rejected(4005).into());
    assert_eq!(runner.state(), ConnectionState::Ready, "still connected");

    let ping = json!({ "text": PRIVATE });
    let bytes = discord_bytes(DiscordOpcode::Ping, &ping);
    pipe.0.lock().unwrap().app = Box::new(Pong(ping));
    pipe.0.lock().unwrap().arriving.extend(bytes);
    runner.poll(Duration::from_millis(50)).unwrap();
    assert_clean(&shown(&runner.diagnostics(), &runner));
}

/// Expects one frame, and it must be the answer to the ping.
struct Pong(Value);
impl App for Pong {
    fn answer(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut decoder = DiscordFrameDecoder::new();
        decoder.push(bytes);
        let frame = decoder.next_frame().unwrap().expect("a short frame");
        assert_eq!(frame.opcode, DiscordOpcode::Pong);
        assert_eq!(frame.payload, self.0.to_string());
        Vec::new()
    }
}

#[test]
fn discord_is_found_under_every_number() {
    let (mut connector, _) = memory("discord-ipc-9", working_discord());
    // A pipe of another user is passed over, and a busy one is tried again.
    connector.others = ErrorKind::PermissionDenied;
    connector.busy = 2;
    let tried = Arc::clone(&connector.tried);
    let mut runner = discord_runner(connector, TOKEN, patient());
    runner.connect().unwrap();
    let expected: Vec<_> = (0..30).map(|n| format!("discord-ipc-{}", n % 10)).collect();
    assert_eq!(*tried.lock().unwrap(), expected);
}

#[test]
fn an_app_that_cannot_be_reached_gives_a_clear_and_clean_reason() {
    use ConnectionError::{Network, NotRunning, TimedOut};
    for (others, busy, expected) in [
        (ErrorKind::NotFound, 0, NotRunning),
        (
            ErrorKind::PermissionDenied,
            0,
            Network(ErrorKind::PermissionDenied),
        ),
        (ErrorKind::Unsupported, 0, Network(ErrorKind::Unsupported)),
        (ErrorKind::NotFound, usize::MAX, TimedOut),
        (ErrorKind::PermissionDenied, usize::MAX, TimedOut),
    ] {
        let name = if busy > 0 { "discord-ipc-3" } else { "nowhere" };
        let (mut connector, _) = memory(name, working_discord());
        (connector.others, connector.busy) = (others, busy);
        let mut runner = discord_runner(connector, TOKEN, quick());
        let error = runner.connect().unwrap_err();
        assert_eq!(error, expected);
        assert_eq!(runner.state(), ConnectionState::Disconnected);
        assert_eq!(runner.diagnostics().last_error, Some(error.to_string()));
        assert_clean(&shown(&(error, runner.diagnostics()), &runner));
        let refused = runner.run(&TOGGLE_MUTE).unwrap_err();
        let not_ready = IntegrationError::NotReady(ConnectionState::Disconnected);
        assert_eq!(refused, not_ready.into());
    }
}

#[test]
fn a_refused_or_missing_token_stays_visible_until_there_is_another() {
    let (connector, _) = memory("discord-ipc-0", working_discord());
    let mut runner = discord_runner(connector, "wrong-token", patient());
    let auth_failed = ConnectionError::from(IntegrationError::AuthFailed);
    assert_eq!(runner.connect(), Err(auth_failed.clone()));
    assert_eq!(runner.state(), ConnectionState::AuthFailed);

    let mut store = MemorySecretStore::new();
    runner.load_token(&store).unwrap();
    assert_eq!(runner.connect(), Err(auth_failed), "no token");
    assert_eq!(runner.state(), ConnectionState::AuthFailed);

    store
        .write(SecretKey::DiscordToken, Secret::new(TOKEN))
        .unwrap();
    runner.load_token(&store).unwrap();
    assert_eq!(runner.state(), ConnectionState::Disconnected);
    runner.connect().unwrap();
    runner.run(&TOGGLE_MUTE).unwrap();
    assert_eq!(runner.diagnostics().last_error, None);
}

#[test]
fn a_silent_discord_is_given_up_in_time() {
    // It never answers the token.
    let (connector, _) = memory("discord-ipc-0", discord(|_, _| None));
    let mut runner = discord_runner(connector, TOKEN, quick());
    let started = Instant::now();
    assert_eq!(runner.connect(), Err(ConnectionError::TimedOut));
    assert!(started.elapsed() >= quick().connect);
    assert_eq!(runner.state(), ConnectionState::Disconnected);

    // It answers the token and then nothing.
    let only_sign_in = |cmd: &str, _: &Value| (cmd == "AUTHENTICATE").then_some(Ok(Value::Null));
    let (connector, _) = memory("discord-ipc-0", discord(only_sign_in));
    let mut runner = discord_runner(connector, TOKEN, quick());
    runner.connect().unwrap();
    let waiting = runner.execute(&TOGGLE_MUTE).unwrap();
    assert_eq!(runner.run(&TOGGLE_MUTE), Err(ConnectionError::TimedOut));
    let lost = ActionResult {
        id: waiting,
        result: Err(IntegrationError::ConnectionLost),
    };
    assert_eq!(runner.next_result(), Some(lost));
    assert_eq!(runner.next_result(), None, "told once by the error");
    assert_eq!(
        runner.poll(Duration::ZERO),
        Err(ConnectionError::NotConnected)
    );
}

#[test]
fn a_full_pipe_does_not_hold_up_the_caller() {
    let (connector, pipe) = memory("discord-ipc-0", working_discord());
    let mut runner = discord_runner(connector, TOKEN, quick());
    runner.connect().unwrap();
    pipe.0.lock().unwrap().has_room = false;
    let started = Instant::now();
    let id = runner.execute(&TOGGLE_MUTE).unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    let lost = Err(IntegrationError::ConnectionLost);
    assert_eq!(
        runner.next_result(),
        Some(ActionResult { id, result: lost })
    );
    let last_error = runner.diagnostics().last_error;
    assert_eq!(last_error, Some(ConnectionError::TimedOut.to_string()));
}

#[test]
fn an_ended_or_broken_connection_is_noticed_and_can_be_opened_again() {
    let close = |code: u16| {
        let payload = json!({ "code": code, "message": PRIVATE });
        discord_bytes(DiscordOpcode::Close, &payload)
    };
    let disconnected = ConnectionState::Disconnected;
    for (arriving, expected, state) in [
        (vec![], ConnectionError::Closed(None), disconnected),
        (
            close(1000),
            ConnectionError::Closed(Some(1000)),
            disconnected,
        ),
        (
            close(4003),
            IntegrationError::AuthFailed.into(),
            ConnectionState::AuthFailed,
        ),
        (
            vec![0xFF; 8],
            ConnectionError::Protocol("unknown Discord opcode"),
            disconnected,
        ),
        (
            discord_bytes(DiscordOpcode::Frame, &json!(PRIVATE)),
            IntegrationError::MalformedMessage.into(),
            disconnected,
        ),
    ] {
        let (connector, pipe) = memory("discord-ipc-0", working_discord());
        let mut runner = discord_runner(connector, TOKEN, patient());
        runner.connect().unwrap();
        pipe.0.lock().unwrap().is_open = false;
        pipe.0.lock().unwrap().arriving = arriving;
        let error = runner.poll(Duration::from_secs(5)).unwrap_err();
        assert_eq!(error, expected);
        assert_eq!(runner.state(), state);
        assert_clean(&shown(&(error, runner.diagnostics()), &runner));

        let app = working_discord();
        *pipe.0.lock().unwrap() = MemoryPipe::new(app);
        runner.connect().unwrap();
        runner.run(&TOGGLE_MUTE).unwrap();
    }

    // Noticed while writing.
    let (connector, pipe) = memory("discord-ipc-0", working_discord());
    let mut runner = discord_runner(connector, TOKEN, patient());
    runner.connect().unwrap();
    pipe.0.lock().unwrap().is_open = false;
    let id = runner.execute(&TOGGLE_MUTE).unwrap();
    let lost = Err(IntegrationError::ConnectionLost);
    assert_eq!(
        runner.next_result(),
        Some(ActionResult { id, result: lost })
    );
    assert_clean(&shown(&runner.diagnostics(), &runner));
}

#[test]
fn an_application_number_is_needed() {
    for bad in ["", "abc", "-1", "99999999999999999999"] {
        assert!(DiscordPipeRunner::new(bad, None).is_err(), "{bad}");
    }
}

// ---- Streamlabs ----

#[test]
fn streamlabs_runs_actions_with_and_without_a_token() {
    for token in [None, Some(TOKEN)] {
        let (connector, _) = memory("slobs", working_streamlabs(true));
        let mut runner = streamlabs_runner(connector, patient());
        runner.set_token(token.map(Secret::new));
        runner.connect().unwrap();
        runner.run(&toggle_mic()).unwrap();
        runner.run(&TOGGLE_STREAM).unwrap();
        let missing = IntegrationAction::Streamlabs(StreamlabsAction::ToggleSourceMute {
            source: PRIVATE.to_string(),
        });
        let not_found = IntegrationError::NotFound("source");
        assert_eq!(runner.run(&missing), Err(not_found.into()));
        assert_eq!(runner.state(), ConnectionState::Ready);
        assert_clean(&shown(&runner.diagnostics(), &runner));
        let wrong = runner.run(&TOGGLE_MUTE).unwrap_err();
        assert!(matches!(
            wrong,
            ConnectionError::Service(IntegrationError::WrongService(_))
        ));
    }
    let (connector, _) = memory("slobs", working_streamlabs(true));
    let mut runner = streamlabs_runner(connector, patient());
    runner.set_token(Some(Secret::new("wrong-token")));
    let auth_failed = IntegrationError::AuthFailed;
    assert_eq!(runner.connect(), Err(auth_failed.into()));
    assert_eq!(runner.state(), ConnectionState::AuthFailed);
}

#[test]
fn a_stream_that_takes_long_to_start_does_not_block_or_disconnect() {
    let (connector, pipe) = memory("slobs", working_streamlabs(false));
    let mut runner = streamlabs_runner(connector, quick());
    runner.connect().unwrap();
    assert_eq!(runner.run(&TOGGLE_STREAM), Err(ConnectionError::TimedOut));
    assert_eq!(runner.state(), ConnectionState::Ready);
    runner.run(&toggle_mic()).unwrap();
    assert_eq!(runner.next_result(), None);

    // The user confirms after all.
    let end = json!({ "_type": "EVENT", "emitter": "PROMISE", "resourceId": "p1" });
    let line = result(&Value::Null, end)[0].to_string();
    let bytes = encode_streamlabs_line(&line).unwrap();
    pipe.0.lock().unwrap().arriving.extend(bytes);
    runner.poll(Duration::from_secs(5)).unwrap();
    while runner.diagnostics().pending_actions > 0 {
        runner.poll(Duration::from_secs(5)).unwrap();
    }
    assert_eq!(runner.next_result().unwrap().result, Ok(()));
}

#[test]
fn a_silent_or_unreadable_streamlabs_is_given_up() {
    let (connector, _) = memory("slobs", streamlabs(|_, _, _| Vec::new()));
    let mut runner = streamlabs_runner(connector, quick());
    runner.connect().unwrap();
    assert_eq!(runner.run(&toggle_mic()), Err(ConnectionError::TimedOut));
    assert_eq!(runner.state(), ConnectionState::Disconnected);

    let (connector, pipe) = memory("slobs", working_streamlabs(true));
    let mut runner = streamlabs_runner(connector, patient());
    runner.connect().unwrap();
    pipe.0.lock().unwrap().arriving = format!("{PRIVATE}\n").into_bytes();
    let error = runner.poll(Duration::from_secs(5)).unwrap_err();
    assert_eq!(error, IntegrationError::MalformedMessage.into());
    assert_clean(&shown(&(error, runner.diagnostics()), &runner));

    let (connector, _) = memory("nowhere", working_streamlabs(true));
    let mut runner = streamlabs_runner(connector, quick());
    assert_eq!(runner.connect(), Err(ConnectionError::NotRunning));
}

// ---- Real named pipes ----

#[cfg(windows)]
mod named_pipes {
    use super::*;
    use hub_integrations::LocalPipes;
    use std::fs::File;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::sync::mpsc;
    use std::thread::{self, JoinHandle};
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, HANDLE};
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE};

    /// Much smaller than the token below, so a message does not fit in one piece.
    const BUFFER_BYTES: u32 = 512;

    /// The real connector, under names that no real app uses.
    struct Renamed(String);
    impl Renamed {
        fn new(test: &str) -> Self {
            Self(format!("masterhub-rs-test-{test}-{}", std::process::id()))
        }
        fn path(&self, name: &str) -> String {
            format!("{}-{name}", self.0)
        }
    }
    impl PipeConnector for Renamed {
        fn open(&mut self, name: &str) -> io::Result<Box<dyn PipeStream>> {
            LocalPipes.open(&self.path(name))
        }
    }

    /// The pipe is there when this returns.
    fn serve(name: &str, talk: impl FnOnce(File) + Send + 'static) -> JoinHandle<()> {
        let name = HSTRING::from(format!(r"\\.\pipe\{name}"));
        let (send, receive) = mpsc::channel();
        let server = thread::spawn(move || {
            // SAFETY: The name outlives the call, and the new handle has no other owner.
            let pipe = unsafe {
                let handle = CreateNamedPipeW(
                    &name,
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE,
                    1,
                    BUFFER_BYTES,
                    BUFFER_BYTES,
                    0,
                    None,
                );
                assert!(!handle.is_invalid());
                File::from_raw_handle(handle.0)
            };
            send.send(()).unwrap();
            // SAFETY: The handle is open.
            if let Err(error) = unsafe { ConnectNamedPipe(HANDLE(pipe.as_raw_handle()), None) } {
                assert_eq!(error.code(), ERROR_PIPE_CONNECTED.to_hresult());
            }
            talk(pipe);
        });
        receive.recv().unwrap();
        server
    }

    /// Answers until the other side goes away.
    fn answer_with(mut app: impl App) -> impl FnOnce(File) {
        move |mut pipe| {
            let mut buffer = [0; 100];
            while let Ok(count @ 1..) = pipe.read(&mut buffer) {
                let answer = app.answer(&buffer[..count]);
                if pipe.write_all(&answer).is_err() {
                    break;
                }
            }
        }
    }

    #[test]
    fn discord_over_a_real_pipe_with_messages_larger_than_its_buffer() {
        let connector = Renamed::new("discord");
        let long_token = "t".repeat(20 * BUFFER_BYTES as usize);
        let expected = long_token.clone();
        let app = discord(move |cmd, args| {
            Some(match cmd {
                "AUTHENTICATE" => {
                    assert_eq!(args["access_token"], expected.as_str());
                    Ok(json!({ "padding": "語".repeat(5000) }))
                }
                "GET_VOICE_SETTINGS" => Ok(json!({ "mute": true })),
                _ => {
                    assert_eq!(args["mute"], false);
                    Ok(Value::Null)
                }
            })
        });
        // The numbers before it do not exist.
        let server = serve(&connector.path("discord-ipc-4"), answer_with(app));
        let mut runner = DiscordPipeRunner::new(APP, Some(Secret::new(long_token)))
            .unwrap()
            .with_timeouts(patient())
            .with_connector(Box::new(connector));
        runner.connect().unwrap();
        runner.run(&TOGGLE_MUTE).unwrap();
        // Nothing arrives, and that is not the end of the connection.
        runner.poll(Duration::from_millis(50)).unwrap();
        assert_eq!(runner.state(), ConnectionState::Ready);
        runner.disconnect();
        server.join().unwrap();
        assert_eq!(runner.connect(), Err(ConnectionError::NotRunning));
    }

    #[test]
    fn streamlabs_over_a_real_pipe_until_it_goes_away() {
        let connector = Renamed::new("slobs");
        let mut app = working_streamlabs(true);
        let server = serve(&connector.path("slobs"), move |mut pipe| {
            let mut buffer = [0; 4096];
            for _ in 0..2 {
                let count = pipe.read(&mut buffer).unwrap();
                pipe.write_all(&app.answer(&buffer[..count])).unwrap();
            }
        });
        let mut runner = StreamlabsPipeRunner::new(None)
            .with_timeouts(patient())
            .with_connector(Box::new(connector));
        runner.connect().unwrap();
        runner.run(&TOGGLE_STREAM).unwrap();
        // The server answers this one and then closes the pipe.
        let id = runner.execute(&TOGGLE_STREAM).unwrap();
        server.join().unwrap();
        let error = loop {
            if let Err(error) = runner.poll(Duration::from_millis(50)) {
                break error;
            }
        };
        assert_eq!(error, ConnectionError::Closed(None));
        assert_eq!(runner.state(), ConnectionState::Disconnected);
        // The answer was still in the pipe.
        let done = ActionResult { id, result: Ok(()) };
        assert_eq!(runner.next_result(), Some(done));
    }

    #[test]
    fn a_busy_pipe_and_one_that_nobody_reads_end_in_time() {
        let connector = Renamed::new("stuck");
        let name = connector.path("discord-ipc-0");
        let (stop, stopped) = mpsc::channel::<()>();
        // Greets, but never reads. The token then fills the pipe.
        let server = serve(&name, move |mut pipe| {
            let ready = json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } });
            let greeting = discord_bytes(DiscordOpcode::Frame, &ready);
            pipe.write_all(&greeting).unwrap();
            let _ = stopped.recv();
        });
        let runner = |connector: Renamed| {
            let token = "t".repeat(100 * BUFFER_BYTES as usize);
            DiscordPipeRunner::new(APP, Some(Secret::new(token)))
                .unwrap()
                .with_timeouts(quick())
                .with_connector(Box::new(connector))
        };
        let second = Renamed(connector.0.clone());
        let taken = LocalPipes.open(&name).unwrap();
        let mut late = runner(second);
        assert_eq!(late.connect(), Err(ConnectionError::TimedOut), "busy");
        drop(taken);
        stop.send(()).unwrap();
        server.join().unwrap();

        let (stop, stopped) = mpsc::channel::<()>();
        let server = serve(&name, move |mut pipe| {
            let ready = json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } });
            let greeting = discord_bytes(DiscordOpcode::Frame, &ready);
            pipe.write_all(&greeting).unwrap();
            let _ = stopped.recv();
        });
        let mut stuck = runner(connector);
        let started = Instant::now();
        assert_eq!(stuck.connect(), Err(ConnectionError::TimedOut), "full");
        assert!(started.elapsed() < Duration::from_secs(10));
        stop.send(()).unwrap();
        server.join().unwrap();
    }
}
