//! Full sessions against an in-memory stand-in for Streamlabs Desktop. No Streamlabs is
//! needed.

use hub_integrations::{
    encode_streamlabs_line, ActionId, ActionResult, ConnectionState, IntegrationAction,
    IntegrationError, IntegrationPlugin, Secret, StreamlabsAction, StreamlabsClient,
    StreamlabsLineDecoder, MAX_QUEUED_ACTIONS,
};
use serde_json::{json, Value};

const TOKEN: &str = "example-token";
const MIC: &str = r#"AudioSource["mic_1"]"#;

/// Streamlabs as described in its documentation, as far as these tests need it.
#[derive(Default)]
struct MockStreamlabs {
    lines: StreamlabsLineDecoder,
    scene: String,
    muted: bool,
    deflection: f64,
    streaming: bool,
    recording: bool,
    refuse_scene: bool,
    requests: Vec<(String, String, Value)>,
}

impl MockStreamlabs {
    fn on_bytes(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.lines.push(bytes);
        let mut out = Vec::new();
        while let Some(line) = self.lines.next_line().unwrap() {
            let answer = self.on_request(&serde_json::from_str(&line).unwrap());
            out.extend(encode_streamlabs_line(&answer.to_string()).unwrap());
        }
        out
    }

    fn on_request(&mut self, request: &Value) -> Value {
        assert_eq!(request["jsonrpc"], "2.0");
        let resource = request["params"]["resource"].as_str().unwrap();
        let method = request["method"].as_str().unwrap();
        let args = request["params"]["args"].clone();
        let result = match (resource, method) {
            ("TcpServerService", "auth") => json!(args[0] == TOKEN),
            ("ScenesService", "getScenes") => json!([
                { "_type": "HELPER", "resourceId": "Scene[\"a\"]", "id": "a", "name": "Live" },
                { "_type": "HELPER", "resourceId": "Scene[\"b\"]", "id": "b", "name": "休息" },
            ]),
            ("ScenesService", "makeSceneActive") => {
                self.scene = args[0].as_str().unwrap().to_string();
                json!(!self.refuse_scene)
            }
            ("AudioService", "getSources") => json!([
                { "_type": "HELPER", "resourceId": "AudioSource[\"desk_1\"]", "name": "Desktop",
                  "sourceId": "desk_1", "muted": false },
                { "_type": "HELPER", "resourceId": MIC, "name": "Mic",
                  "sourceId": "mic_1", "muted": self.muted },
            ]),
            (MIC, "setMuted") => {
                self.muted = args[0].as_bool().unwrap();
                Value::Null
            }
            (MIC, "setDeflection") => {
                self.deflection = args[0].as_f64().unwrap();
                Value::Null
            }
            ("StreamingService", "toggleStreaming") => {
                self.streaming = !self.streaming;
                json!({ "_type": "SUBSCRIPTION", "resourceId": "p1", "emitter": "PROMISE" })
            }
            ("StreamingService", "toggleRecording") => {
                self.recording = !self.recording;
                Value::Null
            }
            other => panic!("unknown request {other:?}"),
        };
        self.requests
            .push((resource.to_string(), method.to_string(), args));
        json!({ "jsonrpc": "2.0", "id": request["id"], "result": result })
    }
}

fn promise(rejected: bool) -> String {
    let event = json!({
        "_type": "EVENT", "emitter": "PROMISE", "resourceId": "p1", "data": {},
        "isRejected": rejected,
    });
    json!({ "jsonrpc": "2.0", "result": event }).to_string()
}

/// Moves bytes both ways, in small pieces, until neither side has anything to say.
fn pump(
    client: &mut StreamlabsClient,
    server: &mut MockStreamlabs,
) -> Result<(), IntegrationError> {
    let mut lines = StreamlabsLineDecoder::new();
    while let Some(message) = client.next_outgoing() {
        let answer = server.on_bytes(&encode_streamlabs_line(&message).unwrap());
        for piece in answer.chunks(7) {
            lines.push(piece);
            while let Some(line) = lines.next_line().unwrap() {
                client.receive(&line)?;
            }
        }
    }
    Ok(())
}

fn connected() -> (StreamlabsClient, MockStreamlabs) {
    let mut client = StreamlabsClient::new(None);
    client.opened();
    assert_eq!(client.state(), ConnectionState::Ready);
    (client, MockStreamlabs::default())
}

fn action(action: StreamlabsAction) -> IntegrationAction {
    IntegrationAction::Streamlabs(action)
}

fn run(
    client: &mut StreamlabsClient,
    server: &mut MockStreamlabs,
    what: StreamlabsAction,
) -> Result<(), IntegrationError> {
    let id = client.execute(&action(what))?;
    pump(client, server).unwrap();
    let result = client.next_result().expect("a result");
    assert_eq!(result.id, id);
    result.result
}

fn scene(name: &str) -> StreamlabsAction {
    StreamlabsAction::SwitchScene {
        scene: name.to_string(),
    }
}

fn mute(source: &str) -> StreamlabsAction {
    StreamlabsAction::ToggleSourceMute {
        source: source.to_string(),
    }
}

#[test]
fn every_action_changes_what_it_says() {
    let (mut client, mut server) = connected();
    assert_eq!(run(&mut client, &mut server, scene("休息")), Ok(()));
    assert_eq!(server.scene, "b");
    for expected in [true, false] {
        assert_eq!(run(&mut client, &mut server, mute("Mic")), Ok(()));
        assert_eq!(server.muted, expected);
    }
    let volume = StreamlabsAction::SetSourceVolume {
        source: "Mic".to_string(),
        percent: 35,
    };
    assert_eq!(run(&mut client, &mut server, volume), Ok(()));
    assert_eq!(server.deflection, 0.35);
    let record = StreamlabsAction::ToggleRecord;
    assert_eq!(run(&mut client, &mut server, record), Ok(()));
    assert!(server.recording);
}

