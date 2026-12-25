use crate::{PluginError, ValidatedPlugin};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const MAX_PLUGIN_MESSAGE_BYTES: usize = 64 * 1024;
pub const MAX_PENDING_REQUESTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JsonRpcVersion {
    #[serde(rename = "2.0")]
    V2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PluginRequestId {
    Number(i64),
    Text(String),
    Null,
}

/// Parameters must be an object or array; use `from_json` at an untrusted boundary.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginHostRequest {
    pub jsonrpc: JsonRpcVersion,
    pub id: PluginRequestId,
    pub method: String,
    pub params: Value,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum PluginHostResponse {
    Success {
        jsonrpc: JsonRpcVersion,
        id: PluginRequestId,
        result: Value,
    },
    Failure {
        jsonrpc: JsonRpcVersion,
        id: PluginRequestId,
        error: PluginRpcError,
    },
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginRpcError {
    pub code: i64,
    pub message: String,
}

/// The supported subset of Stream Deck's native event names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginEventKind {
    KeyDown,
    KeyUp,
    WillAppear,
    WillDisappear,
    DidReceiveSettings,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginEventParams {
    pub action: String,
    pub context: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    pub payload: Value,
}

/// Native community event envelope, explicitly bridged to a JSON-RPC notification.
/// Registration, commands, native manifests and additional events are outside API 1.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamDeckEvent {
    pub event: PluginEventKind,
    pub action: String,
    pub context: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    pub payload: Value,
}

/// JSON-RPC notification: deliberately has no request id and receives no response.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginEvent {
    pub jsonrpc: JsonRpcVersion,
    pub method: PluginEventKind,
    pub params: PluginEventParams,
}

// Payloads and peer error messages may contain credentials; no diagnostic echoes them.
macro_rules! opaque_debug {
    ($($ty:ty),+ $(,)?) => {$(
        impl std::fmt::Debug for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(concat!(stringify!($ty), "(<redacted>)"))
            }
        }
    )+};
}
opaque_debug!(
    PluginHostRequest,
    PluginHostResponse,
    PluginRpcError,
    PluginEventParams,
    PluginEvent,
    StreamDeckEvent
);

fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, PluginError> {
    if bytes.len() > MAX_PLUGIN_MESSAGE_BYTES {
        return Err(PluginError::TooLarge);
    }
    serde_json::from_slice(bytes).map_err(|_| PluginError::InvalidMessage)
}

fn structured(value: &Value) -> bool {
    value.is_object() || value.is_array()
}

impl PluginHostRequest {
    pub fn from_json(bytes: &[u8]) -> Result<Self, PluginError> {
        let request: Self = decode(bytes)?;
        if request.method.is_empty()
            || request.method.starts_with("rpc.")
            || !structured(&request.params)
        {
            return Err(PluginError::InvalidMessage);
        }
        Ok(request)
    }
}

impl PluginHostResponse {
    pub fn from_json(bytes: &[u8]) -> Result<Self, PluginError> {
        decode(bytes)
    }

    pub fn id(&self) -> &PluginRequestId {
        match self {
            Self::Success { id, .. } | Self::Failure { id, .. } => id,
        }
    }
}

impl PluginEvent {
    pub fn from_json(bytes: &[u8]) -> Result<Self, PluginError> {
        decode(bytes)
    }

    /// Converts only the supported native event subset. This never grants consent.
    pub fn from_stream_deck_json(bytes: &[u8]) -> Result<Self, PluginError> {
        let native: StreamDeckEvent = decode(bytes)?;
        let event = Self {
            jsonrpc: JsonRpcVersion::V2,
            method: native.event,
            params: PluginEventParams {
                action: native.action,
                context: native.context,
                device: native.device,
                payload: native.payload,
            },
        };
        check_size(&event)?;
        Ok(event)
    }

    pub fn to_stream_deck_json(&self) -> Result<Vec<u8>, PluginError> {
        check_size(self)?;
        let native = StreamDeckEvent {
            event: self.method,
            action: self.params.action.clone(),
            context: self.params.context.clone(),
            device: self.params.device.clone(),
            payload: self.params.payload.clone(),
        };
        check_size(&native)?;
        serde_json::to_vec(&native).map_err(|_| PluginError::InvalidMessage)
    }
}

/// In-memory consent and response correlation. No executable, IPC, or OS sandbox is created.
/// Approval belongs to this immutable validated manifest snapshot, not its mutable id/version.
#[derive(Debug)]
pub struct PluginHostSession {
    plugin: ValidatedPlugin,
    approved: bool,
    next_id: i64,
    pending: BTreeSet<i64>,
}

