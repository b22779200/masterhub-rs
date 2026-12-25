//! What the clients for Discord and Streamlabs have in common: one action after another,
//! each with its requests, and what happens to them when the connection ends.

use crate::{
    ActionId, ActionResult, ConnectionState, Diagnostics, IntegrationError, IntegrationKind,
    MAX_QUEUED_ACTIONS,
};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

pub(crate) trait Protocol {
    type Action;
    type Request;
    /// What to do with the answer to a request.
    type Step;

    /// The first request of an action.
    fn start(action: Self::Action) -> (Self::Request, Self::Step);
    fn next(step: Self::Step, answer: Answer) -> Result<Next<Self>, IntegrationError>;
    fn encode(request: Self::Request, id: u64) -> String;
}

/// The data of the answer, or why the service refused.
pub(crate) type Answer = Result<Value, IntegrationError>;

pub(crate) enum Next<P: Protocol + ?Sized> {
    Done,
    Send(P::Request, P::Step),
    /// The service goes on by itself and reports the end under this name. Other actions do
    /// not wait for that.
    Background(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Disconnected,
    AwaitingGreeting,
    Authenticating,
    Ready,
    AuthFailed,
}

struct Active<S> {
    action: ActionId,
    request: u64,
    step: S,
}

pub(crate) struct Session<P: Protocol> {
    kind: IntegrationKind,
    phase: Phase,
    next_id: u64,
    sign_in: Option<u64>,
    active: Option<Active<P::Step>>,
    background: BTreeMap<String, ActionId>,
    queue: VecDeque<(ActionId, P::Action)>,
    outgoing: VecDeque<String>,
    results: VecDeque<ActionResult>,
    last_error: Option<IntegrationError>,
}

impl<P: Protocol> Session<P> {
    pub(crate) fn new(kind: IntegrationKind) -> Self {
        Self {
            kind,
            phase: Phase::Disconnected,
            next_id: 1,
            sign_in: None,
            active: None,
            background: BTreeMap::new(),
            queue: VecDeque::new(),
            outgoing: VecDeque::new(),
            results: VecDeque::new(),
            last_error: None,
        }
    }

    pub(crate) fn kind(&self) -> IntegrationKind {
        self.kind
    }

    pub(crate) fn phase(&self) -> Phase {
        self.phase
    }

    pub(crate) fn state(&self) -> ConnectionState {
        match self.phase {
            Phase::Disconnected => ConnectionState::Disconnected,
            Phase::AwaitingGreeting | Phase::Authenticating => ConnectionState::Connecting,
            Phase::Ready => ConnectionState::Ready,
            Phase::AuthFailed => ConnectionState::AuthFailed,
        }
    }

    pub(crate) fn diagnostics(&self) -> Diagnostics {
        Diagnostics {
            kind: self.kind,
            state: self.state(),
            pending_actions: self.waiting() + usize::from(self.active.is_some()),
            last_error: self.last_error.as_ref().map(ToString::to_string),
        }
    }

    /// Actions that are neither finished nor waiting for the next answer.
    fn waiting(&self) -> usize {
        self.queue.len() + self.background.len()
    }

    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    // ---- Connection ----

    pub(crate) fn opened(&mut self) {
        self.drop_connection();
        self.phase = Phase::AwaitingGreeting;
    }

    pub(crate) fn sign_in(&mut self, request: P::Request) {
        let id = self.take_id();
        self.outgoing.push_back(P::encode(request, id));
        self.sign_in = Some(id);
        self.phase = Phase::Authenticating;
    }

    pub(crate) fn ready(&mut self) {
        self.sign_in = None;
        self.phase = Phase::Ready;
        self.last_error = None;
    }

    /// Stays until the user gives another credential.
    pub(crate) fn auth_failed(&mut self) -> IntegrationError {
        self.sign_in = None;
        self.phase = Phase::AuthFailed;
        IntegrationError::AuthFailed
    }

    pub(crate) fn credential_changed(&mut self) {
        if self.phase == Phase::AuthFailed {
            self.phase = Phase::Disconnected;
        }
    }