#[test]
fn a_starting_stream_does_not_hold_up_the_microphone() {
    for (rejected, outcome) in [(false, Ok(())), (true, Err(IntegrationError::Failed))] {
        let (mut client, mut server) = connected();
        let stream = client
            .execute(&action(StreamlabsAction::ToggleStream))
            .unwrap();
        pump(&mut client, &mut server).unwrap();
        assert!(server.streaming);
        assert_eq!(client.next_result(), None);
        assert_eq!(run(&mut client, &mut server, mute("Mic")), Ok(()));
        assert_eq!(client.diagnostics().pending_actions, 1);
        client.receive(&promise(rejected)).unwrap();
        let expected = ActionResult {
            id: stream,
            result: outcome,
        };
        assert_eq!(client.next_result(), Some(expected));
        assert_eq!(client.diagnostics().pending_actions, 0);
        // Told once. A second event of the same name belongs to nothing.
        client.receive(&promise(rejected)).unwrap();
        assert_eq!(client.next_result(), None);
    }
}

#[test]
fn missing_names_and_refusals_are_reported() {
    let (mut client, mut server) = connected();
    assert_eq!(
        run(&mut client, &mut server, scene("Gone")),
        Err(IntegrationError::NotFound("scene"))
    );
    assert_eq!(
        run(&mut client, &mut server, mute("Gone")),
        Err(IntegrationError::NotFound("source"))
    );
    server.refuse_scene = true;
    assert_eq!(
        run(&mut client, &mut server, scene("Live")),
        Err(IntegrationError::Failed)
    );
    client
        .execute(&action(StreamlabsAction::ToggleRecord))
        .unwrap();
    client.next_outgoing().unwrap();
    let error = json!({ "jsonrpc": "2.0", "id": null,
        "error": { "code": -32600, "message": "private-text" } });
    client.receive(&error.to_string()).unwrap();
    let result = client.next_result().unwrap().result;
    assert_eq!(result, Err(IntegrationError::RpcRejected(-32600)));
    assert_eq!(client.state(), ConnectionState::Ready);
}

#[test]
fn a_token_goes_first_and_a_refused_one_needs_the_user() {
    let mut client = StreamlabsClient::new(Some(Secret::new("old-token")));
    let mut server = MockStreamlabs::default();
    client.opened();
    assert_eq!(client.state(), ConnectionState::Connecting);
    let record = action(StreamlabsAction::ToggleRecord);
    assert_eq!(
        client.execute(&record),
        Err(IntegrationError::NotReady(ConnectionState::Connecting))
    );
    assert!(!format!("{client:?}").contains("old-token"));
    let refused = pump(&mut client, &mut server);
    assert_eq!(refused, Err(IntegrationError::AuthFailed));
    client.closed(None);
    assert_eq!(client.state(), ConnectionState::AuthFailed);
    client.set_token(Some(Secret::new(TOKEN)));
    client.opened();
    pump(&mut client, &mut server).unwrap();
    assert_eq!(client.state(), ConnectionState::Ready);
    let auth = ("TcpServerService".to_string(), "auth".to_string());
    assert!(server
        .requests
        .iter()
        .all(|(resource, method, _)| (resource, method) == (&auth.0, &auth.1)));
}

#[test]
fn a_lost_connection_ends_every_action_once() {
    let (mut client, mut server) = connected();
    client
        .execute(&action(StreamlabsAction::ToggleStream))
        .unwrap();
    pump(&mut client, &mut server).unwrap();
    client.execute(&action(mute("Mic"))).unwrap();
    client.execute(&action(scene("Live"))).unwrap();
    client.closed(None);
    let lost: Vec<_> = std::iter::from_fn(|| client.next_result()).collect();
    assert_eq!(lost.len(), 3);
    assert!(lost
        .iter()
        .all(|lost| lost.result == Err(IntegrationError::ConnectionLost)));
    assert_eq!(client.next_outgoing(), None);
    // The late end of the old stream does not reach the new connection.
    client.opened();
    client.receive(&promise(false)).unwrap();
    assert_eq!(client.next_result(), None);
}

#[test]
fn the_queue_has_a_limit_that_counts_background_work() {
    let (mut client, mut server) = connected();
    let stream = action(StreamlabsAction::ToggleStream);
    client.execute(&stream).unwrap();
    pump(&mut client, &mut server).unwrap();
    let accepted = (0..MAX_QUEUED_ACTIONS * 2)
        .map_while(|_| client.execute(&stream).ok())
        .collect::<Vec<ActionId>>();
    assert_eq!(accepted.len(), MAX_QUEUED_ACTIONS);
    assert_eq!(client.execute(&stream), Err(IntegrationError::QueueFull));
}

#[test]
fn unreadable_and_unexpected_messages_are_errors_without_their_text() {
    for (message, error) in [
        ("private {", IntegrationError::MalformedMessage),
        (
            r#"{"jsonrpc":"2.0","id":99,"result":"private"}"#,
            IntegrationError::UnexpectedMessage,
        ),
    ] {
        let (mut client, _) = connected();
        assert_eq!(client.receive(message), Err(error));
        assert!(!format!("{client:?}").contains("private"));
    }
    let (mut client, _) = connected();
    let event =
        r#"{"jsonrpc":"2.0","result":{"_type":"EVENT","emitter":"STREAM","resourceId":"x"}}"#;
    assert_eq!(client.receive(event), Ok(()));
}
