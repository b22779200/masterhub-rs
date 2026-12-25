use super::message::{decode, Command, Incoming, Rpc};
use crate::session::{Phase, Session};
use crate::{
    ActionId, ActionResult, ConnectionState, Diagnostics, IntegrationAction, IntegrationError,
    IntegrationKind, IntegrationPlugin, Secret,
};
use std::fmt;

const RPC_VERSION: u64 = 1;

/// Codes in a close frame: wrong application number, wrong origin, token withdrawn.
const CLOSE_CREDENTIALS: [u16; 3] = [4000, 4001, 4003];
const CLOSE_UNSUPPORTED_VERSION: u16 = 4004;

/// Codes in an answer after which only another token or application helps: missing
/// permission, wrong application number, origin or token, and failed OAuth2.
const REFUSED_CREDENTIALS: [u16; 5] = [4006, 4007, 4008, 4009, 5000];

/// The JSON side of the Discord RPC protocol. [`super::DiscordIpc`] adds the frames.
///
/// Needs an OAuth2 access token with the scopes `rpc`, `rpc.voice.read` and
/// `rpc.voice.write`. Actions run strictly one after another, so two quick presses of a
/// toggle key cannot read the same state.
pub struct DiscordRpcClient {
    token: Option<Secret>,
    session: Session<Rpc>,
}

impl DiscordRpcClient {
    pub fn new(token: Option<Secret>) -> Self {
        Self {
            token,
            session: Session::new(IntegrationKind::Discord),
        }
    }

    /// Takes effect on the next connection.
    pub fn set_token(&mut self, token: Option<Secret>) {
        self.token = token;
        self.session.credential_changed();
    }

    /// Ends the connection for a reason that is not a close code.
    pub(super) fn end(&mut self, reason: IntegrationError) {
        self.session.closed(Some(reason));
    }

    pub(crate) fn open_request(&self) -> Option<u64> {
        self.session.open_request()
    }

    fn handle(&mut self, message: Incoming) -> Result<(), IntegrationError> {
        match (self.session.phase(), message) {
            (Phase::AwaitingGreeting, Incoming::Ready { version }) => {
                if version != RPC_VERSION {
                    return Err(IntegrationError::UnsupportedVersion);
                }
                let Some(token) = &self.token else {
                    return Err(self.session.auth_failed());
                };
                self.session.sign_in(Command::authenticate(token.expose()));
                Ok(())
            }
            (Phase::Authenticating, Incoming::Answer { nonce, answer })
                if self.session.is_sign_in_answer(nonce, &answer) =>
            {
                match answer {
                    Ok(_) => {
                        self.session.ready();
                        Ok(())
                    }
                    Err(IntegrationError::Rejected(code))
                        if REFUSED_CREDENTIALS.contains(&code) =>
                    {
                        Err(self.session.auth_failed())
                    }
                    Err(error) => Err(error),
                }
            }
            (Phase::Ready, Incoming::Answer { nonce, answer }) => {
                self.session.answered(nonce, answer)
            }
            (_, Incoming::Other) => Ok(()),
            _ => Err(IntegrationError::UnexpectedMessage),
        }
    }
}

impl IntegrationPlugin for DiscordRpcClient {
    fn kind(&self) -> IntegrationKind {
        self.session.kind()
    }

    fn state(&self) -> ConnectionState {
        self.session.state()
    }

    fn diagnostics(&self) -> Diagnostics {
        self.session.diagnostics()
    }

    fn opened(&mut self) {
        self.session.opened();
    }

    fn receive(&mut self, message: &str) -> Result<(), IntegrationError> {
        let result = decode(message).and_then(|message| self.handle(message));
        self.session.note(result)
    }

    /// `code` is the one from Discord's close frame.
    fn closed(&mut self, code: Option<u16>) {
        self.session.closed(match code {
            Some(code) if CLOSE_CREDENTIALS.contains(&code) => Some(IntegrationError::AuthFailed),
            Some(CLOSE_UNSUPPORTED_VERSION) => Some(IntegrationError::UnsupportedVersion),
            _ => None,
        });
    }

    fn next_outgoing(&mut self) -> Option<String> {
        self.session.next_outgoing()
    }

    fn execute(&mut self, action: &IntegrationAction) -> Result<ActionId, IntegrationError> {
        let IntegrationAction::Discord(action) = action else {
            return Err(IntegrationError::WrongService(self.kind()));
        };
        action.validate()?;
        self.session.execute(action.clone())
    }

    fn next_result(&mut self) -> Option<ActionResult> {
        self.session.next_result()
    }
}

/// Shows the diagnostics only: queued messages hold the token and channel numbers.
impl fmt::Debug for DiscordRpcClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DiscordRpcClient")
            .field(&self.diagnostics())
            .finish()
    }
}
