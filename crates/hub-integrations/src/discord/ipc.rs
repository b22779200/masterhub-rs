use super::client::DiscordRpcClient;
use super::frame::{DiscordFrame, DiscordFrameDecoder, DiscordOpcode};
use crate::pipe::PipeLink;
use crate::{
    ConnectionError, ConnectionState, IntegrationError, IntegrationPlugin, Secret, SecretKey,
};
use serde::Deserialize;
use serde_json::json;
use std::fmt;

/// What goes over the pipe: the handshake, the frames around the messages of a
/// [`DiscordRpcClient`], and the answers to pings.
///
/// It opens no pipe itself; [`DiscordPipeRunner`](crate::DiscordPipeRunner) does. Another
/// caller connects to `\\.\pipe\discord-ipc-0` (up to `-9`),
/// calls [`opened`](Self::opened), and from then on writes what
/// [`take_outgoing`](Self::take_outgoing) returns and passes what it reads to
/// [`receive`](Self::receive).
pub struct DiscordIpc {
    application_id: u64,
    client: DiscordRpcClient,
    decoder: DiscordFrameDecoder,
    outgoing: Vec<u8>,
}

/// The message next to the code is left out on purpose: it is free text.
#[derive(Deserialize)]
struct Close {
    code: Option<u16>,
}

impl DiscordIpc {
    /// `application_id` is the public number of an application in the Discord developer portal.
    pub fn new(application_id: &str, client: DiscordRpcClient) -> Result<Self, IntegrationError> {
        crate::services::required("application_id", application_id)?;
        Ok(Self {
            application_id: application_id
                .parse()
                .map_err(|_| IntegrationError::OutOfRange("application_id"))?,
            client,
            decoder: DiscordFrameDecoder::new(),
            outgoing: Vec::new(),
        })
    }

    /// For actions, their results and the state.
    pub fn client(&mut self) -> &mut DiscordRpcClient {
        &mut self.client
    }

    pub fn opened(&mut self) {
        self.reset();
        self.client.opened();
        let hello = json!({ "v": 1, "client_id": self.application_id.to_string() });
        let hello = DiscordFrame::new(DiscordOpcode::Handshake, hello.to_string());
        self.outgoing = hello.encode().expect("a handshake is short");
    }

    /// After an error the caller closes the pipe. The client already knows.
    pub fn receive(&mut self, bytes: &[u8]) -> Result<(), ConnectionError> {
        self.decoder.push(bytes);
        let Err(error) = self.handle_frames() else {
            return Ok(());
        };
        self.reset();
        match &error {
            ConnectionError::Closed(code) => {
                self.client.closed(*code);
                if self.client.state() == ConnectionState::AuthFailed {
                    return Err(IntegrationError::AuthFailed.into());
                }
            }
            ConnectionError::Service(reason) => self.client.end(reason.clone()),
            _ => self.client.end(IntegrationError::MalformedMessage),
        }
        Err(error)
    }

    /// The pipe is gone.
    pub fn closed(&mut self) {
        self.reset();
        self.client.closed(None);
    }

    /// Bytes to write to the pipe now. They can hold the token.
    pub fn take_outgoing(&mut self) -> Result<Vec<u8>, ConnectionError> {
        while let Some(message) = self.client.next_outgoing() {
            self.queue(DiscordOpcode::Frame, message)?;
        }
        Ok(std::mem::take(&mut self.outgoing))
    }

    fn reset(&mut self) {
        self.decoder = DiscordFrameDecoder::new();
        self.outgoing.clear();
    }

    fn queue(&mut self, opcode: DiscordOpcode, payload: String) -> Result<(), ConnectionError> {
        let frame = DiscordFrame::new(opcode, payload).encode()?;
        self.outgoing.extend(frame);
        Ok(())
    }

    fn handle_frames(&mut self) -> Result<(), ConnectionError> {
        while let Some(frame) = self.decoder.next_frame()? {
            match frame.opcode {
                DiscordOpcode::Frame => self.client.receive(&frame.payload)?,
                DiscordOpcode::Ping => self.queue(DiscordOpcode::Pong, frame.payload)?,
                DiscordOpcode::Pong => {}
                DiscordOpcode::Close => {
                    let close = serde_json::from_str::<Close>(&frame.payload).ok();
                    return Err(ConnectionError::Closed(close.and_then(|close| close.code)));
                }
                DiscordOpcode::Handshake => {
                    return Err(ConnectionError::Protocol("handshake from the server"));
                }
            }
        }
        Ok(())
    }
}

impl PipeLink for DiscordIpc {
    type Client = DiscordRpcClient;
    /// The first Discord on this computer takes 0, a second one 1, and so on.
    const NAMES: &'static [&'static str] = &[
        "discord-ipc-0",
        "discord-ipc-1",
        "discord-ipc-2",
        "discord-ipc-3",
        "discord-ipc-4",
        "discord-ipc-5",
        "discord-ipc-6",
        "discord-ipc-7",
        "discord-ipc-8",
        "discord-ipc-9",
    ];
    const TOKEN: SecretKey = SecretKey::DiscordToken;

    fn client(&self) -> &DiscordRpcClient {
        &self.client
    }
    fn client_mut(&mut self) -> &mut DiscordRpcClient {
        &mut self.client
    }
    fn set_token(&mut self, token: Option<Secret>) {
        self.client.set_token(token);
    }
    fn open_request(&self) -> Option<u64> {
        self.client.open_request()
    }
    fn opened(&mut self) {
        self.opened();
    }
    fn receive(&mut self, bytes: &[u8]) -> Result<(), ConnectionError> {
        self.receive(bytes)
    }
    fn closed(&mut self) {
        self.closed();
    }
    fn take_outgoing(&mut self) -> Result<Vec<u8>, ConnectionError> {
        self.take_outgoing()
    }
}

/// Hides the application number and the waiting bytes.
impl fmt::Debug for DiscordIpc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DiscordIpc").field(&self.client).finish()
    }
}
