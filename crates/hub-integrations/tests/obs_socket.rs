//! `ObsWebSocketRunner` over real TCP on 127.0.0.1, against a small WebSocket server written
//! for these tests. No OBS is needed.

#[path = "../src/base64.rs"]
mod base64;
mod common;
#[path = "../src/ws/sha1.rs"]
mod sha1;

use common::{MockObs, ANSWER, PASSWORD, SALT};
use hub_integrations::{
    ActionResult, ConnectionError, ConnectionState, IntegrationAction, IntegrationError,
    MemorySecretStore, ObsAction, ObsEndpoint, ObsTimeouts, ObsWebSocketRunner, RemoteAccess,
    Secret, SecretKey, SecretStore,
};
use serde_json::json;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const TEXT: u8 = 0x1;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xa;

/// The server side of one connection. Its reads fail instead of blocking a test for ever.
struct Peer(TcpStream);

impl Peer {
    /// Reads the request and returns the key in it.
    fn read_request(&mut self) -> String {
        let mut head = vec![];
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            self.0.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).unwrap();
        assert!(head.starts_with("GET / HTTP/1.1\r\n"), "{head}");
        for line in [
            "Host: 127.0.0.1:",
            "Upgrade: websocket",
            "Connection: Upgrade",
            "Sec-WebSocket-Version: 13",
        ] {
            assert!(head.contains(&format!("\r\n{line}")), "{head}");
        }
        let key = head.split("Sec-WebSocket-Key: ").nth(1).unwrap();
        key.split("\r\n").next().unwrap().to_string()
    }

    fn accept_with(&mut self, more: &[u8]) {
        let key = self.read_request() + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
        let answer = base64::base64(&sha1::sha1(key.as_bytes()));
        let head = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Accept: {answer}\r\n\r\n"
        );
        self.0.write_all(&[head.as_bytes(), more].concat()).unwrap();
    }

    /// Checks the rules for clients and removes the mask.
    fn read_frame(&mut self) -> (u8, Vec<u8>) {
        let mut head = [0; 2];
        self.0.read_exact(&mut head).unwrap();
        assert_eq!(head[0] & 0xf0, 0x80, "one whole frame, no extension");
        assert_eq!(head[1] & 0x80, 0x80, "clients have to mask");
        let length = match head[1] & 0x7f {
            126 => {
                let mut length = [0; 2];
                self.0.read_exact(&mut length).unwrap();
                usize::from(u16::from_be_bytes(length))
            }
            length => usize::from(length),
        };
        let mut mask = [0; 4];
        self.0.read_exact(&mut mask).unwrap();
        let mut payload = vec![0; length];
        self.0.read_exact(&mut payload).unwrap();
        for (i, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[i % 4];
        }
        (head[0] & 0x0f, payload)
    }

    fn write_frame(&mut self, opcode: u8, payload: &[u8]) {
        self.0.write_all(&frame(opcode, payload)).unwrap();
    }

    fn expect_close(&mut self, code: u16) {
        assert_eq!(self.read_frame(), (CLOSE, code.to_be_bytes().to_vec()));
    }

    /// Plays OBS until either side closes.
    fn play(&mut self, obs: &mut MockObs) {
        self.accept_with(&frame(TEXT, obs.hello().as_bytes()));
        loop {
            let (opcode, payload) = self.read_frame();
            if opcode == CLOSE {
                self.write_frame(CLOSE, &payload);
                return;
            }
            assert_eq!(opcode, TEXT);
            match obs.on_message(std::str::from_utf8(&payload).unwrap()) {
                Ok(reply) => self.write_frame(TEXT, reply.as_bytes()),
                Err(code) => {
                    let reason = [&code.to_be_bytes()[..], b"C:/secret-place"].concat();
                    self.write_frame(CLOSE, &reason);
                    return self.expect_close(code);
                }
            }
        }
    }
}

fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![0x80 | opcode];
    match u8::try_from(payload.len()) {
        Ok(length @ 0..=125) => frame.push(length),
        _ => {
            frame.push(126);
            frame.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_be_bytes());
        }
    }
    frame.extend_from_slice(payload);
    frame
}

/// Accepts connections on a random free port, one after another.
fn serve<T: Send + 'static>(
    connections: usize,
    mut play: impl FnMut(usize, &mut Peer) -> T + Send + 'static,
) -> (u16, JoinHandle<Vec<T>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        (0..connections)
            .map(|number| {
                let (stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                play(number, &mut Peer(stream))
            })
            .collect()
    });
    (port, server)
}

fn runner(port: u16, password: Option<&str>) -> ObsWebSocketRunner {
    let endpoint = ObsEndpoint::new("127.0.0.1", port, RemoteAccess::Deny).unwrap();
    ObsWebSocketRunner::new(endpoint, password.map(Secret::new))
}

