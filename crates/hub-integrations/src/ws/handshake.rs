//! The HTTP upgrade that opens a WebSocket connection.

use super::sha1::sha1;
use crate::base64::base64;

/// Fixed by RFC 6455 section 1.3.
const ACCEPT_SUFFIX: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Asks for no extension and no subprotocol: OBS then uses JSON text messages.
pub fn request(host: &str, key: &str) -> String {
    format!(
        "GET / HTTP/1.1\r\n\
         Host: {host}\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Key: {key}\r\n\
         Sec-WebSocket-Version: 13\r\n\r\n"
    )
}

pub fn accept_for(key: &str) -> String {
    base64(&sha1(format!("{key}{ACCEPT_SUFFIX}").as_bytes()))
}

/// Whether the answer, up to its blank line, accepts exactly what was asked for.
pub fn is_accepted(head: &[u8], key: &str) -> bool {
    let Ok(head) = std::str::from_utf8(head) else {
        return false;
    };
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap_or_default();
    if !(status == "HTTP/1.1 101" || status.starts_with("HTTP/1.1 101 ")) {
        return false;
    }
    let (mut upgrade, mut connection, mut accept) = (false, false, false);
    for line in lines.filter(|line| !line.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            return false;
        };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "upgrade" => upgrade = value.eq_ignore_ascii_case("websocket"),
            "connection" => {
                connection |= value
                    .split(',')
                    .any(|token| token.trim().eq_ignore_ascii_case("upgrade"));
            }
            "sec-websocket-accept" => accept = value == accept_for(key),
            // Neither was asked for, so the server must not choose one.
            "sec-websocket-extensions" | "sec-websocket-protocol" => return false,
            _ => {}
        }
    }
    upgrade && connection && accept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Key and answer are the example in RFC 6455 section 1.3.
    const KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";
    const GOOD: &str = "HTTP/1.1 101 Switching Protocols\r\n\
        Upgrade: websocket\r\n\
        Connection: Upgrade\r\n\
        Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n";

    #[test]
    fn accepts_the_example_in_the_standard() {
        assert_eq!(accept_for(KEY), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert!(is_accepted(GOOD.as_bytes(), KEY));
        let other_style = GOOD
            .replace("Upgrade: websocket", "upgrade:WebSocket")
            .replace("Connection: Upgrade", "CONNECTION: keep-alive, upgrade");
        assert!(is_accepted(other_style.as_bytes(), KEY));
    }

    #[test]
    fn refuses_everything_else() {
        assert!(!is_accepted(GOOD.as_bytes(), "another key"));
        assert!(!is_accepted(b"\xff", KEY));
        for (from, to) in [
            ("HTTP/1.1 101", "HTTP/1.1 200"),
            ("HTTP/1.1 101", "HTTP/1.1 1010"),
            ("Upgrade: websocket\r\n", ""),
            ("Connection: Upgrade\r\n", "Connection: close\r\n"),
            ("Sec-WebSocket-Accept", "Sec-WebSocket-Other"),
            ("+xOo=", "+xOO="),
            ("Upgrade: websocket", "no colon"),
            ("\r\n\r\n", "\r\nSec-WebSocket-Extensions: x\r\n\r\n"),
            ("\r\n\r\n", "\r\nSec-WebSocket-Protocol: x\r\n\r\n"),
        ] {
            let changed = GOOD.replacen(from, to, 1);
            assert_ne!(changed, GOOD);
            assert!(!is_accepted(changed.as_bytes(), KEY), "{changed}");
        }
    }
}
