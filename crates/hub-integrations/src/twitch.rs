//! Helix request codec and single-flight state machine; never opens a network connection.
use crate::{Secret, TwitchAction};
use serde_json::json;
use std::fmt;

const API: &str = "https://api.twitch.tv/helix";
const FALLBACK_COOLDOWN_SECONDS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwitchState {
    Ready,
    AwaitingResponse,
    CoolingDown { until_unix_seconds: u64 },
    Unauthorized,
}

/// Static diagnostics only: never contains a credential, URL, body, header or peer message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TwitchError {
    #[error("invalid Twitch credentials or account configuration")]
    InvalidConfiguration,
    #[error("invalid Twitch action")]
    InvalidAction,
    #[error("a Twitch request is already awaiting a response")]
    Busy,
    #[error("Twitch credentials must be replaced")]
    Unauthorized,
    #[error("Twitch rate limit; retry after {retry_after_seconds} seconds")]
    RateLimited { retry_after_seconds: u64 },
    #[error("no Twitch response is expected")]
    UnexpectedResponse,
    #[error("invalid HTTP status")]
    InvalidStatus,
    #[error("Twitch refused the request with HTTP status {0}")]
    Rejected(u16),
}

/// Contains plaintext for a future transport, but cannot be serialized or logged by accident.
/// Only the explicit `expose_*` accessors reveal potentially sensitive wire values.
pub struct TwitchRequest {
    url: String,
    authorization: Secret,
    client_id: Secret,
    body: String,
}

impl fmt::Debug for TwitchRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TwitchRequest(<redacted>)")
    }
}

impl TwitchRequest {
    pub fn method(&self) -> &'static str {
        "POST"
    }

    /// For the transport only. Never log or export this value.
    pub fn expose_url(&self) -> &str {
        &self.url
    }

    /// For the transport only. Never log or export these values.
    pub fn expose_headers(&self) -> [(&str, &str); 3] {
        [
            ("Authorization", self.authorization.expose()),
            ("Client-Id", self.client_id.expose()),
            ("Content-Type", "application/json"),
        ]
    }

    /// For the transport only; chat/marker text can itself contain private text.
    pub fn expose_body(&self) -> &str {
        &self.body
    }
}

pub struct TwitchClient {
    token: Secret,
    client_id: Secret,
    broadcaster_id: String,
    sender_id: String,
    state: TwitchState,
    expected_status: u16,
}

