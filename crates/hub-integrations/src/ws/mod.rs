//! Small blocking WebSocket client (RFC 6455) on a standard library socket.
//!
//! Plain `ws://` only. Every call takes a deadline, so a silent or slow server cannot hold
//! up the caller.

mod frame;
mod handshake;
mod sha1;

use crate::base64::base64;
use crate::ConnectionError;
use frame::{Decoder, Message, Violation};
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) use frame::{CLOSE_NORMAL, CLOSE_PROTOCOL_ERROR};

const MAX_RESPONSE_HEAD_BYTES: usize = 8 * 1024;
const READ_CHUNK_BYTES: usize = 4 * 1024;

const FIRST_PAUSE: Duration = Duration::from_millis(1);
const LONGEST_PAUSE: Duration = Duration::from_millis(16);

/// How long an answer to a ping or a close may take to leave this computer.
const CONTROL_REPLY_TIME: Duration = Duration::from_millis(500);

pub(crate) enum Event {
    Text(String),
    /// The server ended the connection, with its close code if it gave one.
    Closed(Option<u16>),
}

pub(crate) struct WebSocket {
    stream: TcpStream,
    decoder: Decoder,
    random: Random,
}

impl WebSocket {
    pub(crate) fn connect(address: SocketAddr, deadline: Instant) -> Result<Self, ConnectionError> {
        let left = deadline.saturating_duration_since(Instant::now());
        let stream = TcpStream::connect_timeout(&address, left.max(FIRST_PAUSE)).map_err(failed)?;
        // Knob steps are tiny messages that should leave at once.
        stream.set_nodelay(true).map_err(failed)?;
        // Socket read timeouts are imprecise on Windows, so waiting is done in `Waiter`.
        stream.set_nonblocking(true).map_err(failed)?;
        let mut socket = Self {
            stream,
            decoder: Decoder::default(),
            random: Random::default(),
        };
        socket.shake_hands(address, deadline)?;
        Ok(socket)
    }

    fn shake_hands(
        &mut self,
        address: SocketAddr,
        deadline: Instant,
    ) -> Result<(), ConnectionError> {
        let key = base64(&[self.random.next(), self.random.next()].concat());
        let request = handshake::request(&address.to_string(), &key);
        self.write(request.as_bytes(), deadline)?;

        let mut head = Vec::new();
        let end = loop {
            // The end mark may be split between two reads.
            let from = head.len().saturating_sub(3);
            let mut chunk = [0; READ_CHUNK_BYTES];
            match self.read(&mut chunk, deadline)? {
                None => return Err(ConnectionError::TimedOut),
                Some(0) => return Err(ConnectionError::HandshakeRefused),
                Some(count) => head.extend_from_slice(&chunk[..count]),
            }
            if let Some(at) = head[from..].windows(4).position(|w| w == b"\r\n\r\n") {
                break from + at + 4;
            }
            if head.len() > MAX_RESPONSE_HEAD_BYTES {
                return Err(ConnectionError::HandshakeRefused);
            }
        };
        if !handshake::is_accepted(&head[..end], &key) {
            return Err(ConnectionError::HandshakeRefused);
        }
        // The first message can arrive together with the handshake.
        self.decoder.push(&head[end..]);
        Ok(())
    }

    pub(crate) fn send_text(
        &mut self,
        text: &str,
        deadline: Instant,
    ) -> Result<(), ConnectionError> {
        let frame = frame::text(text, self.random.mask());
        self.write(&frame, deadline)
    }

