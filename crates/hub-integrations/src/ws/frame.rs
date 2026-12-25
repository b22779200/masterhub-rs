//! Client side of the RFC 6455 framing rules, without a socket.

/// OBS answers this client with a few hundred bytes. The limit only stops a broken server
/// from filling the memory.
pub const MAX_MESSAGE_BYTES: usize = 256 * 1024;

const MAX_CONTROL_BYTES: usize = 125;

pub const CLOSE_NORMAL: u16 = 1000;
pub const CLOSE_PROTOCOL_ERROR: u16 = 1002;
const CLOSE_UNSUPPORTED_DATA: u16 = 1003;
const CLOSE_INVALID_TEXT: u16 = 1007;
const CLOSE_TOO_BIG: u16 = 1009;

const CONTINUATION: u8 = 0x0;
const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xa;

const FIN: u8 = 0x80;
const RESERVED: u8 = 0x70;
const MASKED: u8 = 0x80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Text(String),
    Ping(Vec<u8>),
    Pong,
    /// The close code, if the server gave one.
    Close(Option<u16>),
}

/// The server broke a rule. RFC 6455 has the client give up on the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Violation {
    pub reason: &'static str,
    pub close_code: u16,
}

fn violation<T>(reason: &'static str) -> Result<T, Violation> {
    Err(Violation {
        reason,
        close_code: CLOSE_PROTOCOL_ERROR,
    })
}

const TOO_BIG: Violation = Violation {
    reason: "message too large",
    close_code: CLOSE_TOO_BIG,
};

pub fn text(text: &str, mask: [u8; 4]) -> Vec<u8> {
    encode(TEXT, text.as_bytes(), mask)
}

pub fn pong(ping: &[u8], mask: [u8; 4]) -> Vec<u8> {
    encode(PONG, ping, mask)
}

pub fn close(code: Option<u16>, mask: [u8; 4]) -> Vec<u8> {
    match code {
        Some(code) => encode(CLOSE, &code.to_be_bytes(), mask),
        None => encode(CLOSE, &[], mask),
    }
}

