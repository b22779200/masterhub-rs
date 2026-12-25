use super::client::StreamlabsClient;
use super::line::{encode_streamlabs_line, StreamlabsLineDecoder};
use crate::pipe::PipeLink;
use crate::{ConnectionError, IntegrationPlugin, Secret, SecretKey};

/// What goes over the pipe: the messages of a [`StreamlabsClient`], one in each line.
pub struct StreamlabsLink {
    client: StreamlabsClient,
    decoder: StreamlabsLineDecoder,
}

impl StreamlabsLink {
    pub(crate) fn new(client: StreamlabsClient) -> Self {
        Self {
            client,
            decoder: StreamlabsLineDecoder::new(),
        }
    }
}

impl PipeLink for StreamlabsLink {
    type Client = StreamlabsClient;
    const NAMES: &'static [&'static str] = &["slobs"];
    const TOKEN: SecretKey = SecretKey::StreamlabsToken;

    fn client(&self) -> &StreamlabsClient {
        &self.client
    }
    fn client_mut(&mut self) -> &mut StreamlabsClient {
        &mut self.client
    }
    fn set_token(&mut self, token: Option<Secret>) {
        self.client.set_token(token);
    }
    fn open_request(&self) -> Option<u64> {
        self.client.open_request()
    }

    fn opened(&mut self) {
        self.decoder = StreamlabsLineDecoder::new();
        self.client.opened();
    }

    fn receive(&mut self, bytes: &[u8]) -> Result<(), ConnectionError> {
        self.decoder.push(bytes);
        while let Some(line) = self.decoder.next_line()? {
            self.client.receive(&line)?;
        }
        Ok(())
    }

    fn closed(&mut self) {
        self.decoder = StreamlabsLineDecoder::new();
        self.client.closed(None);
    }

    fn take_outgoing(&mut self) -> Result<Vec<u8>, ConnectionError> {
        let mut bytes = Vec::new();
        while let Some(message) = self.client.next_outgoing() {
            bytes.extend(encode_streamlabs_line(&message)?);
        }
        Ok(bytes)
    }
}
