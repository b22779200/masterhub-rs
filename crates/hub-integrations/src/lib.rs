//! Integrations with streaming and voice apps: OBS Studio, Discord, Streamlabs and Twitch.
//!
//! - [`IntegrationAction`]: what a key can do, as plain JSON without any secret field.
//! - [`IntegrationPlugin`] and [`IntegrationRegistry`]: the contract for a connected service.
//! - [`ObsClient`]: the OBS WebSocket v5 protocol as a state machine without sockets,
//!   threads or an async runtime. The caller moves the text messages.
//! - [`ObsWebSocketRunner`]: moves them, over a small WebSocket client on a standard library
//!   socket. It stays on this computer unless [`RemoteAccess::Allow`] is given.
//! - [`SecretStore`]: where passwords and tokens live, apart from `profiles.json`.
//!   [`OsSecretStore`] keeps them in Windows Credential Manager.
//! - [`DiscordRpcClient`] in a [`DiscordIpc`], and [`StreamlabsClient`]: the same for the
//!   desktop apps of Discord and Streamlabs.
//! - [`DiscordPipeRunner`] and [`StreamlabsPipeRunner`]: move their messages over the named
//!   pipe of the app on this computer. A [`PipeConnector`] can put anything else in its place.
//!
//! - [`TwitchClient`]: builds Helix requests and tracks responses and rate limits without I/O.

mod action;
mod base64;
mod discord;
mod obs;
mod os_secret;
mod pipe;
mod plugin;
mod redact;
mod secret;
mod services;
mod session;
mod streamlabs;
mod timed;
mod twitch;
mod ws;

pub use action::{IntegrationAction, IntegrationKind};
pub use discord::{
    DiscordFrame, DiscordFrameDecoder, DiscordIpc, DiscordOpcode, DiscordRpcClient,
    MAX_DISCORD_PAYLOAD_BYTES,
};
pub use obs::{
    KeyModifiers, ObsAction, ObsClient, ObsEndpoint, ObsNames, ObsNamesSearch, ObsTimeouts,
    ObsWebSocketRunner, RemoteAccess, Visibility, DEFAULT_OBS_PORT, MAX_QUEUED_ACTIONS,
    MAX_VOLUME_DB, MIN_VOLUME_DB, OBS_RPC_VERSION,
};
pub use os_secret::OsSecretStore;
pub use pipe::{
    DiscordPipeRunner, LocalPipes, PipeConnector, PipeStream, PipeTimeouts, StreamlabsPipeRunner,
};
pub use plugin::{
    ActionId, ActionResult, ConnectionState, Diagnostics, IntegrationPlugin, IntegrationRegistry,
};
pub use redact::REDACTED;
pub use secret::{MemorySecretStore, Secret, SecretKey, SecretStore, SecretStoreError};
pub use services::{DiscordAction, StreamlabsAction, TwitchAction, VoiceMode};
pub use streamlabs::{
    encode_streamlabs_line, StreamlabsClient, StreamlabsLineDecoder, MAX_STREAMLABS_LINE_BYTES,
};
pub use twitch::{TwitchClient, TwitchError, TwitchRequest, TwitchState};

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
    #[error("a password or token is needed or was refused")]
    AuthFailed,
    #[error("the service does not support protocol version {OBS_RPC_VERSION}")]
    UnsupportedVersion,
    #[error("the service refused the request with code {0}")]
    Rejected(u16),
    #[error("the service refused the request with JSON-RPC code {0}")]
    RpcRejected(i64),
    #[error("the service has no {0} with this name")]
    NotFound(&'static str),
    #[error("the service could not carry out the action")]
    Failed,
    #[error("the connection closed before the action finished")]
    ConnectionLost,
}

/// Why a connection could not be opened or kept. Holds no address and no text from the
/// other side, so it is safe to log.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConnectionError {
    #[error("connecting to another computer has to be allowed first")]
    RemoteNotAllowed,
    #[error("the address must be localhost or an IP address, with a port")]
    InvalidAddress,
    #[error("the program is not running on this computer")]
    NotRunning,
    #[error("the connection failed: {0}")]
    Network(std::io::ErrorKind),
    #[error("no answer in time")]
    TimedOut,
    #[error("the program at this address refused the WebSocket connection")]
    HandshakeRefused,
    #[error("the service broke a WebSocket rule: {0}")]
    Protocol(&'static str),
    #[error("not connected")]
    NotConnected,
    #[error("the service closed the connection (code: {0:?})")]
    Closed(Option<u16>),
    #[error(transparent)]
    Service(#[from] IntegrationError),
}
