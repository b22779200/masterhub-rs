//! Named pipes of desktop apps on this computer, without threads or an async runtime.

mod local;
mod runner;

pub use local::LocalPipes;
pub(crate) use runner::PipeLink;
pub use runner::{DiscordPipeRunner, PipeTimeouts, StreamlabsPipeRunner};

use std::io::{self, Read, Write};

/// An open pipe that never waits: with nothing to read, or no room to write, it returns
/// [`io::ErrorKind::WouldBlock`]. Reading `Ok(0)` means that the other side is gone.
pub trait PipeStream: Read + Write + Send {}

impl<T: Read + Write + Send + ?Sized> PipeStream for T {}

/// Opens pipes by their name, for example `discord-ipc-0`. Tests replace it, so they need
/// neither Windows nor the desktop apps.
pub trait PipeConnector: Send {
    /// Must return at once. [`io::ErrorKind::NotFound`] means that nobody offers this pipe,
    /// [`io::ErrorKind::ResourceBusy`] that it is worth trying again in a moment.
    fn open(&mut self, name: &str) -> io::Result<Box<dyn PipeStream>>;
}
