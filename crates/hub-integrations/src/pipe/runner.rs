use super::{LocalPipes, PipeConnector, PipeStream};
use crate::streamlabs::StreamlabsLink;
use crate::timed::{self, Waiter};
use crate::{
    ActionId, ActionResult, ConnectionError, ConnectionState, Diagnostics, DiscordIpc,
    DiscordRpcClient, IntegrationAction, IntegrationError, IntegrationPlugin, Secret, SecretKey,
    SecretStore, SecretStoreError, StreamlabsClient,
};
use std::collections::VecDeque;
use std::fmt;
use std::io::ErrorKind;
use std::time::{Duration, Instant};

const READ_CHUNK_BYTES: usize = 16 * 1024;

/// Keeps a flood of messages from holding the caller in one [`PipeRunner::poll`].
const MAX_READS_PER_POLL: usize = 256;

/// The bytes on the pipe of one service, around the client that knows its messages.
pub trait PipeLink {
    type Client: IntegrationPlugin;
    /// Where the desktop app may listen, in the order to try.
    const NAMES: &'static [&'static str];
    const TOKEN: SecretKey;

    fn client(&self) -> &Self::Client;
    fn client_mut(&mut self) -> &mut Self::Client;
    fn set_token(&mut self, token: Option<Secret>);
    fn open_request(&self) -> Option<u64>;

    fn opened(&mut self);
    fn receive(&mut self, bytes: &[u8]) -> Result<(), ConnectionError>;
    fn closed(&mut self);
    fn take_outgoing(&mut self) -> Result<Vec<u8>, ConnectionError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeTimeouts {
    /// From looking for the pipe to an accepted token.
    pub connect: Duration,
    /// For each answer after that.
    pub reply: Duration,
    /// How long [`PipeRunner::run`] waits for something that the app accepted and goes on
    /// with by itself. Starting a stream can take long and may ask the user something first.
    pub background: Duration,
}

impl Default for PipeTimeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(5),
            reply: Duration::from_secs(5),
            background: Duration::from_secs(30),
        }
    }
}

/// Connects a client to the desktop app of its service, over the app's named pipe.
///
/// It has no thread of its own. The caller either uses [`run`](Self::run) and waits, or
/// [`execute`](Self::execute) and then [`poll`](Self::poll) now and then. After an error the
/// connection is closed; [`connect`](Self::connect) opens a new one. Do not do that by itself
/// while the state is [`ConnectionState::AuthFailed`], because only a new token helps then.
pub struct PipeRunner<L: PipeLink> {
    connector: Box<dyn PipeConnector>,
    timeouts: PipeTimeouts,
    link: L,
    pipe: Option<Box<dyn PipeStream>>,
    results: VecDeque<ActionResult>,
    /// The request the app has to answer next, and since when.
    waiting: Option<(u64, Instant)>,
    last_error: Option<ConnectionError>,
}

/// For the desktop app of Discord. Keep it connected: Discord takes back voice settings when
/// the program that made them goes away.
pub type DiscordPipeRunner = PipeRunner<DiscordIpc>;

/// For Streamlabs Desktop. The local pipe needs no token.
pub type StreamlabsPipeRunner = PipeRunner<StreamlabsLink>;

impl PipeRunner<DiscordIpc> {
    /// `application_id` is the public number of an application in the Discord developer portal.
    pub fn new(application_id: &str, token: Option<Secret>) -> Result<Self, IntegrationError> {
        let link = DiscordIpc::new(application_id, DiscordRpcClient::new(token))?;
        Ok(Self::with_link(link))
    }
}

impl PipeRunner<StreamlabsLink> {
    pub fn new(token: Option<Secret>) -> Self {
        Self::with_link(StreamlabsLink::new(StreamlabsClient::new(token)))
    }
}

impl<L: PipeLink> PipeRunner<L> {
    fn with_link(link: L) -> Self {
        Self {
            connector: Box::new(LocalPipes),
            timeouts: PipeTimeouts::default(),
            link,
            pipe: None,
            results: VecDeque::new(),
            waiting: None,
            last_error: None,
        }
    }