/// For the tests that wait for a time limit on purpose.
fn impatient(port: u16) -> ObsWebSocketRunner {
    runner(port, None).with_timeouts(ObsTimeouts {
        connect: Duration::from_millis(600),
        reply: Duration::from_millis(200),
    })
}

fn scene(name: &str) -> IntegrationAction {
    IntegrationAction::Obs(ObsAction::SetProgramScene {
        scene: name.to_string(),
    })
}

fn volume_step(delta_db: f64) -> IntegrationAction {
    IntegrationAction::Obs(ObsAction::AdjustInputVolume {
        input: "Mic".to_string(),
        delta_db,
    })
}

#[test]
fn signs_in_switches_the_scene_and_turns_the_volume() {
    let (port, server) = serve(1, |_, peer| {
        let mut obs = MockObs::new(true);
        peer.play(&mut obs);
        obs
    });
    let mut store = MemorySecretStore::new();
    store
        .write(SecretKey::ObsPassword, Secret::new(PASSWORD))
        .unwrap();
    let mut runner = ObsWebSocketRunner::new(ObsEndpoint::local(port), None);
    runner.load_password(&store).unwrap();

    runner.connect().unwrap();
    assert_eq!(runner.state(), ConnectionState::Ready);
    // Longer than 125 bytes and not ASCII, for the other length form.
    let long_name = "開場畫面".repeat(20);
    runner.run(&scene(&long_name)).unwrap();
    runner.run(&volume_step(4.0)).unwrap();
    assert_eq!(
        runner.run(&scene("Missing")),
        Err(IntegrationError::Rejected(600).into())
    );
    assert_eq!(runner.state(), ConnectionState::Ready);
    runner.disconnect();
    assert_eq!(runner.state(), ConnectionState::Disconnected);
    assert_eq!(
        runner.poll(Duration::ZERO),
        Err(ConnectionError::NotConnected)
    );

    let obs = server.join().unwrap().remove(0);
    assert_eq!(obs.volume_db, -6.0);
    let volume = json!({ "inputName": "Mic", "inputVolumeDb": -6.0 });
    assert_eq!(
        obs.requests,
        [
            ("SetCurrentProgramScene", json!({ "sceneName": long_name })),
            ("GetInputVolume", json!({ "inputName": "Mic" })),
            ("SetInputVolume", volume),
            ("SetCurrentProgramScene", json!({ "sceneName": "Missing" })),
        ]
        .map(|(name, data)| (name.to_string(), data))
    );
}

#[test]
fn quick_steps_run_in_order_while_the_caller_only_polls() {
    let (port, server) = serve(1, |_, peer| {
        let mut obs = MockObs::new(false);
        peer.play(&mut obs);
        obs.volume_db
    });
    let mut runner = runner(port, None);
    runner.connect().unwrap();
    let expected: Vec<_> = (0..5)
        .map(|_| ActionResult {
            id: runner.execute(&volume_step(1.0)).unwrap(),
            result: Ok(()),
        })
        .collect();
    let mut results = vec![];
    let start = Instant::now();
    while results.len() < 5 && start.elapsed() < Duration::from_secs(5) {
        runner.poll(Duration::from_millis(20)).unwrap();
        results.extend(std::iter::from_fn(|| runner.next_result()));
    }
    assert_eq!(results, expected);
    runner.disconnect();
    assert_eq!(server.join().unwrap(), [-5.0]);
}

#[test]
fn a_wrong_or_missing_password_is_reported_until_it_is_corrected() {
    let (port, server) = serve(3, |number, peer| {
        if number == 1 {
            // Without a password the client leaves instead of trying.
            peer.accept_with(&frame(TEXT, MockObs::new(true).hello().as_bytes()));
            peer.expect_close(1000);
        } else {
            peer.play(&mut MockObs::new(true));
        }
    });
    let mut runner = runner(port, Some("wrong"));
    for password in [None, Some(Secret::new(PASSWORD))] {
        assert_eq!(runner.connect(), Err(IntegrationError::AuthFailed.into()));
        assert_eq!(runner.state(), ConnectionState::AuthFailed);
        assert_eq!(
            runner.execute(&scene("Live")),
            Err(IntegrationError::NotReady(ConnectionState::AuthFailed))
        );
        runner.set_password(password);
    }
    runner.connect().unwrap();
    assert_eq!(runner.diagnostics().last_error, None);
    runner.disconnect();
    server.join().unwrap();
}

