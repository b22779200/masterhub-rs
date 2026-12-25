use super::message::{decode, Incoming, Request, Rpc};
use crate::session::{Phase, Session};
use crate::{
    ActionId, ActionResult, ConnectionState, Diagnostics, IntegrationAction, IntegrationError,
    IntegrationKind, IntegrationPlugin, Secret,
};
use std::fmt;

/// Client side of the Streamlabs Desktop JSON-RPC protocol.
///
/// Actions run strictly one after another. Only starting or stopping a stream goes on in the
/// background once Streamlabs has accepted it, so that a microphone key works meanwhile.
pub struct StreamlabsClient {
    token: Option<Secret>,
    session: Session<Rpc>,
}

impl StreamlabsClient {
    /// The local pipe needs no token.
    pub fn new(token: Option<Secret>) -> Self {
        Self {
            token,
            session: Session::new(IntegrationKind::Streamlabs),
        }
    }

    /// Takes effect on the next connection.
    pub fn set_token(&mut self, token: Option<Secret>) {
        self.token = token;
        self.session.credential_changed();
    }

    pub(crate) fn open_request(&self) -> Option<u64> {
        self.session.open_request()
    }

    fn handle(&mut self, message: Incoming) -> Result<(), IntegrationError> {
        match (self.session.phase(), message) {
            (Phase::Authenticating, Incoming::Answer { id, answer })
                if self.session.is_sign_in_answer(id, &answer) =>
            {
                match answer {
                    Ok(result) if result != false => {
                        self.session.ready();
                        Ok(())
                    }
                    _ => Err(self.session.auth_failed()),
                }
            }
            (Phase::Ready, Incoming::Answer { id, answer }) => self.session.answered(id, answer),
            (Phase::Ready, Incoming::PromiseEnded { name, rejected }) => {
                let result = if rejected {
                    Err(IntegrationError::Failed)
                } else {
                    Ok(())
                };
                self.session.background_ended(&name, result);
                Ok(())
            }
            (_, Incoming::Other) => Ok(()),
            _ => Err(IntegrationError::UnexpectedMessage),
        }
    }
}

impl IntegrationPlugin for StreamlabsClient {
    fn kind(&self) -> IntegrationKind {
        self.session.kind()
    }

    fn state(&self) -> ConnectionState {
        self.session.state()
    }

    fn diagnostics(&self) -> Diagnostics {
        self.session.diagnostics()
    }

    /// Streamlabs sends no greeting, so without a token the client is ready at once.
    fn opened(&mut self) {
        self.session.opened();
        match &self.token {
            Some(token) => self.session.sign_in(Request::auth(token.expose())),
            None => self.session.ready(),
        }
    }

    fn receive(&mut self, message: &str) -> Result<(), IntegrationError> {
        let result = decode(message).and_then(|message| self.handle(message));
        self.session.note(result)
    }

    /// Streamlabs has no close codes of its own.
    fn closed(&mut self, _code: Option<u16>) {
        self.session.closed(None);
    }

    fn next_outgoing(&mut self) -> Option<String> {
        self.session.next_outgoing()
    }

    fn execute(&mut self, action: &IntegrationAction) -> Result<ActionId, IntegrationError> {
        let IntegrationAction::Streamlabs(action) = action else {
            return Err(IntegrationError::WrongService(self.kind()));
        };
        action.validate()?;
        self.session.execute(action.clone())
    }

    fn next_result(&mut self) -> Option<ActionResult> {
        self.session.next_result()
    }
}

/// Shows the diagnostics only: queued messages can hold the token and names.
impl fmt::Debug for StreamlabsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("StreamlabsClient")
            .field(&self.diagnostics())
            .finish()
    }
}
