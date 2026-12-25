//! On the pipe, every message is one line that ends with LF.

use crate::ConnectionError;
use std::fmt;

/// A large scene collection makes long answers. Keeps an endless line from filling the memory.
pub const MAX_STREAMLABS_LINE_BYTES: usize = 8 * 1024 * 1024;

/// Bytes to write to the pipe for one message.
pub fn encode_streamlabs_line(message: &str) -> Result<Vec<u8>, ConnectionError> {
    if message.contains('\n') {
        return Err(ConnectionError::Protocol("line break in a message"));
    }
    if message.len() > MAX_STREAMLABS_LINE_BYTES {
        return Err(ConnectionError::Protocol("message too long"));
    }
    Ok([message.as_bytes(), b"\n"].concat())
}

/// Puts lines together from whatever pieces the pipe delivers. After an error only a new
/// connection helps.
#[derive(Default)]
pub struct StreamlabsLineDecoder {
    buffer: Vec<u8>,
    /// Bytes already known to hold no line end, so that a long line is not searched again.
    searched: usize,
}

impl StreamlabsLineDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// `None` when the next line is not complete yet. Empty lines are skipped.
    pub fn next_line(&mut self) -> Result<Option<String>, ConnectionError> {
        loop {
            let end = self.buffer[self.searched..]
                .iter()
                .position(|b| *b == b'\n');
            let length = end.map_or(self.buffer.len(), |end| self.searched + end);
            if length > MAX_STREAMLABS_LINE_BYTES {
                return Err(ConnectionError::Protocol("message too long"));
            }
            if end.is_none() {
                self.searched = length;
                return Ok(None);
            }
            let line = std::str::from_utf8(&self.buffer[..length])
                .map_err(|_| ConnectionError::Protocol("text is not UTF-8"))?
                .trim()
                .to_string();
            self.buffer.drain(..=length);
            self.searched = 0;
            if !line.is_empty() {
                return Ok(Some(line));
            }
        }
    }
}

/// The text can hold names and paths.
impl fmt::Debug for StreamlabsLineDecoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StreamlabsLineDecoder({} bytes)", self.buffer.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_out_whole_however_the_bytes_are_cut() {
        let bytes = "{\"a\":\"場景\"}\n\r\n\n{\"b\":2}\r\n{\"c\"".as_bytes();
        for size in 1..=bytes.len() {
            let mut decoder = StreamlabsLineDecoder::new();
            let mut seen = Vec::new();
            for piece in bytes.chunks(size) {
                decoder.push(piece);
                while let Some(line) = decoder.next_line().unwrap() {
                    seen.push(line);
                }
            }
            assert_eq!(seen, ["{\"a\":\"場景\"}", "{\"b\":2}"], "pieces of {size}");
        }
    }

    #[test]
    fn long_and_unreadable_lines_are_refused_for_good() {
        let long = vec![b'x'; MAX_STREAMLABS_LINE_BYTES + 1];
        for bytes in [long.as_slice(), b"\xFF\n"] {
            let mut decoder = StreamlabsLineDecoder::new();
            decoder.push(bytes);
            assert!(decoder.next_line().is_err());
            decoder.push(b"\n{}\n");
            assert!(decoder.next_line().is_err());
        }
        assert_eq!(encode_streamlabs_line("{}").unwrap(), b"{}\n");
        assert!(encode_streamlabs_line("{\n}").is_err());
    }
}
