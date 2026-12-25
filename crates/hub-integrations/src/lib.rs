//! Integrations with streaming and voice apps: OBS Studio, Discord, Streamlabs and Twitch.
//!
//! - [`IntegrationAction`]: what a key can do, as plain JSON without any secret field.
//! - [`IntegrationPlugin`] and [`IntegrationRegistry`]: the contract for a connected service.
//! - [`ObsClient`]: the OBS WebSocket v5 protocol as a state machine without sockets,
//!   threads or an async runtime. The caller moves the text messages.
//!
//! Discord, Streamlabs and Twitch have action models only; no plugin connects to them yet.

mod action;
mod obs;
mod plugin;
mod redact;
mod services;

pub use action::{IntegrationAction, IntegrationKind};
pub use obs::{
    KeyModifiers, ObsAction, ObsClient, Visibility, MAX_QUEUED_ACTIONS, MAX_VOLUME_DB,
    MIN_VOLUME_DB, OBS_RPC_VERSION,
};
pub use plugin::{
    ActionId, ActionResult, ConnectionState, Diagnostics, IntegrationPlugin, IntegrationRegistry,
    Secret,
};
pub use redact::REDACTED;
pub use services::{DiscordAction, StreamlabsAction, TwitchAction, VoiceMode};

use thiserror::Error;

/// Never carries text received from a service, because that can hold names or local paths.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IntegrationError {
    #[error("no {0:?} plugin is registered")]
    NotRegistered(IntegrationKind),
    #[error("the {0:?} plugin cannot run this action")]
    WrongService(IntegrationKind),
    #[error("not connected (state: {0:?})")]
    NotReady(ConnectionState),
    #[error("too many actions are waiting")]
    QueueFull,
    #[error("{0} must be set")]
    MissingField(&'static str),
    #[error("{0} is outside the allowed range")]
    OutOfRange(&'static str),
    #[error("not a known integration action")]
    UnknownAction,
    #[error("message from the service could not be read")]
    MalformedMessage,
    #[error("message from the service came at the wrong time")]
    UnexpectedMessage,
    #[error("a password is needed or was refused")]
    AuthFailed,
    #[error("the service does not support protocol version {OBS_RPC_VERSION}")]
    UnsupportedVersion,
    #[error("the service refused the request with code {0}")]
    Rejected(u16),
    #[error("the connection closed before the action finished")]
    ConnectionLost,
}