impl fmt::Debug for TwitchClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwitchClient")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl TwitchClient {
    pub fn new(
        token: Secret,
        client_id: Secret,
        broadcaster_id: &str,
        sender_id: &str,
    ) -> Result<Self, TwitchError> {
        let credential = |s: &str| {
            !s.is_empty()
                && s.len() <= 4096
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        };
        let account =
            |s: &str| !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_digit());
        if !credential(token.expose())
            || !credential(client_id.expose())
            || !account(broadcaster_id)
            || !account(sender_id)
        {
            return Err(TwitchError::InvalidConfiguration);
        }
        Ok(Self {
            token,
            client_id,
            broadcaster_id: broadcaster_id.into(),
            sender_id: sender_id.into(),
            state: TwitchState::Ready,
            expected_status: 200,
        })
    }

    pub fn state(&self) -> TwitchState {
        self.state
    }

    /// Seconds are Unix epoch seconds supplied by the host. Saturates on overflow.
    pub fn retry_after_seconds(&self, now: u64) -> u64 {
        match self.state {
            TwitchState::CoolingDown { until_unix_seconds } => {
                until_unix_seconds.saturating_sub(now)
            }
            _ => 0,
        }
    }

    /// Creates one request. The caller owns HTTPS, credentials, user consent and timeouts.
    pub fn prepare(
        &mut self,
        action: &TwitchAction,
        now: u64,
    ) -> Result<TwitchRequest, TwitchError> {
        match self.state {
            TwitchState::AwaitingResponse => return Err(TwitchError::Busy),
            TwitchState::Unauthorized => return Err(TwitchError::Unauthorized),
            TwitchState::CoolingDown { until_unix_seconds } if now < until_unix_seconds => {
                return Err(TwitchError::RateLimited {
                    retry_after_seconds: until_unix_seconds - now,
                })
            }
            _ => {}
        }
        action.validate().map_err(|_| TwitchError::InvalidAction)?;
        let id = &self.broadcaster_id;
        let (path, body, expected_status) = match action {
            TwitchAction::CreateMarker { description } => (
                "/streams/markers".into(),
                json!({"user_id": id, "description": description}).to_string(),
                200,
            ),
            TwitchAction::CreateClip => (format!("/clips?broadcaster_id={id}"), String::new(), 202),
            TwitchAction::SendChatMessage { message } => (
                "/chat/messages".into(),
                json!({"broadcaster_id": id, "sender_id": self.sender_id, "message": message})
                    .to_string(),
                200,
            ),
            TwitchAction::RunAd { seconds } => {
                if ![30, 60, 90, 120, 150, 180].contains(seconds) {
                    return Err(TwitchError::InvalidAction);
                }
                (
                    "/channels/commercial".into(),
                    json!({"broadcaster_id": id, "length": seconds}).to_string(),
                    200,
                )
            }
            TwitchAction::SnoozeNextAd => (
                format!("/channels/ads/schedule/snooze?broadcaster_id={id}"),
                String::new(),
                200,
            ),
        };
        let request = TwitchRequest {
            url: format!("{API}{path}"),
            authorization: Secret::new(format!("Bearer {}", self.token.expose())),
            client_id: self.client_id.clone(),
            body,
        };
        self.expected_status = expected_status;
        self.state = TwitchState::AwaitingResponse;
        Ok(request)
    }

    /// Parse a final HTTP/1.x status line without retaining or echoing its reason phrase.
    /// HTTP/2 transports should pass their numeric final status directly to `receive`.
    pub fn receive_status_line(
        &mut self,
        line: &str,
        headers: &[(&str, &str)],
        now: u64,
    ) -> Result<(), TwitchError> {
        if line.chars().any(char::is_control) {
            return Err(TwitchError::InvalidStatus);
        }
        let mut fields = line.splitn(3, ' ');
        if !matches!(fields.next(), Some("HTTP/1.0" | "HTTP/1.1")) {
            return Err(TwitchError::InvalidStatus);
        }
        let code = fields.next().ok_or(TwitchError::InvalidStatus)?;
        if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(TwitchError::InvalidStatus);
        }
        self.receive(
            code.parse().map_err(|_| TwitchError::InvalidStatus)?,
            headers,
            now,
        )
    }

    /// Complete an already parsed final HTTP response. Body text is deliberately not accepted or logged.
    /// Header names are case insensitive. Numeric Retry-After is relative; Ratelimit-Reset is epoch.
    /// Missing, invalid or stale 429 hints get a conservative 60 second fallback. No auto-replay.
    pub fn receive(
        &mut self,
        status: u16,
        headers: &[(&str, &str)],
        now: u64,
    ) -> Result<(), TwitchError> {
        if self.state != TwitchState::AwaitingResponse {
            return Err(TwitchError::UnexpectedResponse);
        }
        if !(200..=599).contains(&status) {
            return Err(TwitchError::InvalidStatus);
        }
        let maximum = |name: &str| {
            headers
                .iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case(name))
                .filter_map(|(_, v)| v.trim().parse::<u64>().ok())
                .max()
        };
        let reset = maximum("Ratelimit-Reset").filter(|v| *v > now);
        let retry = maximum("Retry-After")
            .filter(|v| *v > 0)
            .map(|v| now.saturating_add(v));
        if status == 429 {
            let until = reset
                .into_iter()
                .chain(retry)
                .max()
                .unwrap_or_else(|| now.saturating_add(FALLBACK_COOLDOWN_SECONDS));
            self.state = TwitchState::CoolingDown {
                until_unix_seconds: until,
            };
            return Err(TwitchError::RateLimited {
                retry_after_seconds: until.saturating_sub(now),
            });
        }
        self.state = if status == 401 {
            TwitchState::Unauthorized
        } else if headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("Ratelimit-Remaining") && v.trim() == "0")
        {
            TwitchState::CoolingDown {
                until_unix_seconds: reset
                    .unwrap_or_else(|| now.saturating_add(FALLBACK_COOLDOWN_SECONDS)),
            }
        } else {
            TwitchState::Ready
        };
        if status == 401 {
            Err(TwitchError::Unauthorized)
        } else if status == self.expected_status {
            Ok(())
        } else {
            Err(TwitchError::Rejected(status))
        }
    }

    /// A transport timeout has an unknown outcome. Clear single-flight state, never retry for it.
    pub fn abandon_pending(&mut self) -> bool {
        if self.state == TwitchState::AwaitingResponse {
            self.state = TwitchState::Ready;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn client() -> TwitchClient {
        TwitchClient::new(
            Secret::new("example-oauth"),
            Secret::new("example-client"),
            "123",
            "456",
        )
        .unwrap()
    }

    #[test]
    fn all_five_wire_encodings() {
        let cases = [
            (
                TwitchAction::CreateMarker {
                    description: "A \"marker\" ☕".into(),
                },
                "/streams/markers",
                Some(json!({"user_id":"123", "description":"A \"marker\" ☕"})),
                200,
            ),
            (
                TwitchAction::CreateClip,
                "/clips?broadcaster_id=123",
                None,
                202,
            ),
            (
                TwitchAction::SendChatMessage {
                    message: "hello\nworld".into(),
                },
                "/chat/messages",
                Some(json!({"broadcaster_id":"123", "sender_id":"456", "message":"hello\nworld"})),
                200,
            ),
            (
                TwitchAction::RunAd { seconds: 60 },
                "/channels/commercial",
                Some(json!({"broadcaster_id":"123", "length":60})),
                200,
            ),
            (
                TwitchAction::SnoozeNextAd,
                "/channels/ads/schedule/snooze?broadcaster_id=123",
                None,
                200,
            ),
        ];
        let mut c = client();
        for (action, path, body, status) in cases {
            let r = c.prepare(&action, 100).unwrap();
            assert_eq!(r.method(), "POST");
            assert_eq!(r.expose_url(), format!("{API}{path}"));
            assert_eq!(
                r.expose_headers(),
                [
                    ("Authorization", "Bearer example-oauth"),
                    ("Client-Id", "example-client"),
                    ("Content-Type", "application/json")
                ]
            );
            match body {
                Some(body) => assert_eq!(
                    serde_json::from_str::<Value>(r.expose_body()).unwrap(),
                    body
                ),
                None => assert!(r.expose_body().is_empty()),
            }
            assert_eq!(c.receive(status, &[], 100), Ok(()));
        }
    }

    #[test]
    fn cooldown_uses_largest_hint_and_exact_boundary() {
        let mut c = client();
        c.prepare(&TwitchAction::CreateClip, 100).unwrap();
        assert_eq!(
            c.prepare(&TwitchAction::CreateClip, 100).unwrap_err(),
            TwitchError::Busy
        );
        assert_eq!(
            c.receive(
                429,
                &[("ratelimit-reset", "120"), ("RETRY-AFTER", "40")],
                100
            ),
            Err(TwitchError::RateLimited {
                retry_after_seconds: 40
            })
        );
        assert_eq!(c.retry_after_seconds(130), 10);
        assert_eq!(
            c.prepare(&TwitchAction::CreateClip, 139).unwrap_err(),
            TwitchError::RateLimited {
                retry_after_seconds: 1
            }
        );
        c.prepare(&TwitchAction::CreateClip, 140).unwrap();
        c.receive(
            202,
            &[("Ratelimit-Remaining", "0"), ("Ratelimit-Reset", "150")],
            140,
        )
        .unwrap();
        assert_eq!(c.retry_after_seconds(140), 10);
    }

    #[test]
    fn fallback_saturation_and_no_unsolicited_response() {
        for headers in [
            vec![],
            vec![("Ratelimit-Reset", "1")],
            vec![("Retry-After", "invalid")],
        ] {
            let mut c = client();
            c.prepare(&TwitchAction::CreateClip, 100).unwrap();
            assert_eq!(
                c.receive(429, &headers, 100),
                Err(TwitchError::RateLimited {
                    retry_after_seconds: 60
                })
            );
        }
        let mut c = client();
        assert_eq!(c.receive(200, &[], 0), Err(TwitchError::UnexpectedResponse));
        c.prepare(&TwitchAction::CreateClip, u64::MAX - 1).unwrap();
        c.receive(429, &[("Retry-After", "100")], u64::MAX - 1)
            .unwrap_err();
        assert_eq!(c.retry_after_seconds(u64::MAX - 1), 1);
    }

    #[test]
    fn errors_and_debug_never_echo_secrets() {
        let mut c = client();
        let action = TwitchAction::SendChatMessage {
            message: "example-oauth example-client".into(),
        };
        let r = c.prepare(&action, 0).unwrap();
        let error = c
            .receive(401, &[("private", "example-oauth")], 0)
            .unwrap_err();
        let diagnostic = format!("{c:?} {r:?} {action:?} {error:?} {error}");
        for secret in ["example-oauth", "example-client", "123", "456"] {
            assert!(!diagnostic.contains(secret));
        }
        assert_eq!(
            c.prepare(&action, 1).unwrap_err(),
            TwitchError::Unauthorized
        );
        assert!(TwitchClient::new(
            Secret::new("bad\r\nheader"),
            Secret::new("client"),
            "123",
            "456"
        )
        .is_err());
        assert!(TwitchClient::new(
            Secret::new("token"),
            Secret::new("client"),
            "1&injected=2",
            "456"
        )
        .is_err());
    }

    #[test]
    fn validation_timeout_and_status_errors() {
        let mut c = client();
        assert_eq!(
            c.prepare(&TwitchAction::RunAd { seconds: 1 }, 0)
                .unwrap_err(),
            TwitchError::InvalidAction
        );
        assert_eq!(c.state(), TwitchState::Ready);
        c.prepare(&TwitchAction::CreateClip, 0).unwrap();
        assert_eq!(c.receive(999, &[], 0), Err(TwitchError::InvalidStatus));
        assert_eq!(c.receive(403, &[], 0), Err(TwitchError::Rejected(403)));
        c.prepare(&TwitchAction::CreateClip, 0).unwrap();
        assert!(c.abandon_pending());
        assert!(!c.abandon_pending());
        assert_eq!(c.receive(202, &[], 0), Err(TwitchError::UnexpectedResponse));
    }

    #[test]
    fn raw_status_lines_and_rate_headers_fail_safely() {
        let mut c = client();
        c.prepare(&TwitchAction::CreateClip, 100).unwrap();
        for line in [
            "example-oauth",
            "HTTP/1.1 +200 private",
            "HTTP/1.1 20 private",
            "HTTP/1.1 200\r\nprivate",
            "HTTP/1.1 100 Continue",
            "HTTP/3 200 private",
        ] {
            let error = c.receive_status_line(line, &[], 100).unwrap_err();
            assert_eq!(error, TwitchError::InvalidStatus);
            assert!(!format!("{error:?} {error}").contains("example-oauth"));
            assert_eq!(c.state(), TwitchState::AwaitingResponse);
        }
        c.receive_status_line("HTTP/1.1 202 private reason", &[], 100)
            .unwrap();
        c.prepare(&TwitchAction::CreateClip, 100).unwrap();
        assert_eq!(
            c.receive_status_line(
                "HTTP/1.0 429 private reason",
                &[("Ratelimit-Reset", "130"), ("Retry-After", "1")],
                100
            ),
            Err(TwitchError::RateLimited {
                retry_after_seconds: 30
            })
        );
        c.prepare(&TwitchAction::CreateClip, 130).unwrap();
        assert_eq!(c.receive(500, &[], 130), Err(TwitchError::Rejected(500)));
        c.prepare(&TwitchAction::CreateClip, 130).unwrap();
        c.receive(202, &[("Ratelimit-Remaining", "0")], 130)
            .unwrap();
        assert_eq!(c.retry_after_seconds(130), 60);
    }
}