/// One whole frame. Everything a client sends has to be masked.
fn encode(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(payload.len() + 14);
    frame.push(FIN | opcode);
    match payload.len() {
        len @ 0..=125 => frame.push(MASKED | len as u8),
        len @ 126..=0xffff => {
            frame.push(MASKED | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        }
        len => {
            frame.push(MASKED | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().zip(mask.iter().cycle()).map(|(b, m)| b ^ m));
    frame
}

/// Turns received bytes into messages, however the network split them up.
#[derive(Default)]
pub struct Decoder {
    received: Vec<u8>,
    /// Text of a message whose last fragment has not arrived yet.
    unfinished: Option<Vec<u8>>,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.received.extend_from_slice(bytes);
    }

    /// The next complete message, or `None` until more bytes arrive.
    pub fn next(&mut self) -> Result<Option<Message>, Violation> {
        while let Some((first, payload)) = self.next_frame()? {
            let last = first & FIN != 0;
            match first & 0x0f {
                TEXT if self.unfinished.is_some() => {
                    return violation("new message inside another one");
                }
                TEXT if last => return finish_text(payload).map(Some),
                TEXT => self.unfinished = Some(payload),
                CONTINUATION => {
                    let Some(mut text) = self.unfinished.take() else {
                        return violation("continuation without a beginning");
                    };
                    if text.len() + payload.len() > MAX_MESSAGE_BYTES {
                        return Err(TOO_BIG);
                    }
                    text.extend_from_slice(&payload);
                    if last {
                        return finish_text(text).map(Some);
                    }
                    self.unfinished = Some(text);
                }
                BINARY => {
                    return Err(Violation {
                        reason: "binary message",
                        close_code: CLOSE_UNSUPPORTED_DATA,
                    });
                }
                PING => return Ok(Some(Message::Ping(payload))),
                PONG => return Ok(Some(Message::Pong)),
                CLOSE => return read_close(&payload).map(Some),
                _ => return violation("unknown frame type"),
            }
        }
        Ok(None)
    }

    /// Checks the header as soon as it is there, so an oversized frame is never collected.
    fn next_frame(&mut self) -> Result<Option<(u8, Vec<u8>)>, Violation> {
        let [first, second, rest @ ..] = self.received.as_slice() else {
            return Ok(None);
        };
        if first & RESERVED != 0 {
            return violation("extension that was not agreed on");
        }
        if second & MASKED != 0 {
            return violation("masked frame from the server");
        }
        let is_control = first & 0x08 != 0;
        let short = usize::from(*second);
        if is_control && (first & FIN == 0 || short > MAX_CONTROL_BYTES) {
            return violation("control frame split or too large");
        }
        let (length_bytes, length) = match (short, rest) {
            (126, [a, b, ..]) => (2, u64::from(u16::from_be_bytes([*a, *b]))),
            (127, [a, b, c, d, e, f, g, h, ..]) => {
                (8, u64::from_be_bytes([*a, *b, *c, *d, *e, *f, *g, *h]))
            }
            (126 | 127, _) => return Ok(None),
            _ => (0, short as u64),
        };
        let length = usize::try_from(length)
            .ok()
            .filter(|length| *length <= MAX_MESSAGE_BYTES)
            .ok_or(TOO_BIG)?;
        let start = 2 + length_bytes;
        let first = *first;
        if self.received.len() < start + length {
            return Ok(None);
        }
        let payload = self.received[start..start + length].to_vec();
        self.received.drain(..start + length);
        Ok(Some((first, payload)))
    }
}

fn finish_text(bytes: Vec<u8>) -> Result<Message, Violation> {
    String::from_utf8(bytes)
        .map(Message::Text)
        .map_err(|_| Violation {
            reason: "text that is not UTF-8",
            close_code: CLOSE_INVALID_TEXT,
        })
}

fn read_close(payload: &[u8]) -> Result<Message, Violation> {
    match payload {
        [] => Ok(Message::Close(None)),
        // The reason text after the code is ignored: it can hold names or paths.
        [high, low, ..] => match u16::from_be_bytes([*high, *low]) {
            // 1004 to 1006 and 1015 are reserved and must not be sent.
            code @ (1000..=1003 | 1007..=1014 | 3000..=4999) => Ok(Message::Close(Some(code))),
            _ => violation("invalid close code"),
        },
        [_] => violation("invalid close code"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASK: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];

    fn decode(bytes: &[u8]) -> Result<Vec<Message>, Violation> {
        let mut decoder = Decoder::default();
        decoder.push(bytes);
        let mut messages = vec![];
        while let Some(message) = decoder.next()? {
            messages.push(message);
        }
        Ok(messages)
    }

    fn hello() -> Message {
        Message::Text("Hello".to_string())
    }

    /// RFC 6455 section 5.7.
    #[test]
    fn matches_the_examples_in_the_standard() {
        assert_eq!(
            text("Hello", MASK),
            [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]
        );
        assert_eq!(
            pong(b"Hello", MASK),
            [0x8a, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]
        );
        assert_eq!(decode(b"\x81\x05Hello"), Ok(vec![hello()]));
        assert_eq!(decode(b"\x01\x03Hel\x80\x02lo"), Ok(vec![hello()]));
        assert_eq!(
            decode(b"\x89\x05Hello"),
            Ok(vec![Message::Ping(b"Hello".to_vec())])
        );
    }

    #[test]
    fn all_three_length_forms_are_written_and_read() {
        for (length, header) in [(125, 2), (126, 4), (65_535, 4), (65_536, 10)] {
            let body = "x".repeat(length);
            let mut frame = text(&body, [0; 4]);
            assert_eq!(frame.len(), header + 4 + length);
            // Without the mask it is what a server would send.
            frame[1] &= 0x7f;
            frame.drain(header..header + 4);
            assert_eq!(decode(&frame), Ok(vec![Message::Text(body)]));
        }
    }

    #[test]
    fn messages_survive_any_split_and_control_frames_in_between() {
        let bytes = [
            b"\x01\x03",
            "場".as_bytes(),
            b"\x89\x01p\x80\x02OK\x88\x02\x0f\xa9",
        ]
        .concat();
        let expected = [
            Message::Ping(b"p".to_vec()),
            Message::Text("場OK".to_string()),
            Message::Close(Some(4009)),
        ];
        assert_eq!(decode(&bytes).unwrap(), expected);

        let mut decoder = Decoder::default();
        let mut messages = vec![];
        for byte in bytes {
            decoder.push(&[byte]);
            messages.extend(decoder.next().unwrap());
        }
        assert_eq!(messages, expected);
        assert!(decoder.received.is_empty());
    }

    #[test]
    fn broken_rules_are_reported_with_the_right_close_code() {
        let too_long = [&[0x81, 127][..], &u64::MAX.to_be_bytes()].concat();
        let just_too_long = [
            &[0x81, 127][..],
            &(MAX_MESSAGE_BYTES as u64 + 1).to_be_bytes(),
        ]
        .concat();
        let cases: [(&[u8], u16); 15] = [
            (b"\x81\x85", 1002),
            (b"\xc1\x00", 1002),
            (b"\x83\x00", 1002),
            (b"\x8b\x00", 1002),
            (b"\x09\x00", 1002),
            (b"\x89\x7e", 1002),
            (b"\x80\x00", 1002),
            (b"\x01\x00\x81\x00", 1002),
            (b"\x88\x01\x03", 1002),
            (b"\x88\x02\x03\xed", 1002),
            (b"\x88\x02\x00\x00", 1002),
            (b"\x82\x00", 1003),
            (b"\x81\x01\xff", 1007),
            (&too_long, 1009),
            (&just_too_long, 1009),
        ];
        for (bytes, code) in cases {
            assert_eq!(decode(bytes).unwrap_err().close_code, code, "{bytes:x?}");
        }
    }

    #[test]
    fn fragments_cannot_add_up_past_the_limit() {
        let fragment = |first: u8| {
            let mut frame = vec![first, 126, 0xff, 0xff];
            frame.resize(4 + 0xffff, b'x');
            frame
        };
        let mut decoder = Decoder::default();
        decoder.push(&fragment(0x01));
        let result = (0..5).find_map(|_| {
            decoder.push(&fragment(0x00));
            decoder.next().err()
        });
        assert_eq!(result, Some(TOO_BIG));
    }
}