impl PluginHostSession {
    pub fn new(plugin: ValidatedPlugin) -> Self {
        Self {
            plugin,
            approved: false,
            next_id: 1,
            pending: BTreeSet::new(),
        }
    }

    /// Call only after a trusted UI obtains explicit user approval for this snapshot.
    pub fn approve_by_user(&mut self) {
        self.approved = true;
    }

    pub fn revoke(&mut self) {
        self.approved = false;
        self.pending.clear();
    }

    fn authorize(&self, action: &str) -> Result<(), PluginError> {
        if !self.approved {
            return Err(PluginError::ApprovalRequired);
        }
        if !self
            .plugin
            .manifest()
            .actions
            .iter()
            .any(|a| a.id == action)
        {
            return Err(PluginError::UnknownAction);
        }
        Ok(())
    }

    pub fn request(
        &mut self,
        action: &str,
        context: &str,
        payload: Value,
    ) -> Result<PluginHostRequest, PluginError> {
        self.authorize(action)?;
        if self.pending.len() >= MAX_PENDING_REQUESTS {
            return Err(PluginError::TooManyPending);
        }
        let id = self.next_id;
        let next = id.checked_add(1).ok_or(PluginError::TooManyPending)?;
        let request = PluginHostRequest {
            jsonrpc: JsonRpcVersion::V2,
            id: PluginRequestId::Number(id),
            method: "execute".into(),
            params: json!({"action": action, "context": context, "payload": payload}),
        };
        check_size(&request)?;
        self.next_id = next;
        self.pending.insert(id);
        Ok(request)
    }

    pub fn event(&self, event: PluginEvent) -> Result<PluginEvent, PluginError> {
        self.authorize(&event.params.action)?;
        check_size(&event)?;
        Ok(event)
    }

    /// A transport should call this on timeout; late or duplicate replies are then rejected.
    pub fn cancel(&mut self, id: i64) -> bool {
        self.pending.remove(&id)
    }

    pub fn receive(&mut self, bytes: &[u8]) -> Result<PluginHostResponse, PluginError> {
        if !self.approved {
            return Err(PluginError::ApprovalRequired);
        }
        let response = PluginHostResponse::from_json(bytes)?;
        match response.id() {
            PluginRequestId::Number(id) if self.pending.remove(id) => Ok(response),
            _ => Err(PluginError::UnexpectedResponse),
        }
    }
}