    pub fn with_timeouts(mut self, timeouts: PipeTimeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// Replaces [`LocalPipes`].
    pub fn with_connector(mut self, connector: Box<dyn PipeConnector>) -> Self {
        self.connector = connector;
        self
    }

    /// Takes effect on the next connection.
    pub fn set_token(&mut self, token: Option<Secret>) {
        self.link.set_token(token);
    }

    /// Takes the token of this service from the store, or none if there is none.
    pub fn load_token(&mut self, store: &dyn SecretStore) -> Result<(), SecretStoreError> {
        self.set_token(store.read(L::TOKEN)?);
        Ok(())
    }

    pub fn state(&self) -> ConnectionState {
        self.link.client().state()
    }

    /// Safe to log or attach to a bug report.
    pub fn diagnostics(&self) -> Diagnostics {
        let mut diagnostics = self.link.client().diagnostics();
        if let Some(error) = &self.last_error {
            diagnostics.last_error = Some(error.to_string());
        }
        diagnostics
    }

    /// Opens a new connection and returns once the app is ready for actions.
    pub fn connect(&mut self) -> Result<(), ConnectionError> {
        self.disconnect();
        self.last_error = None;
        let deadline = Instant::now() + self.timeouts.connect;
        match self.open_pipe(deadline) {
            Ok(pipe) => self.pipe = Some(pipe),
            Err(error) => {
                self.last_error = Some(error.clone());
                return Err(error);
            }
        }
        self.link.opened();
        while self.state() != ConnectionState::Ready {
            let is_silent = !self.step(deadline)?;
            // The time also limits an app that keeps talking but never gets to the point.
            let is_late = is_silent || Instant::now() >= deadline;
            if is_late && self.state() != ConnectionState::Ready {
                return Err(self.give_up(ConnectionError::TimedOut));
            }
        }
        Ok(())
    }

    /// Every unfinished action is reported as lost.
    pub fn disconnect(&mut self) {
        self.waiting = None;
        self.pipe = None;
        self.link.closed();
    }

    /// Sends an action, or lines it up behind the ones before it. Its outcome comes later from
    /// [`next_result`](Self::next_result), also when the connection breaks right here.
    pub fn execute(&mut self, action: &IntegrationAction) -> Result<ActionId, IntegrationError> {
        let id = self.link.client_mut().execute(action)?;
        self.note_waiting();
        // A failure is recorded and ends the action, so the caller hears of it once.
        let _ = self.flush();
        Ok(id)
    }

    /// Handles what has arrived, and waits up to `wait` if that is nothing yet.
    ///
    /// Notices here that the app stopped answering, so call it at least about once a second.
    pub fn poll(&mut self, wait: Duration) -> Result<(), ConnectionError> {
        let started = Instant::now();
        let mut deadline = started + wait;
        for _ in 0..MAX_READS_PER_POLL {
            if !self.step(deadline)? {
                break;
            }
            deadline = started;
        }
        match &self.waiting {
            Some((_, since)) if since.elapsed() >= self.timeouts.reply => {
                Err(self.give_up(ConnectionError::TimedOut))
            }
            _ => Ok(()),
        }
    }

    /// Outcomes of actions started with [`execute`](Self::execute), in order.
    pub fn next_result(&mut self) -> Option<ActionResult> {
        self.collect_results();
        self.results.pop_front()
    }

    /// Runs one action and waits for its outcome.
    ///
    /// When the app accepted it but takes longer than [`PipeTimeouts::background`], this
    /// returns [`ConnectionError::TimedOut`], the connection stays open, and the outcome comes
    /// later from [`next_result`](Self::next_result).
    pub fn run(&mut self, action: &IntegrationAction) -> Result<(), ConnectionError> {
        let id = self.execute(action)?;
        let wait = self.timeouts.reply.min(self.timeouts.background);
        let mut in_background: Option<Instant> = None;
        loop {
            if let Some(result) = self.take_result(id) {
                return Ok(result?);
            }
            if self.waiting.is_some() {
                in_background = None;
            } else {
                let since = in_background.get_or_insert_with(Instant::now);
                if since.elapsed() >= self.timeouts.background {
                    return Err(ConnectionError::TimedOut);
                }
            }
            if let Err(error) = self.poll(wait) {
                // Already told by the error.
                self.take_result(id);
                return Err(error);
            }
        }
    }

    /// Starts the clock when a new request goes out. Unrelated messages do not reset it.
    fn note_waiting(&mut self) {
        match (self.link.open_request(), &self.waiting) {
            (Some(open), Some((noted, _))) if open == *noted => {}
            (open, _) => self.waiting = open.map(|id| (id, Instant::now())),
        }
    }

    fn collect_results(&mut self) {
        while let Some(result) = self.link.client_mut().next_result() {
            self.results.push_back(result);
        }
    }

    fn take_result(&mut self, id: ActionId) -> Option<Result<(), IntegrationError>> {
        self.collect_results();
        let at = self.results.iter().position(|result| result.id == id)?;
        self.results.remove(at).map(|result| result.result)
    }

    /// Takes the first pipe that opens, and waits only while one of them is busy.
    fn open_pipe(&mut self, deadline: Instant) -> Result<Box<dyn PipeStream>, ConnectionError> {
        let mut waiter = Waiter::new(deadline);
        loop {
            let mut worst = ConnectionError::NotRunning;
            for name in L::NAMES {
                match self.connector.open(name).map_err(|error| error.kind()) {
                    Ok(pipe) => return Ok(pipe),
                    Err(ErrorKind::NotFound) => {}
                    Err(ErrorKind::ResourceBusy) => worst = ConnectionError::TimedOut,
                    // For example the Discord of another user. Ours may have a later number.
                    Err(kind) if worst == ConnectionError::NotRunning => {
                        worst = ConnectionError::Network(kind);
                    }
                    Err(_) => {}
                }
            }
            if worst != ConnectionError::TimedOut || !waiter.pause() {
                return Err(worst);
            }
        }
    }

    fn flush(&mut self) -> Result<(), ConnectionError> {
        let deadline = Instant::now() + self.timeouts.reply;
        let sent = self.link.take_outgoing().and_then(|bytes| {
            let pipe = self.pipe.as_mut().ok_or(ConnectionError::NotConnected)?;
            timed::write(pipe.as_mut(), &bytes, deadline)
        });
        sent.map_err(|error| self.give_up(error))
    }

    /// Handles one piece of what arrives. Returns `false` if none came before the deadline.
    fn step(&mut self, deadline: Instant) -> Result<bool, ConnectionError> {
        if self.pipe.is_none() {
            return Err(ConnectionError::NotConnected);
        }
        self.flush()?;
        let pipe = self.pipe.as_mut().ok_or(ConnectionError::NotConnected)?;
        let mut chunk = [0; READ_CHUNK_BYTES];
        let arrived = match timed::read(pipe.as_mut(), &mut chunk, deadline) {
            Ok(None) => return Ok(false),
            Ok(Some(0)) => Err(ConnectionError::Closed(None)),
            Ok(Some(count)) => self.link.receive(&chunk[..count]),
            Err(error) => Err(error),
        };
        arrived.map_err(|error| self.give_up(error))?;
        self.note_waiting();
        self.flush()?;
        Ok(true)
    }

    /// Records why the connection ends and returns the reason.
    fn give_up(&mut self, error: ConnectionError) -> ConnectionError {
        self.disconnect();
        self.last_error = Some(error.clone());
        error
    }
}

/// Shows neither the token nor any text of the service.
impl<L: PipeLink> fmt::Debug for PipeRunner<L> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PipeRunner")
            .field("diagnostics", &self.diagnostics())
            .finish_non_exhaustive()
    }
}
