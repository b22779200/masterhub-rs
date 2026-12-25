//! Full sessions against an in-memory stand-in for the OBS side. No OBS is needed.

use hub_integrations::{
    ActionId, ActionResult, ConnectionState, IntegrationAction, IntegrationError, IntegrationKind,
    IntegrationPlugin, IntegrationRegistry, KeyModifiers, ObsAction, ObsClient, Secret,
    StreamlabsAction, Visibility, MAX_QUEUED_ACTIONS,
};
use serde_json::{json, Value};

const PASSWORD: &str = "supersecretpassword";
const SALT: &str = "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=";
const CHALLENGE: &str = "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=";
const ANSWER: &str = "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=";

/// Mimics the documented server: one microphone and one scene item.
struct MockObs {
    needs_password: bool,
    identified: bool,
    volume_db: f64,
    item_shown: bool,
    requests: Vec<(String, Value)>,
}

impl MockObs {
    fn new(needs_password: bool) -> Self {
        Self {
            needs_password,
            identified: false,
            volume_db: -10.0,
            item_shown: true,
            requests: vec![],
        }
    }

    fn hello(&self) -> String {
        let mut data = json!({
            "obsStudioVersion": "30.2.2",
            "obsWebSocketVersion": "5.5.2",
            "rpcVersion": 1,
        });
        if self.needs_password {
            data["authentication"] = json!({ "challenge": CHALLENGE, "salt": SALT });
        }
        json!({ "op": 0, "d": data }).to_string()
    }

    /// Returns the reply, or the code the server closes the connection with.
    fn on_message(&mut self, text: &str) -> Result<String, u16> {
        let message: Value = serde_json::from_str(text).unwrap();
        let data = &message["d"];
        match message["op"].as_u64().unwrap() {
            1 if !self.identified => {
                assert_eq!(data["rpcVersion"], 1);
                if self.needs_password && data["authentication"] != ANSWER {
                    return Err(4009);
                }
                self.identified = true;
                Ok(json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } }).to_string())
            }
            6 if self.identified => Ok(self.on_request(data)),
            _ => Err(4007),
        }
    }

    fn on_request(&mut self, data: &Value) -> String {
        let name = data["requestType"].as_str().unwrap();
        let args = &data["requestData"];
        self.requests.push((name.to_string(), args.clone()));
        let mut code = 100;
        let mut reply = Value::Null;
        match name {
            "GetInputVolume" => reply = json!({ "inputVolumeDb": self.volume_db }),
            "SetInputVolume" => self.volume_db = args["inputVolumeDb"].as_f64().unwrap(),
            "GetSceneItemId" => reply = json!({ "sceneItemId": 7 }),
            "GetSceneItemEnabled" => reply = json!({ "sceneItemEnabled": self.item_shown }),
            "SetSceneItemEnabled" => {
                assert_eq!(args["sceneItemId"], 7);
                self.item_shown = args["sceneItemEnabled"].as_bool().unwrap();
            }
            "SetCurrentProgramScene" if args["sceneName"] == "Missing" => code = 600,
            _ => {}
        }
        json!({
            "op": 7,
            "d": {
                "requestType": name,
                "requestId": data["requestId"],
                "requestStatus": {
                    "result": code == 100,
                    "code": code,
                    "comment": "No source was found in C:/secret-place",
                },
                "responseData": reply,
            },
        })
        .to_string()
    }
}

/// Moves messages both ways until neither side has anything to say.
fn pump(client: &mut dyn IntegrationPlugin, server: &mut MockObs) {
    while let Some(message) = client.next_outgoing() {
        match server.on_message(&message) {
            Ok(reply) => client.receive(&reply).unwrap(),
            Err(code) => client.closed(Some(code)),
        }
    }
}

fn connect(client: &mut dyn IntegrationPlugin, server: &mut MockObs) {
    client.opened();
    assert_eq!(client.state(), ConnectionState::Connecting);
    assert_eq!(client.next_outgoing(), None);
    client.receive(&server.hello()).unwrap();
    assert_eq!(client.state(), ConnectionState::Connecting);
    pump(client, server);
}

fn ready() -> (ObsClient, MockObs) {
    let mut client = ObsClient::new(None);
    let mut server = MockObs::new(false);
    connect(&mut client, &mut server);
    assert_eq!(client.state(), ConnectionState::Ready);
    (client, server)
}

fn obs(action: ObsAction) -> IntegrationAction {
    IntegrationAction::Obs(action)
}

fn scene(name: &str) -> IntegrationAction {
    obs(ObsAction::SetProgramScene {
        scene: name.to_string(),
    })
}

