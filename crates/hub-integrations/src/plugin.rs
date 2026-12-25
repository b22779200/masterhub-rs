use crate::{IntegrationAction, IntegrationError, IntegrationKind};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Ready,
    /// Do not reconnect by itself: the user has to correct the password or sign in again.
    AuthFailed,
}

/// Password or token. `Debug` hides it and it cannot be serialised.
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionResult {
    pub id: ActionId,
    pub result: Result<(), IntegrationError>,
}

/// Safe to log or attach to a bug report: holds no names, addresses, paths or credentials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostics {
    pub kind: IntegrationKind,
    pub state: ConnectionState,
    /// Actions accepted but not finished.
    pub pending_actions: usize,
    pub last_error: Option<String>,
}

/// One connected service, without its own socket, thread or timer.
///
/// The caller opens a connection, calls [`opened`](Self::opened), passes every text message
/// to [`receive`](Self::receive), and after each call sends what
/// [`next_outgoing`](Self::next_outgoing) returns. When `receive` fails, the caller should
/// close the connection and call [`closed`](Self::closed).
pub trait IntegrationPlugin: Send {
    fn kind(&self) -> IntegrationKind;
    fn state(&self) -> ConnectionState;
    fn diagnostics(&self) -> Diagnostics;

    fn opened(&mut self);
    fn receive(&mut self, message: &str) -> Result<(), IntegrationError>;
    /// `code` is the WebSocket close code, if the service sent one.
    fn closed(&mut self, code: Option<u16>);
    fn next_outgoing(&mut self) -> Option<String>;

    /// Accepts an action. Its outcome comes later from [`next_result`](Self::next_result).
    fn execute(&mut self, action: &IntegrationAction) -> Result<ActionId, IntegrationError>;
    fn next_result(&mut self) -> Option<ActionResult>;
}

/// The plugins in use, at most one per service.
#[derive(Default)]
pub struct IntegrationRegistry {
    plugins: BTreeMap<IntegrationKind, Box<dyn IntegrationPlugin>>,
}

impl IntegrationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a plugin and returns the one it replaces.
    pub fn register(
        &mut self,
        plugin: Box<dyn IntegrationPlugin>,
    ) -> Option<Box<dyn IntegrationPlugin>> {
        self.plugins.insert(plugin.kind(), plugin)
    }

    pub fn unregister(&mut self, kind: IntegrationKind) -> Option<Box<dyn IntegrationPlugin>> {
        self.plugins.remove(&kind)
    }

    pub fn get_mut(&mut self, kind: IntegrationKind) -> Option<&mut (dyn IntegrationPlugin + '_)> {
        match self.plugins.get_mut(&kind) {
            Some(plugin) => Some(plugin.as_mut()),
            None => None,
        }
    }

    /// Checks the action and hands it to its service.
    ///
    /// Import consent is the caller's part, as for every other action: `hub-flow` holds back
    /// a binding that still awaits it.
    pub fn execute(&mut self, action: &IntegrationAction) -> Result<ActionId, IntegrationError> {
        action.validate()?;
        let kind = action.kind();
        self.get_mut(kind)
            .ok_or(IntegrationError::NotRegistered(kind))?
            .execute(action)
    }

    pub fn diagnostics(&self) -> Vec<Diagnostics> {
        self.plugins.values().map(|p| p.diagnostics()).collect()
    }
}
