//! Discord through the RPC server of the desktop app, over its local pipe.
//!
//! Written from the public descriptions at
//! <https://docs.discord.com/developers/topics/rpc> and
//! <https://docs.discord.com/developers/topics/oauth2>.
//!
//! Two things that Discord decides and this code cannot change:
//! - The scopes for voice settings are open to approved partners only. An application that is
//!   not approved works for the accounts on its own tester list.
//! - Voice settings made over RPC go back when the connection ends, so it has to stay open.
//!
//! Getting the access token (`AUTHORIZE`, then an exchange over HTTPS) is not part of this.

mod client;
mod frame;
mod ipc;
mod message;

pub use client::DiscordRpcClient;
pub use frame::{DiscordFrame, DiscordFrameDecoder, DiscordOpcode, MAX_DISCORD_PAYLOAD_BYTES};
pub use ipc::DiscordIpc;
