use super::action::{ObsAction, Step};
use super::auth::authentication;
use super::message::{decode, identify, Hello, Incoming, Request, Response, OBS_RPC_VERSION};
use crate::{
    ActionId, ActionResult, ConnectionState, Diagnostics, IntegrationAction, IntegrationError,
    IntegrationKind, IntegrationPlugin, Secret,
};
use serde_json::Value;
use std::collections::VecDeque;
use std::fmt;

/// Actions that may wait behind the one in progress.
pub const MAX_QUEUED_ACTIONS: usize = 64;

/// WebSocket close codes defined by obs-websocket.
pub(super) const CLOSE_AUTHENTICATION_FAILED: u16 = 4009;
pub(super) const CLOSE_UNSUPPORTED_RPC_VERSION: u16 = 4010;

/// Client side of obs-websocket 5.x with JSON text messages.
///
/// Actions run strictly one after another. OBS may handle separate requests at the same
/// time, so without this two quick knob steps could read the same volume and one would be
/// lost. OBS answers every request; if it stops doing so, the caller should reconnect.
pub struct ObsClient {
    password: Option<Secret>,
    phase: Phase,
    next_id: u64,
    active: Option<Active>,
    queue: VecDeque<(ActionId, Job)>,
    outgoing: VecDeque<String>,
    results: VecDeque<ActionResult>,
    answers: VecDeque<(ActionId, Answer)>,
    last_error: Option<IntegrationError>,
}

/// What OBS says to a question, or why it refused.
pub(super) type Answer = Result<Value, IntegrationError>;

enum Job {
    Act(ObsAction),
    Ask(Request),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Disconnected,
    AwaitingHello,
    AwaitingIdentified,
    Ready,
    AuthFailed,
}

struct Active {
    id: ActionId,
    request_id: String,
    /// `None` for a question: its answer is what was wanted.
    step: Option<Step>,
}

impl ObsClient {
    pub fn new(password: Option<Secret>) -> Self {
        Self {
            password,
            phase: Phase::Disconnected,
            next_id: 1,
            active: None,
            queue: VecDeque::new(),
            outgoing: VecDeque::new(),
            results: VecDeque::new(),
            answers: VecDeque::new(),
            last_error: None,
        }
    }

    /// Takes effect on the next connection.
    pub fn set_password(&mut self, password: Option<Secret>) {
        self.password = password;
        if self.phase == Phase::AuthFailed {
            self.phase = Phase::Disconnected;
        }
    }

    /// Id of the request that OBS has to answer next.
    pub(super) fn open_request(&self) -> Option<&str> {
        self.active
            .as_ref()
            .map(|active| active.request_id.as_str())
    }

    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn handle(&mut self, message: Incoming) -> Result<(), IntegrationError> {
        match (self.phase, message) {
            (Phase::AwaitingHello, Incoming::Hello(hello)) => self.answer_hello(&hello),
            (Phase::AwaitingIdentified, Incoming::Identified) => {
                self.phase = Phase::Ready;
                self.last_error = None;
                Ok(())
            }
            (Phase::Ready, Incoming::Response(response)) => self.handle_response(&response),
            (_, Incoming::Other) => Ok(()),
            _ => Err(IntegrationError::UnexpectedMessage),
        }
    }

    fn answer_hello(&mut self, hello: &Hello) -> Result<(), IntegrationError> {
        // A newer server gets our version offered and closes if it cannot use it.
        if hello.rpc_version < OBS_RPC_VERSION {
            return Err(IntegrationError::UnsupportedVersion);
        }
        let answer = match (&hello.authentication, &self.password) {
            (None, _) => None,
            (Some(server), Some(password)) => Some(authentication(
                password.expose(),
                &server.salt,
                &server.challenge,
            )),
            (Some(_), None) => {
                self.phase = Phase::AuthFailed;
                return Err(IntegrationError::AuthFailed);
            }
        };
        self.outgoing.push_back(identify(answer));
        self.phase = Phase::AwaitingIdentified;
        Ok(())
    }

    fn handle_response(&mut self, response: &Response) -> Result<(), IntegrationError> {
        let Some(active) = self
            .active
            .take_if(|active| active.request_id == response.request_id)
        else {
            return Err(IntegrationError::UnexpectedMessage);
        };
        let answer = if response.request_status.result {
            Ok(&response.response_data)
        } else {
            Err(IntegrationError::Rejected(response.request_status.code))
        };
        match active.step {
            None => self.answers.push_back((active.id, answer.cloned())),
            Some(step) => match answer.and_then(|data| step.next(data)) {
                Ok(Some((request, step))) => self.send(active.id, request, Some(step)),
                Ok(None) => self.finish(active.id, Ok(())),
                Err(error) => self.finish(active.id, Err(error)),
            },
        }
        self.start_next();
        Ok(())
    }

