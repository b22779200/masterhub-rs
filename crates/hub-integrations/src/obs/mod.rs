//! OBS Studio through obs-websocket 5.x, the server built into OBS 28 and later.
//!
//! Written from the public protocol description at
//! <https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md>.

mod action;
mod auth;
mod client;
mod message;

pub use action::{KeyModifiers, ObsAction, Visibility, MAX_VOLUME_DB, MIN_VOLUME_DB};
pub use client::{ObsClient, MAX_QUEUED_ACTIONS};
pub use message::OBS_RPC_VERSION;