    /// Waits for the next text message or the end of the connection and answers pings.
    ///
    /// Returns `None` at the deadline. A deadline in the past still takes what has arrived.
    pub(crate) fn receive(&mut self, deadline: Instant) -> Result<Option<Event>, ConnectionError> {
        let mut is_last_read = false;
        loop {
            match self.decoder.next() {
                Ok(Some(Message::Text(text))) => return Ok(Some(Event::Text(text))),
                Ok(Some(Message::Ping(payload))) => {
                    let pong = frame::pong(&payload, self.random.mask());
                    self.write(&pong, Instant::now() + CONTROL_REPLY_TIME)?;
                    continue;
                }
                Ok(Some(Message::Pong)) => continue,
                Ok(Some(Message::Close(code))) => {
                    // The server may already be gone, which is as good as an answer.
                    let _ = self.send_close(code, Instant::now() + CONTROL_REPLY_TIME);
                    return Ok(Some(Event::Closed(code)));
                }
                Ok(None) => {}
                Err(Violation { reason, close_code }) => {
                    let _ = self.send_close(Some(close_code), Instant::now() + CONTROL_REPLY_TIME);
                    return Err(ConnectionError::Protocol(reason));
                }
            }
            if is_last_read {
                return Ok(None);
            }
            is_last_read = Instant::now() >= deadline;
            let mut chunk = [0; READ_CHUNK_BYTES];
            match self.read(&mut chunk, deadline)? {
                None => return Ok(None),
                Some(0) => return Ok(Some(Event::Closed(None))),
                Some(count) => self.decoder.push(&chunk[..count]),
            }
        }
    }

    /// Says goodbye and gives the server until the deadline to do the same.
    pub(crate) fn close(mut self, code: u16, deadline: Instant) {
        if self.send_close(Some(code), deadline).is_err() {
            return;
        }
        let mut chunk = [0; READ_CHUNK_BYTES];
        while Instant::now() < deadline {
            match self.decoder.next() {
                Ok(Some(Message::Close(_))) | Err(_) => break,
                Ok(Some(_)) => {}
                Ok(None) => match self.read(&mut chunk, deadline) {
                    Ok(Some(count @ 1..)) => self.decoder.push(&chunk[..count]),
                    _ => break,
                },
            }
        }
        let _ = self.stream.shutdown(Shutdown::Both);
    }

    fn send_close(&mut self, code: Option<u16>, deadline: Instant) -> Result<(), ConnectionError> {
        let frame = frame::close(code, self.random.mask());
        self.write(&frame, deadline)
    }

    /// `None` when nothing arrived in time, `Some(0)` at the end of the stream.
    fn read(
        &mut self,
        chunk: &mut [u8],
        deadline: Instant,
    ) -> Result<Option<usize>, ConnectionError> {
        let mut waiter = Waiter::new(deadline);
        loop {
            match self.stream.read(chunk) {
                Ok(count) => return Ok(Some(count)),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if !waiter.pause() {
                        return Ok(None);
                    }
                }
                Err(error) => return Err(failed(error)),
            }
        }
    }

    fn write(&mut self, mut bytes: &[u8], deadline: Instant) -> Result<(), ConnectionError> {
        let mut waiter = Waiter::new(deadline);
        while !bytes.is_empty() {
            match self.stream.write(bytes) {
                Ok(0) => return Err(ConnectionError::Network(ErrorKind::WriteZero)),
                Ok(count) => bytes = &bytes[count..],
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if !waiter.pause() {
                        return Err(ConnectionError::TimedOut);
                    }
                }
                Err(error) => return Err(failed(error)),
            }
        }
        Ok(())
    }
}

/// Keeps the kind only, because the full text of a system error can hold an address.
fn failed(error: std::io::Error) -> ConnectionError {
    match error.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => ConnectionError::TimedOut,
        kind => ConnectionError::Network(kind),
    }
}

/// Sleeps in growing steps: short enough for a quick answer, long enough to stay idle.
struct Waiter {
    deadline: Instant,
    pause: Duration,
}

impl Waiter {
    fn new(deadline: Instant) -> Self {
        Self {
            deadline,
            pause: FIRST_PAUSE,
        }
    }

    /// Returns `false` once the deadline has passed.
    fn pause(&mut self) -> bool {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        thread::sleep(self.pause.min(left));
        self.pause = (self.pause * 2).min(LONGEST_PAUSE);
        true
    }
}

/// Unpredictable masks and handshake keys without another dependency.
///
/// The standard library seeds `RandomState` from the operating system for its hash maps, and
/// SipHash of a counter under such a key cannot be guessed. Masks protect old network
/// equipment from crafted traffic; they do not encrypt anything.
#[derive(Default)]
struct Random {
    seed: RandomState,
    counter: u64,
}

impl Random {
    fn next(&mut self) -> [u8; 8] {
        self.counter += 1;
        self.seed.hash_one(self.counter).to_ne_bytes()
    }

    fn mask(&mut self) -> [u8; 4] {
        let [a, b, c, d, ..] = self.next();
        [a, b, c, d]
    }
}