fn volume_step(delta_db: f64) -> IntegrationAction {
    obs(ObsAction::AdjustInputVolume {
        input: "Mic".to_string(),
        delta_db,
    })
}

fn results(client: &mut ObsClient) -> Vec<ActionResult> {
    std::iter::from_fn(|| client.next_result()).collect()
}

#[test]
fn handshake_with_and_without_a_password() {
    let mut client = ObsClient::new(Some(Secret::new(PASSWORD)));
    for needs_password in [true, false] {
        let mut server = MockObs::new(needs_password);
        connect(&mut client, &mut server);
        assert_eq!(client.state(), ConnectionState::Ready);
        client.closed(None);
        assert_eq!(client.state(), ConnectionState::Disconnected);
    }
}

#[test]
fn a_wrong_or_missing_password_stays_visible_until_it_is_changed() {
    let mut client = ObsClient::new(Some(Secret::new("wrong")));
    connect(&mut client, &mut MockObs::new(true));
    assert_eq!(client.state(), ConnectionState::AuthFailed);

    client.set_password(None);
    assert_eq!(client.state(), ConnectionState::Disconnected);
    client.opened();
    let hello = MockObs::new(true).hello();
    assert_eq!(client.receive(&hello), Err(IntegrationError::AuthFailed));
    assert_eq!(client.next_outgoing(), None);
    client.closed(None);
    assert_eq!(client.state(), ConnectionState::AuthFailed);

    client.set_password(Some(Secret::new(PASSWORD)));
    connect(&mut client, &mut MockObs::new(true));
    assert_eq!(client.state(), ConnectionState::Ready);
}

#[test]
fn every_simple_action_sends_the_documented_request() {
    let input = || "Mic".to_string();
    let named = json!({ "inputName": "Mic" });
    let cases = [
        (
            ObsAction::SetProgramScene {
                scene: "Live".to_string(),
            },
            "SetCurrentProgramScene",
            json!({ "sceneName": "Live" }),
        ),
        (
            ObsAction::SetPreviewScene {
                scene: "Live".to_string(),
            },
            "SetCurrentPreviewScene",
            json!({ "sceneName": "Live" }),
        ),
        (
            ObsAction::TriggerTransition,
            "TriggerStudioModeTransition",
            Value::Null,
        ),
        (ObsAction::StartStream, "StartStream", Value::Null),
        (ObsAction::StopStream, "StopStream", Value::Null),
        (ObsAction::ToggleStream, "ToggleStream", Value::Null),
        (ObsAction::StartRecord, "StartRecord", Value::Null),
        (ObsAction::StopRecord, "StopRecord", Value::Null),
        (ObsAction::ToggleRecord, "ToggleRecord", Value::Null),
        (ObsAction::PauseRecord, "PauseRecord", Value::Null),
        (ObsAction::ResumeRecord, "ResumeRecord", Value::Null),
        (
            ObsAction::ToggleRecordPause,
            "ToggleRecordPause",
            Value::Null,
        ),
        (
            ObsAction::StartReplayBuffer,
            "StartReplayBuffer",
            Value::Null,
        ),
        (ObsAction::StopReplayBuffer, "StopReplayBuffer", Value::Null),
        (
            ObsAction::ToggleReplayBuffer,
            "ToggleReplayBuffer",
            Value::Null,
        ),
        (ObsAction::SaveReplayBuffer, "SaveReplayBuffer", Value::Null),
        (ObsAction::StartVirtualCam, "StartVirtualCam", Value::Null),
        (ObsAction::StopVirtualCam, "StopVirtualCam", Value::Null),
        (ObsAction::ToggleVirtualCam, "ToggleVirtualCam", Value::Null),
        (
            ObsAction::ToggleInputMute { input: input() },
            "ToggleInputMute",
            named,
        ),
        (
            ObsAction::SetInputMute {
                input: input(),
                muted: true,
            },
            "SetInputMute",
            json!({ "inputName": "Mic", "inputMuted": true }),
        ),
        (
            ObsAction::SetInputVolume {
                input: input(),
                db: -6.5,
            },
            "SetInputVolume",
            json!({ "inputName": "Mic", "inputVolumeDb": -6.5 }),
        ),
        (
            ObsAction::TriggerHotkeyByName {
                name: "OBSBasic.StartStreaming".to_string(),
            },
            "TriggerHotkeyByName",
            json!({ "hotkeyName": "OBSBasic.StartStreaming" }),
        ),
        (
            ObsAction::TriggerHotkeyByKeys {
                key_id: "OBS_KEY_F13".to_string(),
                modifiers: KeyModifiers {
                    control: true,
                    ..KeyModifiers::default()
                },
            },
            "TriggerHotkeyByKeySequence",
            json!({
                "keyId": "OBS_KEY_F13",
                "keyModifiers": {
                    "shift": false, "control": true, "alt": false, "command": false,
                },
            }),
        ),
    ];
    let (mut client, mut server) = ready();
    for (action, name, data) in cases {
        let id = client.execute(&obs(action)).unwrap();
        pump(&mut client, &mut server);
        assert_eq!(server.requests, [(name.to_string(), data)]);
        assert_eq!(results(&mut client), [ActionResult { id, result: Ok(()) }]);
        server.requests.clear();
    }
}