fn check_size(value: &impl Serialize) -> Result<(), PluginError> {
    if serde_json::to_vec(value)
        .map_err(|_| PluginError::InvalidMessage)?
        .len()
        > MAX_PLUGIN_MESSAGE_BYTES
    {
        Err(PluginError::TooLarge)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginManifestValidator;

    fn session() -> PluginHostSession {
        // Keep protocol fixtures independent of the manifest module internals.
        let raw = br#"{"id":"org.example.demo","name":"Demo","version":"1.0.0","api_version":1,"permissions":[],"actions":[{"id":"demo.run","name":"Run"}],"safety_level":"low"}"#;
        PluginHostSession::new(PluginManifestValidator.from_json(raw).unwrap())
    }

    #[test]
    fn consent_correlation_replay_and_revocation() {
        let mut s = session();
        assert_eq!(
            s.request("demo.run", "key", Value::Null),
            Err(PluginError::ApprovalRequired)
        );
        s.approve_by_user();
        assert_eq!(
            s.request("other.run", "key", Value::Null),
            Err(PluginError::UnknownAction)
        );
        let request = s.request("demo.run", "key", json!({})).unwrap();
        assert_eq!(request.id, PluginRequestId::Number(1));
        let reply = br#"{"jsonrpc":"2.0","id":1,"result":null}"#;
        assert!(s.receive(reply).is_ok());
        assert_eq!(s.receive(reply), Err(PluginError::UnexpectedResponse));
        let request = s.request("demo.run", "key", Value::Null).unwrap();
        s.revoke();
        s.approve_by_user();
        assert!(!s.cancel(match request.id {
            PluginRequestId::Number(id) => id,
            _ => unreachable!(),
        }));
        assert_eq!(s.receive(reply), Err(PluginError::UnexpectedResponse));
    }

    #[test]
    fn invalid_rpc_and_peer_text_are_not_echoed() {
        for raw in [
            r#"{"jsonrpc":"1.0","id":1,"result":0}"#,
            r#"{"jsonrpc":"2.0","id":1,"result":0,"error":{"code":-1,"message":"private"}}"#,
            r#"{"jsonrpc":"2.0","id":true,"result":0}"#,
            r#"{"jsonrpc":"2.0","id":1}"#,
        ] {
            assert_eq!(
                PluginHostResponse::from_json(raw.as_bytes()),
                Err(PluginError::InvalidMessage)
            );
        }
        assert_eq!(
            PluginHostRequest::from_json(
                br#"{"jsonrpc":"2.0","id":1,"method":"execute","params":false}"#
            ),
            Err(PluginError::InvalidMessage)
        );
        let mut s = session();
        s.approve_by_user();
        let r = s
            .request("demo.run", "private", json!({"private":"private"}))
            .unwrap();
        assert!(!format!("{r:?}").contains("private"));
        let response = s
            .receive(br#"{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"private"}}"#)
            .unwrap();
        assert!(!format!("{response:?}").contains("private"));
    }

    #[test]
    fn bounded_pending_and_notifications() {
        let mut s = session();
        s.approve_by_user();
        let event = PluginEvent {
            jsonrpc: JsonRpcVersion::V2,
            method: PluginEventKind::KeyDown,
            params: PluginEventParams {
                action: "demo.run".into(),
                context: "key".into(),
                device: None,
                payload: json!({}),
            },
        };
        let wire = serde_json::to_vec(&s.event(event).unwrap()).unwrap();
        assert!(!serde_json::from_slice::<Value>(&wire)
            .unwrap()
            .as_object()
            .unwrap()
            .contains_key("id"));
        assert!(PluginEvent::from_json(&wire).is_ok());
        for _ in 0..MAX_PENDING_REQUESTS {
            s.request("demo.run", "key", Value::Null).unwrap();
        }
        assert_eq!(
            s.request("demo.run", "key", Value::Null),
            Err(PluginError::TooManyPending)
        );
        assert!(s.cancel(1));
        assert!(s.request("demo.run", "key", Value::Null).is_ok());
    }

    #[test]
    fn response_ids_and_oversized_payloads() {
        for id in [json!("peer-id"), json!(-1), Value::Null] {
            let wire = serde_json::to_vec(&json!({"jsonrpc":"2.0", "id":id, "error":{"code":-32600,"message":"invalid request"}})).unwrap();
            assert!(PluginHostResponse::from_json(&wire).is_ok());
            let mut s = session();
            s.approve_by_user();
            assert_eq!(s.receive(&wire), Err(PluginError::UnexpectedResponse));
        }
        let mut s = session();
        s.approve_by_user();
        assert_eq!(
            s.request(
                "demo.run",
                "key",
                json!("x".repeat(MAX_PLUGIN_MESSAGE_BYTES))
            ),
            Err(PluginError::TooLarge)
        );
        assert_eq!(
            s.request("demo.run", "key", Value::Null).unwrap().id,
            PluginRequestId::Number(1)
        );
        assert_eq!(
            s.receive(&vec![b' '; MAX_PLUGIN_MESSAGE_BYTES + 1]),
            Err(PluginError::TooLarge)
        );
        let event = PluginEvent {
            jsonrpc: JsonRpcVersion::V2,
            method: PluginEventKind::KeyUp,
            params: PluginEventParams {
                action: "other.run".into(),
                context: "key".into(),
                device: None,
                payload: Value::Null,
            },
        };
        assert_eq!(s.event(event), Err(PluginError::UnknownAction));
    }

    #[test]
    fn native_community_event_bridge_preserves_fields_and_consent() {
        for name in [
            "keyDown",
            "keyUp",
            "willAppear",
            "willDisappear",
            "didReceiveSettings",
        ] {
            let native = json!({"event":name,"action":"demo.run","context":"key","device":"virtual-device","payload":{"settings":{"value":1}}});
            let event =
                PluginEvent::from_stream_deck_json(&serde_json::to_vec(&native).unwrap()).unwrap();
            assert_eq!(serde_json::to_value(event.method).unwrap(), name);
            assert_eq!(
                serde_json::from_slice::<Value>(&event.to_stream_deck_json().unwrap()).unwrap(),
                native
            );
            let s = session();
            assert_eq!(s.event(event), Err(PluginError::ApprovalRequired));
        }
        assert_eq!(
            PluginEvent::from_stream_deck_json(
                br#"{"event":"unknown","action":"demo.run","context":"key","payload":{}}"#
            ),
            Err(PluginError::InvalidMessage)
        );
    }
}