    fn send(&mut self, id: ActionId, request: Request, step: Option<Step>) {
        let request_id = self.take_id().to_string();
        self.outgoing.push_back(request.encode(&request_id));
        self.active = Some(Active {
            id,
            request_id,
            step,
        });
    }

    fn start_next(&mut self) {
        if self.active.is_none() {
            match self.queue.pop_front() {
                Some((id, Job::Act(action))) => {
                    let (request, step) = action.start();
                    self.send(id, request, Some(step));
                }
                Some((id, Job::Ask(request))) => self.send(id, request, None),
                None => {}
            }
        }
    }

    fn line_up(&mut self, job: Job) -> Result<ActionId, IntegrationError> {
        if self.phase != Phase::Ready {
            return Err(IntegrationError::NotReady(self.state()));
        }
        if self.queue.len() >= MAX_QUEUED_ACTIONS {
            return Err(IntegrationError::QueueFull);
        }
        let id = ActionId(self.take_id());
        self.queue.push_back((id, job));
        self.start_next();
        Ok(id)
    }

    /// Asks for something that changes nothing. A refusal is an answer, not an error of the
    /// connection.
    pub(super) fn ask(&mut self, request: Request) -> Result<ActionId, IntegrationError> {
        self.line_up(Job::Ask(request))
    }

    pub(super) fn take_answer(&mut self, id: ActionId) -> Option<Answer> {
        let at = self.answers.iter().position(|(other, _)| *other == id)?;
        self.answers.remove(at).map(|(_, answer)| answer)
    }

    fn finish(&mut self, id: ActionId, result: Result<(), IntegrationError>) {
        if let Err(error) = &result {
            self.last_error = Some(error.clone());
        }
        self.results.push_back(ActionResult { id, result });
    }

    /// Forgets the connection and reports every unfinished action as lost.
    fn drop_connection(&mut self) {
        self.outgoing.clear();
        let active = (self.active.take()).map(|active| (active.id, active.step.is_none()));
        let queued: Vec<_> = (self.queue.drain(..))
            .map(|(id, job)| (id, matches!(job, Job::Ask(_))))
            .collect();
        for (id, is_question) in active.into_iter().chain(queued) {
            let lost = IntegrationError::ConnectionLost;
            if is_question {
                self.answers.push_back((id, Err(lost)));
            } else {
                self.finish(id, Err(lost));
            }
        }
    }
}

impl IntegrationPlugin for ObsClient {
    fn kind(&self) -> IntegrationKind {
        IntegrationKind::Obs
    }

    fn state(&self) -> ConnectionState {
        match self.phase {
            Phase::Disconnected => ConnectionState::Disconnected,
            Phase::AwaitingHello | Phase::AwaitingIdentified => ConnectionState::Connecting,
            Phase::Ready => ConnectionState::Ready,
            Phase::AuthFailed => ConnectionState::AuthFailed,
        }
    }

    fn diagnostics(&self) -> Diagnostics {
        Diagnostics {
            kind: self.kind(),
            state: self.state(),
            pending_actions: self.queue.len() + usize::from(self.active.is_some()),
            last_error: self.last_error.as_ref().map(ToString::to_string),
        }
    }

    fn opened(&mut self) {
        self.drop_connection();
        self.phase = Phase::AwaitingHello;
    }

    fn receive(&mut self, message: &str) -> Result<(), IntegrationError> {
        let result = decode(message).and_then(|message| self.handle(message));
        if let Err(error) = &result {
            self.last_error = Some(error.clone());
        }
        result
    }

    fn closed(&mut self, code: Option<u16>) {
        self.drop_connection();
        match code {
            Some(CLOSE_AUTHENTICATION_FAILED) => {
                self.phase = Phase::AuthFailed;
                self.last_error = Some(IntegrationError::AuthFailed);
            }
            Some(CLOSE_UNSUPPORTED_RPC_VERSION) => {
                self.phase = Phase::Disconnected;
                self.last_error = Some(IntegrationError::UnsupportedVersion);
            }
            // Closing after a missing password must not hide that the user has to act.
            _ if self.phase == Phase::AuthFailed => {}
            _ => self.phase = Phase::Disconnected,
        }
    }

    fn next_outgoing(&mut self) -> Option<String> {
        self.outgoing.pop_front()
    }

    fn execute(&mut self, action: &IntegrationAction) -> Result<ActionId, IntegrationError> {
        let IntegrationAction::Obs(action) = action else {
            return Err(IntegrationError::WrongService(self.kind()));
        };
        action.validate()?;
        self.line_up(Job::Act(action.clone()))
    }

    fn next_result(&mut self) -> Option<ActionResult> {
        self.results.pop_front()
    }
}

/// Shows the diagnostics only: queued messages hold the answer to the password challenge.
impl fmt::Debug for ObsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ObsClient")
            .field(&self.diagnostics())
            .finish()
    }
}