#[test]
fn requests_without_data_leave_the_field_out() {
    let (mut client, _) = ready();
    client.execute(&obs(ObsAction::StartStream)).unwrap();
    let sent: Value = serde_json::from_str(&client.next_outgoing().unwrap()).unwrap();
    assert_eq!(sent["op"], 6);
    assert!(sent["d"].get("requestData").is_none());
}

#[test]
fn quick_knob_steps_all_count_and_stop_at_the_limits() {
    let (mut client, mut server) = ready();
    for _ in 0..5 {
        client.execute(&volume_step(1.0)).unwrap();
    }
    assert_eq!(client.diagnostics().pending_actions, 5);
    pump(&mut client, &mut server);
    assert_eq!(server.volume_db, -5.0);
    assert_eq!(client.diagnostics().pending_actions, 0);

    for (start, step, expected) in [
        (-1.0, 3.0, 0.0),
        (10.0, 3.0, 10.0),
        (10.0, -3.0, 7.0),
        (-99.0, -3.0, -100.0),
    ] {
        server.volume_db = start;
        client.execute(&volume_step(step)).unwrap();
        pump(&mut client, &mut server);
        assert_eq!(server.volume_db, expected);
    }
}

#[test]
fn scene_items_are_shown_hidden_and_toggled_by_name() {
    let (mut client, mut server) = ready();
    let mut set = |visibility| {
        let action = obs(ObsAction::SetSceneItemVisibility {
            scene: "Live".to_string(),
            source: "Camera".to_string(),
            visibility,
        });
        // Two in a row: a second toggle has to see the effect of the first.
        client.execute(&action).unwrap();
        client.execute(&action).unwrap();
        pump(&mut client, &mut server);
        server.item_shown
    };
    assert!(!set(Visibility::Hide));
    assert!(!set(Visibility::Toggle));
    assert!(set(Visibility::Show));
    assert_eq!(
        server.requests[0],
        (
            "GetSceneItemId".to_string(),
            json!({ "sceneName": "Live", "sourceName": "Camera" })
        )
    );
}

#[test]
fn a_refused_action_reports_its_code_and_the_next_one_still_runs() {
    let (mut client, mut server) = ready();
    let missing = client.execute(&scene("Missing")).unwrap();
    let live = client.execute(&scene("Live")).unwrap();
    pump(&mut client, &mut server);
    let result = |id, result| ActionResult { id, result };
    assert_eq!(
        results(&mut client),
        [
            result(missing, Err(IntegrationError::Rejected(600))),
            result(live, Ok(())),
        ]
    );
}

#[test]
fn losing_the_connection_ends_every_waiting_action() {
    let (mut client, _) = ready();
    let ids: Vec<ActionId> = (0..3)
        .map(|_| client.execute(&scene("Live")).unwrap())
        .collect();
    client.closed(Some(1006));
    let lost: Vec<_> = results(&mut client)
        .into_iter()
        .map(|r| (r.id, r.result))
        .collect();
    let expected: Vec<_> = ids
        .into_iter()
        .map(|id| (id, Err(IntegrationError::ConnectionLost)))
        .collect();
    assert_eq!(lost, expected);
    // Nothing of the old connection may be sent before the new handshake.
    client.opened();
    assert_eq!(client.next_outgoing(), None);
    assert_eq!(
        client.execute(&scene("Live")),
        Err(IntegrationError::NotReady(ConnectionState::Connecting))
    );
}

#[test]
fn the_queue_is_bounded() {
    let (mut client, _) = ready();
    for _ in 0..=MAX_QUEUED_ACTIONS {
        client.execute(&scene("Live")).unwrap();
    }
    assert_eq!(
        client.execute(&scene("Live")),
        Err(IntegrationError::QueueFull)
    );
}

