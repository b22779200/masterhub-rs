use super::client::{ObsClient, CLOSE_AUTHENTICATION_FAILED, CLOSE_UNSUPPORTED_RPC_VERSION};
use super::endpoint::ObsEndpoint;
use super::message::Request;
use crate::ws::{Event, WebSocket, CLOSE_NORMAL, CLOSE_PROTOCOL_ERROR};
use crate::{
    ActionId, ActionResult, ConnectionError, ConnectionState, Diagnostics, IntegrationAction,
    IntegrationError, IntegrationPlugin, Secret, SecretKey, SecretStore, SecretStoreError,
};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fmt;
use std::time::{Duration, Instant};

/// How long OBS may take to answer our goodbye.
const GOODBYE_TIME: Duration = Duration::from_millis(500);

/// Keeps a flood of messages from holding the caller in one [`ObsWebSocketRunner::poll`].
const MAX_MESSAGES_PER_POLL: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObsTimeouts {
    /// For the whole way from the first packet to a confirmed password.
    pub connect: Duration,
    /// For each answer after that.
    pub reply: Duration,
}

impl Default for ObsTimeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(5),
            reply: Duration::from_secs(5),
        }
    }
}

/// Names the way the user has given them in OBS.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObsNames {
    pub scenes: Vec<String>,
    pub sounds: Vec<String>,
}

/// How far [`ObsWebSocketRunner::search`] has come.
#[derive(Default)]
pub struct ObsNamesSearch {
    scenes: Option<Vec<String>>,
    inputs: Option<VecDeque<String>>,
    sounds: Vec<String>,
}

/// Connects an [`ObsClient`] to a running OBS.
///
/// It has no thread of its own. The caller either uses [`run`](Self::run) and waits, or
/// [`execute`](Self::execute) and then [`poll`](Self::poll) now and then, which also answers
/// the pings of OBS. After an error the connection is closed; [`connect`](Self::connect)
/// opens a new one. Do not do that by itself while the state is
/// [`ConnectionState::AuthFailed`], because only a new password helps then.
pub struct ObsWebSocketRunner {
    endpoint: ObsEndpoint,
    timeouts: ObsTimeouts,
    client: ObsClient,
    socket: Option<WebSocket>,
    results: VecDeque<ActionResult>,
    /// The request OBS has to answer next, and since when.
    waiting: Option<(String, Instant)>,
    last_error: Option<ConnectionError>,
}

impl ObsWebSocketRunner {
    pub fn new(endpoint: ObsEndpoint, password: Option<Secret>) -> Self {
        Self {
            endpoint,
            timeouts: ObsTimeouts::default(),
            client: ObsClient::new(password),
            socket: None,
            results: VecDeque::new(),
            waiting: None,
            last_error: None,
        }
    }

