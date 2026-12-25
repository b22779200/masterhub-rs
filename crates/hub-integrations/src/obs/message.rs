//! JSON messages of the protocol: `{"op": number, "d": object}`.

use crate::IntegrationError;
use serde::Deserialize;
use serde_json::{json, Value};

/// The only version of the 5.x protocol so far.
pub const OBS_RPC_VERSION: u32 = 1;

const OP_HELLO: u64 = 0;
const OP_IDENTIFY: u64 = 1;
const OP_IDENTIFIED: u64 = 2;
const OP_REQUEST: u64 = 6;
const OP_REQUEST_RESPONSE: u64 = 7;

#[derive(Deserialize)]
struct Envelope {
    op: u64,
    #[serde(default)]
    d: Value,
}

pub(super) enum Incoming {
    Hello(Hello),
    Identified,
    Response(Response),
    /// Events and batch responses. This client asks for neither.
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Hello {
    pub rpc_version: u32,
    pub authentication: Option<Challenge>,
}

#[derive(Deserialize)]
pub(super) struct Challenge {
    pub challenge: String,
    pub salt: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Response {
    pub request_id: String,
    pub request_status: RequestStatus,
    #[serde(default)]
    pub response_data: Value,
}

/// The server's `comment` is left out on purpose: it can quote names and paths.
#[derive(Deserialize)]
pub(super) struct RequestStatus {
    pub result: bool,
    pub code: u16,
}

pub(super) fn decode(text: &str) -> Result<Incoming, IntegrationError> {
    let parse = || -> Result<Incoming, serde_json::Error> {
        let Envelope { op, d } = serde_json::from_str(text)?;
        Ok(match op {
            OP_HELLO => Incoming::Hello(serde_json::from_value(d)?),
            OP_IDENTIFIED => Incoming::Identified,
            OP_REQUEST_RESPONSE => Incoming::Response(serde_json::from_value(d)?),
            _ => Incoming::Other,
        })
    };
    parse().map_err(|_| IntegrationError::MalformedMessage)
}

pub(super) fn identify(authentication: Option<String>) -> String {
    // 0 subscribes to no events.
    let mut data = json!({ "rpcVersion": OBS_RPC_VERSION, "eventSubscriptions": 0 });
    if let Some(authentication) = authentication {
        data["authentication"] = authentication.into();
    }
    json!({ "op": OP_IDENTIFY, "d": data }).to_string()
}

pub(super) struct Request {
    pub name: &'static str,
    /// `Null` when the request takes no data.
    pub data: Value,
}

impl Request {
    pub(super) fn new(name: &'static str, data: Value) -> Self {
        Self { name, data }
    }

    pub(super) fn encode(self, id: &str) -> String {
        let mut data = json!({ "requestType": self.name, "requestId": id });
        if !self.data.is_null() {
            data["requestData"] = self.data;
        }
        json!({ "op": OP_REQUEST, "d": data }).to_string()
    }
}
