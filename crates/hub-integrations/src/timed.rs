//! Waiting with a deadline on streams that never wait themselves.

use crate::ConnectionError;
use std::io::{ErrorKind, Read, Write};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const FIRST_PAUSE: Duration = Duration::from_millis(1);
const LONGEST_PAUSE: Duration = Duration::from_millis(16);

/// `None` when nothing arrived in time, `Some(0)` at the end of the stream. A deadline in the
/// past still takes what has arrived.
pub(crate) fn read(
    stream: &mut (impl Read + ?Sized),
    chunk: &mut [u8],
    deadline: Instant,
) -> Result<Option<usize>, ConnectionError> {
    let mut waiter = Waiter::new(deadline);
    loop {
        match stream.read(chunk) {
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

pub(crate) fn write(
    stream: &mut (impl Write + ?Sized),
    mut bytes: &[u8],
    deadline: Instant,
) -> Result<(), ConnectionError> {
    let mut waiter = Waiter::new(deadline);
    while !bytes.is_empty() {
        match stream.write(bytes) {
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

/// Keeps the kind only, because the full text of a system error can hold an address.
pub(crate) fn failed(error: std::io::Error) -> ConnectionError {
    match error.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => ConnectionError::TimedOut,
        kind => ConnectionError::Network(kind),
    }
}

/// Sleeps in growing steps: short enough for a quick answer, long enough to stay idle.
pub(crate) struct Waiter {
    deadline: Instant,
    pause: Duration,
}

impl Waiter {
    pub(crate) fn new(deadline: Instant) -> Self {
        Self {
            deadline,
            pause: FIRST_PAUSE,
        }
    }

    /// Returns `false` once the deadline has passed.
    pub(crate) fn pause(&mut self) -> bool {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        thread::sleep(self.pause.min(left));
        self.pause = (self.pause * 2).min(LONGEST_PAUSE);
        true
    }
}
