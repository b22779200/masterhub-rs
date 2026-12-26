//! Stand-in for the OBS side, shared by the tests with and without a socket.

use serde_json::{json, Value};

pub const PASSWORD: &str = "supersecretpassword";
pub const SALT: &str = "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=";
const CHALLENGE: &str = "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=";
pub const ANSWER: &str = "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=";

/// Mimics the documented server: one microphone and one scene item.
pub struct MockObs {
    needs_password: bool,
    /// `false` refuses even the right password.
    pub password_is_accepted: bool,
    identified: bool,
    pub volume_db: f64,
    pub item_shown: bool,
    pub requests: Vec<(String, Value)>,
}

impl MockObs {
    pub fn new(needs_password: bool) -> Self {
        Self {
            needs_password,
            password_is_accepted: true,
            identified: false,
            volume_db: -10.0,
            item_shown: true,
            requests: vec![],
        }
    }

    pub fn hello(&self) -> String {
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
    pub fn on_message(&mut self, text: &str) -> Result<String, u16> {
        let message: Value = serde_json::from_str(text).unwrap();
        let data = &message["d"];
        match message["op"].as_u64().unwrap() {
            1 if !self.identified => {
                assert_eq!(data["rpcVersion"], 1);
                let is_right = self.password_is_accepted && data["authentication"] == ANSWER;
                if self.needs_password && !is_right {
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
            // From the bottom of the list to its top, as OBS does.
            "GetSceneList" => {
                reply = json!({ "currentProgramSceneName": "Game", "scenes": [
                    { "sceneIndex": 0, "sceneName": "Break" },
                    { "sceneIndex": 1, "sceneName": "Game" },
                ] })
            }
            "GetInputList" => {
                reply = json!({ "inputs": [
                    { "inputName": "Mic", "inputKind": "wasapi_input_capture" },
                    { "inputName": "Logo", "inputKind": "image_source" },
                    { "inputName": "Music", "inputKind": "ffmpeg_source" },
                ] })
            }
            "GetInputMute" if args["inputName"] == "Logo" => code = 604,
            "GetInputMute" => reply = json!({ "inputMuted": false }),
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