#[test]
fn pings_are_answered_and_split_messages_put_together() {
    let (port, server) = serve(1, |_, peer| {
        let obs = MockObs::new(false);
        let hello = obs.hello();
        let (start, end) = hello.as_bytes().split_at(20);
        let mut pieces = frame(TEXT, start);
        pieces[0] = TEXT; // not the last fragment
        pieces.extend(frame(PING, b"still there?"));
        let mut last = frame(0x0, end);
        // The network may cut anywhere, also inside a header.
        let rest = last.split_off(1);
        pieces.extend(last);
        peer.accept_with(&pieces);
        assert_eq!(peer.read_frame(), (PONG, b"still there?".to_vec()));
        peer.0.write_all(&rest).unwrap();

        assert_eq!(peer.read_frame().0, TEXT);
        let identified = json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } });
        peer.write_frame(TEXT, identified.to_string().as_bytes());
        peer.write_frame(PONG, b"unasked");
        peer.write_frame(PING, b"");
        assert_eq!(peer.read_frame(), (PONG, vec![]));
        peer.write_frame(CLOSE, &1001u16.to_be_bytes());
        peer.expect_close(1001);
    });
    let mut runner = runner(port, None);
    runner.connect().unwrap();
    let start = Instant::now();
    let end = loop {
        match runner.poll(Duration::from_millis(50)) {
            Ok(()) => assert!(start.elapsed() < Duration::from_secs(5)),
            Err(error) => break error,
        }
    };
    assert_eq!(end, ConnectionError::Closed(Some(1001)));
    assert_eq!(runner.state(), ConnectionState::Disconnected);
    server.join().unwrap();
}

#[test]
fn a_lost_connection_ends_the_action_and_a_new_one_works() {
    let (port, server) = serve(2, |number, peer| {
        if number == 1 {
            return peer.play(&mut MockObs::new(false));
        }
        let mut obs = MockObs::new(false);
        peer.accept_with(&frame(TEXT, obs.hello().as_bytes()));
        let (_, identify) = peer.read_frame();
        let identified = obs.on_message(std::str::from_utf8(&identify).unwrap());
        peer.write_frame(TEXT, identified.unwrap().as_bytes());
        peer.read_frame();
        // Gone without a goodbye, as when OBS crashes.
    });
    let mut runner = runner(port, None);
    runner.connect().unwrap();
    assert_eq!(
        runner.run(&scene("Live")),
        Err(ConnectionError::Closed(None))
    );
    assert_eq!(runner.state(), ConnectionState::Disconnected);
    assert_eq!(runner.next_result(), None);

    runner.connect().unwrap();
    runner.run(&scene("Live")).unwrap();
    runner.disconnect();
    server.join().unwrap();
}