#[test]
fn bad_messages_are_errors_and_events_are_ignored() {
    use IntegrationError::{MalformedMessage, UnexpectedMessage, UnsupportedVersion};
    let hello = MockObs::new(false).hello();
    let identified = r#"{"op":2,"d":{"negotiatedRpcVersion":1}}"#;
    let response = r#"{"op":7,"d":{"requestType":"StartStream","requestId":"999",
        "requestStatus":{"result":true,"code":100}}}"#;

    let mut client = ObsClient::new(None);
    assert_eq!(client.receive(&hello), Err(UnexpectedMessage));
    client.opened();
    for bad in ["", "[]", "{}", r#"{"op":-1}"#, r#"{"op":0,"d":{}}"#] {
        assert_eq!(client.receive(bad), Err(MalformedMessage), "{bad}");
    }
    assert_eq!(client.receive(identified), Err(UnexpectedMessage));
    assert_eq!(
        client.receive(r#"{"op":0,"d":{"rpcVersion":0}}"#),
        Err(UnsupportedVersion)
    );

    let (mut client, mut server) = ready();
    assert_eq!(client.receive(&hello), Err(UnexpectedMessage));
    assert_eq!(client.receive(response), Err(UnexpectedMessage));
    client.execute(&scene("Live")).unwrap();
    assert_eq!(client.receive(response), Err(UnexpectedMessage));
    assert_eq!(client.receive(r#"{"op":5,"d":{"eventType":"X"}}"#), Ok(()));
    pump(&mut client, &mut server);
    assert_eq!(results(&mut client).len(), 1);
}

#[test]
fn a_response_without_the_needed_value_fails_only_that_action() {
    let (mut client, mut server) = ready();
    client.execute(&volume_step(1.0)).unwrap();
    client.execute(&scene("Live")).unwrap();
    let sent: Value = serde_json::from_str(&client.next_outgoing().unwrap()).unwrap();
    let reply = json!({ "op": 7, "d": {
        "requestType": "GetInputVolume",
        "requestId": sent["d"]["requestId"],
        "requestStatus": { "result": true, "code": 100 },
    }});
    client.receive(&reply.to_string()).unwrap();
    pump(&mut client, &mut server);
    let outcomes: Vec<_> = results(&mut client).into_iter().map(|r| r.result).collect();
    assert_eq!(outcomes, [Err(IntegrationError::MalformedMessage), Ok(())]);
}

#[test]
fn diagnostics_and_debug_output_hold_nothing_private() {
    let mut client = ObsClient::new(Some(Secret::new(PASSWORD)));
    client.opened();
    client.receive(&MockObs::new(true).hello()).unwrap();
    let waiting = format!("{client:?} {:?}", Secret::new(PASSWORD));

    let mut server = MockObs::new(true);
    connect(&mut client, &mut server);
    client.execute(&scene("Missing")).unwrap();
    pump(&mut client, &mut server);
    let result = client.next_result();
    let after = serde_json::to_string(&client.diagnostics()).unwrap();
    let all = format!("{waiting} {client:?} {after} {result:?}");
    assert!(all.contains("code 600"));
    for private in [PASSWORD, ANSWER, SALT, "Missing", "secret-place"] {
        assert!(!all.contains(private), "{all}");
    }
}

#[test]
fn the_registry_routes_actions_and_keeps_one_plugin_per_service() {
    let mut registry = IntegrationRegistry::new();
    let live = scene("Live");
    assert_eq!(
        registry.execute(&live),
        Err(IntegrationError::NotRegistered(IntegrationKind::Obs))
    );
    assert!(registry.register(Box::new(ObsClient::new(None))).is_none());
    assert!(registry.register(Box::new(ObsClient::new(None))).is_some());

    let mut server = MockObs::new(false);
    connect(registry.get_mut(IntegrationKind::Obs).unwrap(), &mut server);
    registry.execute(&live).unwrap();
    pump(registry.get_mut(IntegrationKind::Obs).unwrap(), &mut server);
    assert_eq!(server.requests.len(), 1);

    assert_eq!(
        registry.execute(&scene(" ")),
        Err(IntegrationError::MissingField("scene"))
    );
    let other = IntegrationAction::Streamlabs(StreamlabsAction::ToggleStream);
    assert_eq!(
        registry.execute(&other),
        Err(IntegrationError::NotRegistered(IntegrationKind::Streamlabs))
    );
    let mut client = ObsClient::new(None);
    assert_eq!(
        client.execute(&other),
        Err(IntegrationError::WrongService(IntegrationKind::Obs))
    );
    let states: Vec<_> = registry.diagnostics().iter().map(|d| d.state).collect();
    assert_eq!(states, [ConnectionState::Ready]);
    assert!(registry.unregister(IntegrationKind::Obs).is_some());
    assert!(registry.diagnostics().is_empty());
}