    pub fn with_timeouts(mut self, timeouts: ObsTimeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// Takes effect on the next connection.
    pub fn set_password(&mut self, password: Option<Secret>) {
        self.client.set_password(password);
    }

    /// Takes the OBS password from the store, or none if there is none.
    pub fn load_password(&mut self, store: &dyn SecretStore) -> Result<(), SecretStoreError> {
        self.set_password(store.read(SecretKey::ObsPassword)?);
        Ok(())
    }

    pub fn state(&self) -> ConnectionState {
        self.client.state()
    }

    /// Safe to log or attach to a bug report.
    pub fn diagnostics(&self) -> Diagnostics {
        let mut diagnostics = self.client.diagnostics();
        if let Some(error) = &self.last_error {
            diagnostics.last_error = Some(error.to_string());
        }
        diagnostics
    }

    /// Opens a new connection and returns once OBS is ready for actions.
    pub fn connect(&mut self) -> Result<(), ConnectionError> {
        self.disconnect();
        self.last_error = None;
        let deadline = Instant::now() + self.timeouts.connect;
        match self.open_socket(deadline) {
            Ok(socket) => self.socket = Some(socket),
            Err(error) => {
                self.last_error = Some(error.clone());
                return Err(error);
            }
        }
        self.client.opened();
        while self.state() != ConnectionState::Ready {
            let is_silent = !self.step(deadline)?;
            // The time also limits a server that keeps talking but never gets to the point.
            let is_late = is_silent || Instant::now() >= deadline;
            if is_late && self.state() != ConnectionState::Ready {
                return Err(self.give_up(ConnectionError::TimedOut));
            }
        }
        Ok(())
    }

    /// Every unfinished action is reported as lost.
    pub fn disconnect(&mut self) {
        self.drop_connection(CLOSE_NORMAL);
    }

    /// Sends an action, or lines it up behind the ones before it. Its outcome comes later from
    /// [`next_result`](Self::next_result), also when the connection breaks right here.
    pub fn execute(&mut self, action: &IntegrationAction) -> Result<ActionId, IntegrationError> {
        let id = self.client.execute(action)?;
        self.note_waiting();
        // A failure is recorded and ends the action, so the caller hears of it once.
        let _ = self.flush();
        Ok(id)
    }

    /// Handles what has arrived, and waits up to `wait` if that is nothing yet.
    ///
    /// Notices here that OBS stopped answering, so call it at least about once a second.
    pub fn poll(&mut self, wait: Duration) -> Result<(), ConnectionError> {
        let started = Instant::now();
        let mut deadline = started + wait;
        for _ in 0..MAX_MESSAGES_PER_POLL {
            if !self.step(deadline)? {
                break;
            }
            deadline = started;
        }
        match &self.waiting {
            Some((_, since)) if since.elapsed() >= self.timeouts.reply => {
                Err(self.give_up(ConnectionError::TimedOut))
            }
            _ => Ok(()),
        }
    }

    /// Outcomes of actions started with [`execute`](Self::execute), in order.
    pub fn next_result(&mut self) -> Option<ActionResult> {
        self.collect_results();
        self.results.pop_front()
    }

    /// Runs one action and waits for its outcome.
    pub fn run(&mut self, action: &IntegrationAction) -> Result<(), ConnectionError> {
        let id = self.execute(action)?;
        loop {
            if let Some(result) = self.take_result(id) {
                return Ok(result?);
            }
            if let Err(error) = self.poll(self.timeouts.reply) {
                // Already told by the error.
                self.take_result(id);
                return Err(error);
            }
        }
    }

    /// What the user can choose from: the scenes, and the sources that have sound.
    pub fn names(&mut self) -> Result<ObsNames, ConnectionError> {
        let mut search = ObsNamesSearch::default();
        loop {
            if let Some(names) = self.search(&mut search)? {
                return Ok(names);
            }
        }
    }

    /// Asks the next question for [`names`](Self::names), so that actions can go in between.
    /// Returns the names after the last one.
    pub fn search(
        &mut self,
        search: &mut ObsNamesSearch,
    ) -> Result<Option<ObsNames>, ConnectionError> {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let Some(scenes) = &mut search.scenes else {
            let list = self.ask("GetSceneList", Value::Null)?;
            let mut scenes: Vec<_> = (list["scenes"].as_array().into_iter().flatten())
                .filter_map(|one| Some((one["sceneIndex"].as_u64(), text(&one["sceneName"])?)))
                .collect();
            // OBS counts from the bottom of its list.
            scenes.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
            search.scenes = Some(scenes.into_iter().map(|(_, name)| name).collect());
            return Ok(None);
        };
        let Some(inputs) = &mut search.inputs else {
            let list = self.ask("GetInputList", Value::Null)?;
            let inputs = list["inputs"].as_array().into_iter().flatten();
            search.inputs = Some(inputs.filter_map(|one| text(&one["inputName"])).collect());
            return Ok(None);
        };
        if let Some(name) = inputs.pop_front() {
            // OBS refuses this for a source without sound.
            match self.ask("GetInputMute", json!({ "inputName": name })) {
                Ok(_) => search.sounds.push(name),
                Err(ConnectionError::Service(IntegrationError::Rejected(_))) => {}
                Err(error) => return Err(error),
            }
            return Ok(None);
        }
        Ok(Some(ObsNames {
            scenes: std::mem::take(scenes),
            sounds: std::mem::take(&mut search.sounds),
        }))
    }

    fn ask(&mut self, name: &'static str, data: Value) -> Result<Value, ConnectionError> {
        let id = self.client.ask(Request::new(name, data))?;
        self.note_waiting();
        let _ = self.flush();
        loop {
            if let Some(answer) = self.client.take_answer(id) {
                return Ok(answer?);
            }
            if let Err(error) = self.poll(self.timeouts.reply) {
                self.client.take_answer(id);
                return Err(error);
            }
        }
    }

    /// Starts the clock when a new request goes out. Unrelated messages do not reset it.
    fn note_waiting(&mut self) {
        match (self.client.open_request(), &self.waiting) {
            (Some(open), Some((noted, _))) if open == noted => {}
            (open, _) => self.waiting = open.map(|id| (id.to_string(), Instant::now())),
        }
    }

    fn collect_results(&mut self) {
        while let Some(result) = self.client.next_result() {
            self.results.push_back(result);
        }
    }

    fn take_result(&mut self, id: ActionId) -> Option<Result<(), IntegrationError>> {
        self.collect_results();
        let at = self.results.iter().position(|result| result.id == id)?;
        self.results.remove(at).map(|result| result.result)
    }

    fn open_socket(&self, deadline: Instant) -> Result<WebSocket, ConnectionError> {
        let addresses = self.endpoint.addresses();
        let mut first_error = None;
        for (tried, address) in addresses.iter().enumerate() {
            // Windows takes about two seconds to notice a closed local port, so the first
            // address must not use up the time of the second.
            let left = deadline.saturating_duration_since(Instant::now());
            let share = left / (addresses.len() - tried) as u32;
            match WebSocket::connect(*address, Instant::now() + share) {
                Ok(socket) => return Ok(socket),
                Err(error) => first_error = first_error.or(Some(error)),
            }
        }
        Err(first_error.unwrap_or(ConnectionError::InvalidAddress))
    }

    fn flush(&mut self) -> Result<(), ConnectionError> {
        let deadline = Instant::now() + self.timeouts.reply;
        while let Some(message) = self.client.next_outgoing() {
            let socket = self.socket.as_mut().ok_or(ConnectionError::NotConnected)?;
            if let Err(error) = socket.send_text(&message, deadline) {
                return Err(self.give_up(error));
            }
        }
        Ok(())
    }

    /// Handles one message. Returns `false` if none came before the deadline.
    fn step(&mut self, deadline: Instant) -> Result<bool, ConnectionError> {
        self.flush()?;
        let socket = self.socket.as_mut().ok_or(ConnectionError::NotConnected)?;
        match socket.receive(deadline) {
            Ok(None) => Ok(false),
            Ok(Some(Event::Text(message))) => {
                if let Err(error) = self.client.receive(&message) {
                    return Err(self.give_up(error.into()));
                }
                self.note_waiting();
                self.flush()?;
                Ok(true)
            }
            Ok(Some(Event::Closed(code))) => {
                self.socket = None;
                self.waiting = None;
                self.client.closed(code);
                let error = match code {
                    Some(CLOSE_AUTHENTICATION_FAILED) => IntegrationError::AuthFailed.into(),
                    Some(CLOSE_UNSUPPORTED_RPC_VERSION) => {
                        IntegrationError::UnsupportedVersion.into()
                    }
                    code => ConnectionError::Closed(code),
                };
                self.last_error = Some(error.clone());
                Err(error)
            }
            Err(error) => {
                self.socket = None;
                Err(self.give_up(error))
            }
        }
    }

    /// Records why the connection ends and returns the reason.
    fn give_up(&mut self, error: ConnectionError) -> ConnectionError {
        self.drop_connection(match error {
            ConnectionError::Service(
                IntegrationError::MalformedMessage | IntegrationError::UnexpectedMessage,
            ) => CLOSE_PROTOCOL_ERROR,
            _ => CLOSE_NORMAL,
        });
        self.last_error = Some(error.clone());
        error
    }

    fn drop_connection(&mut self, code: u16) {
        self.waiting = None;
        if let Some(socket) = self.socket.take() {
            socket.close(code, Instant::now() + GOODBYE_TIME);
        }
        self.client.closed(None);
    }
}

/// Shows neither the password nor the address.
impl fmt::Debug for ObsWebSocketRunner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObsWebSocketRunner")
            .field("endpoint", &self.endpoint)
            .field("diagnostics", &self.diagnostics())
            .finish()
    }
}
