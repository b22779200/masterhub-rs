//! `[u32 opcode LE][u32 length LE][UTF-8 JSON]`.

use crate::ConnectionError;
use std::fmt;

/// Far above any answer this program asks for. Keeps a wrong length from filling the memory.
pub const MAX_DISCORD_PAYLOAD_BYTES: usize = 1024 * 1024;

const HEADER_BYTES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum DiscordOpcode {
    Handshake = 0,
    Frame = 1,
    Close = 2,
    Ping = 3,
    Pong = 4,
}

impl DiscordOpcode {
    fn from_wire(value: u32) -> Option<Self> {
        [
            Self::Handshake,
            Self::Frame,
            Self::Close,
            Self::Ping,
            Self::Pong,
        ]
        .into_iter()
        .find(|opcode| *opcode as u32 == value)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DiscordFrame {
    pub opcode: DiscordOpcode,
    pub payload: String,
}

impl DiscordFrame {
    pub fn new(opcode: DiscordOpcode, payload: impl Into<String>) -> Self {
        Self {
            opcode,
            payload: payload.into(),
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, ConnectionError> {
        let length = u32::try_from(self.payload.len())
            .ok()
            .filter(|_| self.payload.len() <= MAX_DISCORD_PAYLOAD_BYTES)
            .ok_or(ConnectionError::Protocol("message too long"))?;
        let mut bytes = Vec::with_capacity(HEADER_BYTES + self.payload.len());
        bytes.extend((self.opcode as u32).to_le_bytes());
        bytes.extend(length.to_le_bytes());
        bytes.extend(self.payload.as_bytes());
        Ok(bytes)
    }
}

/// The payload can hold the token, user names and channels.
impl fmt::Debug for DiscordFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DiscordFrame({:?}, {} bytes)",
            self.opcode,
            self.payload.len()
        )
    }
}

/// Puts frames together from whatever pieces the pipe delivers.
///
/// After an error the start of the next frame is unknown: every further call fails, and only
/// a new connection helps.
#[derive(Default)]
pub struct DiscordFrameDecoder {
    buffer: Vec<u8>,
}

impl DiscordFrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// `None` when the next frame is not complete yet.
    pub fn next_frame(&mut self) -> Result<Option<DiscordFrame>, ConnectionError> {
        let (Some(opcode), Some(length)) = (self.number_at(0), self.number_at(4)) else {
            return Ok(None);
        };
        let opcode = DiscordOpcode::from_wire(opcode)
            .ok_or(ConnectionError::Protocol("unknown Discord opcode"))?;
        let length = usize::try_from(length)
            .ok()
            .filter(|length| *length <= MAX_DISCORD_PAYLOAD_BYTES)
            .ok_or(ConnectionError::Protocol("message too long"))?;
        let end = HEADER_BYTES + length;
        let Some(payload) = self.buffer.get(HEADER_BYTES..end) else {
            return Ok(None);
        };
        let payload = std::str::from_utf8(payload)
            .map_err(|_| ConnectionError::Protocol("text is not UTF-8"))?
            .to_string();
        self.buffer.drain(..end);
        Ok(Some(DiscordFrame { opcode, payload }))
    }

    fn number_at(&self, at: usize) -> Option<u32> {
        let bytes = self.buffer.get(at..at + 4)?;
        bytes.try_into().ok().map(u32::from_le_bytes)
    }
}

impl fmt::Debug for DiscordFrameDecoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DiscordFrameDecoder({} bytes)", self.buffer.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_two_little_endian_numbers() {
        let bytes = DiscordFrame::new(DiscordOpcode::Close, "{}")
            .encode()
            .unwrap();
        assert_eq!(bytes, [2, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
    }

    #[test]
    fn frames_come_out_whole_however_the_bytes_are_cut() {
        let frames = [
            DiscordFrame::new(DiscordOpcode::Handshake, r#"{"v":1}"#),
            DiscordFrame::new(DiscordOpcode::Ping, ""),
            DiscordFrame::new(DiscordOpcode::Frame, r#"{"name":"語音頻道"}"#),
        ];
        let bytes: Vec<u8> = frames.iter().flat_map(|f| f.encode().unwrap()).collect();
        for size in 1..=bytes.len() {
            let mut decoder = DiscordFrameDecoder::new();
            let mut seen = Vec::new();
            for piece in bytes.chunks(size) {
                decoder.push(piece);
                while let Some(frame) = decoder.next_frame().unwrap() {
                    seen.push(frame);
                }
            }
            assert_eq!(seen, frames, "pieces of {size}");
        }
    }

    #[test]
    fn bad_headers_and_text_are_refused_for_good() {
        let header =
            |opcode: u32, length: u32| [opcode.to_le_bytes(), length.to_le_bytes()].concat();
        let mut not_utf8 = header(1, 1);
        not_utf8.push(0xFF);
        // The length alone is enough: the announced bytes are never waited for.
        for bytes in [
            header(5, 0),
            header(1, u32::MAX),
            header(1, 1024 * 1024 + 1),
            not_utf8,
        ] {
            let mut decoder = DiscordFrameDecoder::new();
            decoder.push(&bytes);
            assert!(decoder.next_frame().is_err());
            decoder.push(&header(3, 0));
            assert!(decoder.next_frame().is_err());
        }
        let long = "x".repeat(MAX_DISCORD_PAYLOAD_BYTES + 1);
        assert!(DiscordFrame::new(DiscordOpcode::Frame, long)
            .encode()
            .is_err());
    }
}
