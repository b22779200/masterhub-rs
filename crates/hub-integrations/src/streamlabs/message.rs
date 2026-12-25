//! JSON-RPC 2.0. The object a method belongs to is named in `params.resource`.

use crate::session::{Answer, Next, Protocol};
use crate::{IntegrationError, StreamlabsAction};
use serde::Deserialize;
use serde_json::{json, Value};

pub(super) enum Incoming {
    Answer {
        id: Option<u64>,
        answer: Answer,
    },
    /// A task that went on in the background is over.
    PromiseEnded {
        name: String,
        rejected: bool,
    },
    /// Other events. This client asks for none.
    Other,
}

#[derive(Deserialize)]
struct Envelope {
    id: Option<u64>,
    #[serde(default)]
    result: Value,
    error: Option<RpcError>,
}

/// The message is left out on purpose: it can quote names and paths.
#[derive(Deserialize)]
struct RpcError {
    code: i64,
}

pub(super) fn decode(text: &str) -> Result<Incoming, IntegrationError> {
    let Envelope { id, result, error } =
        serde_json::from_str(text).map_err(|_| IntegrationError::MalformedMessage)?;
    if let Some(RpcError { code }) = error {
        let answer = Err(IntegrationError::RpcRejected(code));
        return Ok(Incoming::Answer { id, answer });
    }
    if result["_type"] != "EVENT" {
        return Ok(Incoming::Answer {
            id,
            answer: Ok(result),
        });
    }
    if result["emitter"] != "PROMISE" {
        return Ok(Incoming::Other);
    }
    Ok(Incoming::PromiseEnded {
        name: text_field(&result, "resourceId")?,
        rejected: result["isRejected"].as_bool().unwrap_or(false),
    })
}

fn text_field(value: &Value, name: &str) -> Result<String, IntegrationError> {
    value[name]
        .as_str()
        .map(str::to_string)
        .ok_or(IntegrationError::MalformedMessage)
}

pub(crate) struct Request {
    resource: String,
    method: &'static str,
    args: Value,
}

impl Request {
    fn new(resource: impl Into<String>, method: &'static str, args: Value) -> Self {
        Self {
            resource: resource.into(),
            method,
            args,
        }
    }

    pub(super) fn auth(token: &str) -> Self {
        Self::new("TcpServerService", "auth", json!([token]))
    }
}

pub(crate) enum Change {
    ToggleMute,
    Volume(u8),
}

pub(crate) enum Step {
    Done,
    /// The answer says whether it worked.
    Confirm,
    FindScene(String),
    FindSource(String, Change),
}

pub(crate) struct Rpc;

impl Protocol for Rpc {
    type Action = StreamlabsAction;
    type Request = Request;
    type Step = Step;

    fn start(action: StreamlabsAction) -> (Request, Step) {
        let find_source = |source, change| {
            let request = Request::new("AudioService", "getSources", json!([]));
            (request, Step::FindSource(source, change))
        };
        let streaming = |method| {
            let request = Request::new("StreamingService", method, json!([]));
            (request, Step::Done)
        };
        match action {
            StreamlabsAction::SwitchScene { scene } => (
                Request::new("ScenesService", "getScenes", json!([])),
                Step::FindScene(scene),
            ),
            StreamlabsAction::ToggleStream => streaming("toggleStreaming"),
            StreamlabsAction::ToggleRecord => streaming("toggleRecording"),
            StreamlabsAction::ToggleSourceMute { source } => {
                find_source(source, Change::ToggleMute)
            }
            StreamlabsAction::SetSourceVolume { source, percent } => {
                find_source(source, Change::Volume(percent))
            }
        }
    }

    fn next(step: Step, answer: Answer) -> Result<Next<Self>, IntegrationError> {
        let result = answer?;
        // Starting a stream can take long and may ask the user something first.
        if result["_type"] == "SUBSCRIPTION" && result["emitter"] == "PROMISE" {
            return Ok(Next::Background(text_field(&result, "resourceId")?));
        }
        Ok(match step {
            Step::Done => Next::Done,
            Step::Confirm if result == false => return Err(IntegrationError::Failed),
            Step::Confirm => Next::Done,
            Step::FindScene(name) => {
                let id = text_field(by_name(&result, &name, "scene")?, "id")?;
                let request = Request::new("ScenesService", "makeSceneActive", json!([id]));
                Next::Send(request, Step::Confirm)
            }
            Step::FindSource(name, change) => {
                let source = by_name(&result, &name, "source")?;
                let resource = text_field(source, "resourceId")?;
                let request = match change {
                    Change::ToggleMute => {
                        let muted = source["muted"]
                            .as_bool()
                            .ok_or(IntegrationError::MalformedMessage)?;
                        Request::new(resource, "setMuted", json!([!muted]))
                    }
                    Change::Volume(percent) => {
                        let deflection = f64::from(percent) / 100.0;
                        Request::new(resource, "setDeflection", json!([deflection]))
                    }
                };
                Next::Send(request, Step::Done)
            }
        })
    }

    fn encode(request: Request, id: u64) -> String {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": request.method,
            "params": { "resource": request.resource, "args": request.args },
        })
        .to_string()
    }
}

/// The first one, if several have the same name.
fn by_name<'a>(
    list: &'a Value,
    name: &str,
    what: &'static str,
) -> Result<&'a Value, IntegrationError> {
    list.as_array()
        .ok_or(IntegrationError::MalformedMessage)?
        .iter()
        .find(|item| item["name"] == name)
        .ok_or(IntegrationError::NotFound(what))
}