    pub(crate) fn closed(&mut self, reason: Option<IntegrationError>) {
        self.drop_connection();
        // Closing after a refused token must not hide that the user has to act.
        if reason == Some(IntegrationError::AuthFailed) {
            self.phase = Phase::AuthFailed;
        } else if self.phase != Phase::AuthFailed {
            self.phase = Phase::Disconnected;
        }
        if reason.is_some() {
            self.last_error = reason;
        }
    }

    /// Forgets the connection and reports every unfinished action as lost.
    fn drop_connection(&mut self) {
        self.sign_in = None;
        self.outgoing.clear();
        let mut lost: Vec<_> = std::mem::take(&mut self.background).into_values().collect();
        lost.extend(self.active.take().map(|active| active.action));
        lost.extend(self.queue.drain(..).map(|(id, _)| id));
        for id in lost {
            self.finish(id, Err(IntegrationError::ConnectionLost));
        }
    }

    pub(crate) fn note(
        &mut self,
        result: Result<(), IntegrationError>,
    ) -> Result<(), IntegrationError> {
        if let Err(error) = &result {
            self.last_error = Some(error.clone());
        }
        result
    }

    // ---- Actions ----

    pub(crate) fn execute(&mut self, action: P::Action) -> Result<ActionId, IntegrationError> {
        if self.phase != Phase::Ready {
            return Err(IntegrationError::NotReady(self.state()));
        }
        if self.waiting() >= MAX_QUEUED_ACTIONS {
            return Err(IntegrationError::QueueFull);
        }
        let id = ActionId(self.take_id());
        self.queue.push_back((id, action));
        self.start_next();
        Ok(id)
    }

    fn start_next(&mut self) {
        while self.active.is_none() {
            let Some((id, action)) = self.queue.pop_front() else {
                return;
            };
            let (request, step) = P::start(action);
            self.send(id, request, step);
        }
    }

    fn send(&mut self, action: ActionId, request: P::Request, step: P::Step) {
        let id = self.take_id();
        self.outgoing.push_back(P::encode(request, id));
        self.active = Some(Active {
            action,
            request: id,
            step,
        });
    }

    /// Whether this answers the sign-in. A refusal can come without an id; it then belongs to
    /// the only open request.
    pub(crate) fn is_sign_in_answer(&self, id: Option<u64>, answer: &Answer) -> bool {
        self.phase == Phase::Authenticating
            && (id == self.sign_in || id.is_none() && answer.is_err())
    }

    pub(crate) fn answered(
        &mut self,
        id: Option<u64>,
        answer: Answer,
    ) -> Result<(), IntegrationError> {
        let is_ours = |active: &mut Active<P::Step>| match id {
            Some(id) => active.request == id,
            None => answer.is_err(),
        };
        let Some(active) = self.active.take_if(is_ours) else {
            return Err(IntegrationError::UnexpectedMessage);
        };
        match P::next(active.step, answer) {
            Ok(Next::Done) => self.finish(active.action, Ok(())),
            Ok(Next::Send(request, step)) => self.send(active.action, request, step),
            Ok(Next::Background(name)) => {
                // The same name twice would leave the first action without an end.
                if let Some(replaced) = self.background.insert(name, active.action) {
                    self.finish(replaced, Err(IntegrationError::ConnectionLost));
                }
            }
            Err(error) => self.finish(active.action, Err(error)),
        }
        self.start_next();
        Ok(())
    }

    /// Unknown names belong to things this program did not start.
    pub(crate) fn background_ended(&mut self, name: &str, result: Result<(), IntegrationError>) {
        if let Some(id) = self.background.remove(name) {
            self.finish(id, result);
        }
    }

    fn finish(&mut self, id: ActionId, result: Result<(), IntegrationError>) {
        if let Err(error) = &result {
            self.last_error = Some(error.clone());
        }
        self.results.push_back(ActionResult { id, result });
    }

    /// Id of the request that the service has to answer next. Work that goes on in the
    /// background is not one.
    pub(crate) fn open_request(&self) -> Option<u64> {
        self.active.as_ref().map(|active| active.request)
    }

    pub(crate) fn next_outgoing(&mut self) -> Option<String> {
        self.outgoing.pop_front()
    }

    pub(crate) fn next_result(&mut self) -> Option<ActionResult> {
        self.results.pop_front()
    }
}
