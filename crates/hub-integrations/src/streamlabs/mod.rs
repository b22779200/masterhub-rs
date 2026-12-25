//! Streamlabs Desktop through its JSON-RPC interface.
//!
//! Written from the public description at
//! <https://streamlabs.github.io/streamlabs-desktop-api-docs/docs/index.html>.
//!
//! On this computer Streamlabs listens on the named pipe `slobs` and asks for no token. Over
//! the network it uses SockJS, which is not covered here, and wants a token first.

mod client;
mod line;
mod link;
mod message;

pub use client::StreamlabsClient;
pub use line::{encode_streamlabs_line, StreamlabsLineDecoder, MAX_STREAMLABS_LINE_BYTES};
pub use link::StreamlabsLink;