#[test]
fn an_unanswered_action_times_out_even_if_obs_keeps_talking() {
    let (port, server) = serve(1, |_, peer| {
        let mut obs = MockObs::new(false);
        peer.accept_with(&frame(TEXT, obs.hello().as_bytes()));
        let (_, identify) = peer.read_frame();
        let identified = obs.on_message(std::str::from_utf8(&identify).unwrap());
        peer.write_frame(TEXT, identified.unwrap().as_bytes());
        peer.read_frame();
        // Events until the client has had enough.
        while peer.0.write_all(&frame(TEXT, br#"{"op":5}"#)).is_ok() {
            thread::sleep(Duration::from_millis(5));
        }
    });
    let mut runner = impatient(port);
    runner.connect().unwrap();
    let id = runner.execute(&scene("Live")).unwrap();
    let start = Instant::now();
    let error = loop {
        assert!(start.elapsed() < Duration::from_secs(5));
        if let Err(error) = runner.poll(Duration::from_millis(20)) {
            break error;
        }
    };
    assert_eq!(error, ConnectionError::TimedOut);
    assert!(start.elapsed() >= Duration::from_millis(200));
    assert_eq!(
        runner.next_result(),
        Some(ActionResult {
            id,
            result: Err(IntegrationError::ConnectionLost),
        })
    );
    server.join().unwrap();
}

#[test]
fn servers_that_never_finish_the_handshake_time_out() {
    let (port, server) = serve(3, |number, peer| {
        match number {
            0 => {}
            1 => peer.accept_with(b""),
            // One byte at a time must not renew the time limit.
            _ => {
                while peer.0.write_all(b"H").is_ok() {
                    thread::sleep(Duration::from_millis(5));
                }
                return;
            }
        }
        // Wait for the client to leave.
        let _ = peer.0.read_to_end(&mut vec![]);
    });
    let mut runner = impatient(port);
    for _ in 0..3 {
        let start = Instant::now();
        assert_eq!(runner.connect(), Err(ConnectionError::TimedOut));
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_eq!(runner.state(), ConnectionState::Disconnected);
    }
    server.join().unwrap();
}

#[test]
fn other_programs_on_the_port_are_refused() {
    let answers: [&[u8]; 4] = [
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",
        b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\
          Connection: Upgrade\r\nSec-WebSocket-Accept: AAAAAAAAAAAAAAAAAAAAAAAAAAA=\r\n\r\n",
        &[b'x'; 20_000],
        b"",
    ];
    let (port, server) = serve(answers.len(), move |number, peer| {
        peer.read_request();
        // The client may already have left in the middle of the long answer.
        let _ = peer.0.write_all(answers[number]);
    });
    let mut runner = runner(port, None);
    for _ in answers {
        assert_eq!(runner.connect(), Err(ConnectionError::HandshakeRefused));
    }
    server.join().unwrap();
}

#[test]
fn broken_messages_end_the_connection_with_the_right_code() {
    let mut masked = frame(TEXT, b"{}");
    masked[1] |= 0x80;
    let cases = [
        (masked, 1002),
        (frame(0x2, b"{}"), 1003),
        (frame(TEXT, b"\xff"), 1007),
        (vec![0x81, 127, 0, 0, 0, 1, 0, 0, 0, 0], 1009),
        (frame(TEXT, b"not JSON"), 1002),
        (frame(TEXT, br#"{"op":2,"d":{}}"#), 1002),
    ];
    let count = cases.len();
    let (port, server) = serve(count, move |number, peer| {
        let (bytes, code) = &cases[number];
        peer.accept_with(bytes);
        peer.expect_close(*code);
    });
    let mut runner = runner(port, None);
    for number in 0..count {
        let error = runner.connect().unwrap_err();
        match number {
            0..=3 => assert!(matches!(error, ConnectionError::Protocol(_)), "{error}"),
            4 => assert_eq!(error, IntegrationError::MalformedMessage.into()),
            _ => assert_eq!(error, IntegrationError::UnexpectedMessage.into()),
        }
        assert_eq!(runner.state(), ConnectionState::Disconnected);
    }
    server.join().unwrap();
}

#[test]
fn a_closed_port_is_an_ordinary_error() {
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut runner = runner(port, None);
    let error = runner.connect().unwrap_err();
    // Windows may keep trying until our own limit.
    assert!(
        matches!(
            error,
            ConnectionError::Network(ErrorKind::ConnectionRefused) | ConnectionError::TimedOut
        ),
        "{error}"
    );
    assert_eq!(runner.state(), ConnectionState::Disconnected);
    assert_eq!(runner.diagnostics().last_error, Some(error.to_string()));
}

#[test]
fn nothing_private_shows_in_debug_output_or_diagnostics() {
    let (port, server) = serve(2, |number, peer| {
        let mut obs = MockObs::new(true);
        if number == 0 {
            obs.password_is_accepted = false;
        }
        peer.play(&mut obs);
    });
    let mut runner = runner(port, Some(PASSWORD));
    let refused = runner.connect().unwrap_err();
    let mut shown = format!("{refused} {refused:?} {runner:?}");
    runner.connect().unwrap();
    let error = runner.run(&scene("Missing")).unwrap_err();
    let diagnostics = serde_json::to_string(&runner.diagnostics()).unwrap();
    shown += &format!("{error} {error:?} {runner:?} {diagnostics}");
    runner.disconnect();
    server.join().unwrap();
    assert!(shown.contains("AuthFailed") && shown.contains("code 600"));
    for private in [PASSWORD, ANSWER, SALT, "Missing", "secret-place", "127.0"] {
        assert!(!shown.contains(private), "{shown}");
    }
}

#[test]
fn tells_the_scenes_and_the_sources_with_sound() {
    let (port, server) = serve(1, |_, peer| peer.play(&mut MockObs::new(false)));
    let endpoint = ObsEndpoint::new("127.0.0.1", port, RemoteAccess::Deny).unwrap();
    let mut runner = ObsWebSocketRunner::new(endpoint, None);
    assert_eq!(
        runner.names(),
        Err(IntegrationError::NotReady(ConnectionState::Disconnected).into())
    );
    runner.connect().unwrap();
    let names = runner.names().unwrap();
    assert_eq!(names.scenes, ["Game", "Break"], "in the order of OBS");
    assert_eq!(names.sounds, ["Mic", "Music"], "a picture has no sound");
    let quiet = runner.diagnostics();
    assert_eq!((quiet.pending_actions, quiet.last_error), (0, None));
    assert_eq!(runner.next_result(), None, "questions are no actions");
    runner
        .run(&IntegrationAction::Obs(ObsAction::StartRecord))
        .unwrap();
    runner.disconnect();
    server.join().unwrap();
}
