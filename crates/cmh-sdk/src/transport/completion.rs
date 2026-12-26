//! Completion policy shared by native overlapped I/O and deterministic tests.
use crate::error::{Error, Result};
use std::time::Duration;

pub(super) enum Wait {
    Ready,
    Timeout,
    Failed,
}
pub(super) trait Pending {
    fn wait(&mut self, timeout: Duration) -> Wait;
    fn result(&mut self) -> Result<usize>;
    /// Must wait for cancellation completion before releasing the buffer or OVERLAPPED.
    /// Some operations complete just before cancellation; retain that result.
    fn cancel_and_drain(&mut self) -> Result<Option<usize>>;
}

pub(super) fn complete(io: &mut impl Pending, timeout: Duration) -> Result<Option<usize>> {
    match io.wait(timeout) {
        Wait::Ready => io.result().map(Some),
        Wait::Timeout => io.cancel_and_drain(),
        Wait::Failed => {
            io.cancel_and_drain()?;
            Err(Error::disconnected("waiting for HID I/O failed"))
        }
    }
}

/// Windows takes a report no shorter than the longest one of its kind. A longer one is passed on
/// as it is, and Windows decides, as with hidapi.
pub(super) fn outgoing(report: &[u8], longest: usize) -> Result<Vec<u8>> {
    if report.is_empty() {
        return Err(Error::backend("empty HID report"));
    }
    let mut data = report.to_vec();
    data.resize(longest.max(report.len()), 0);
    Ok(data)
}

/// Copies what was read and returns its length. Windows puts a zero in front of reports without a
/// number and may return more than the protocol uses; both are cut, as hidapi did.
pub(super) fn incoming(read: &[u8], buf: &mut [u8]) -> usize {
    let report = read.strip_prefix(&[0]).unwrap_or(read);
    let len = report.len().min(buf.len());
    buf[..len].copy_from_slice(&report[..len]);
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_have_the_length_windows_wants_and_are_never_refused_for_it() {
        assert_eq!(outgoing(&[3, 7], 4).unwrap(), [3, 7, 0, 0]);
        assert_eq!(outgoing(&[3, 7, 9], 2).unwrap(), [3, 7, 9]);
        assert!(outgoing(&[], 4).is_err());
    }
    #[test]
    fn a_read_longer_than_the_protocol_buffer_is_cut_instead_of_ending_the_reader() {
        let mut buf = [0; 3];
        assert_eq!(incoming(&[1, 2, 3, 4, 5], &mut buf), 3);
        assert_eq!(buf, [1, 2, 3]);
        assert_eq!(incoming(&[0, 1, 2], &mut buf), 2);
        assert_eq!(buf[..2], [1, 2]);
        assert_eq!(incoming(&[], &mut buf), 0);
    }
    struct Fake {
        wait: Wait,
        result: Option<usize>,
        gone: bool,
        cancelled: usize,
        waits: usize,
    }
    impl Pending for Fake {
        fn wait(&mut self, _: Duration) -> Wait {
            self.waits += 1;
            match self.wait {
                Wait::Ready => Wait::Ready,
                Wait::Timeout => Wait::Timeout,
                Wait::Failed => Wait::Failed,
            }
        }
        fn result(&mut self) -> Result<usize> {
            if self.gone {
                Err(Error::disconnected("unplugged"))
            } else {
                Ok(self.result.unwrap())
            }
        }
        fn cancel_and_drain(&mut self) -> Result<Option<usize>> {
            self.cancelled += 1;
            if self.gone {
                Err(Error::disconnected("unplugged"))
            } else {
                Ok(self.result)
            }
        }
    }
    fn fake(wait: Wait, result: Option<usize>) -> Fake {
        Fake {
            wait,
            result,
            gone: false,
            cancelled: 0,
            waits: 0,
        }
    }
    #[test]
    fn timeout_cancels_once_and_next_read_recovers_without_spinning() {
        let mut io = fake(Wait::Timeout, None);
        assert_eq!(complete(&mut io, Duration::from_millis(100)).unwrap(), None);
        assert_eq!((io.cancelled, io.waits), (1, 1));
        io.wait = Wait::Ready;
        io.result = Some(64);
        assert_eq!(complete(&mut io, Duration::ZERO).unwrap(), Some(64));
    }
    #[test]
    fn completion_racing_timeout_does_not_drop_a_key_report() {
        let mut io = fake(Wait::Timeout, Some(64));
        assert_eq!(complete(&mut io, Duration::ZERO).unwrap(), Some(64));
        assert_eq!(io.cancelled, 1);
    }
    #[test]
    fn removal_and_failed_wait_cancel_before_returning_error() {
        for wait in [Wait::Timeout, Wait::Failed] {
            let mut io = fake(wait, None);
            io.gone = true;
            assert!(complete(&mut io, Duration::ZERO).is_err());
            assert_eq!(io.cancelled, 1);
        }
        let mut io = fake(Wait::Failed, Some(64));
        assert!(complete(&mut io, Duration::ZERO).is_err());
        assert_eq!(io.cancelled, 1);
    }
}
