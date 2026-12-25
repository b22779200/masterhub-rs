use super::{PipeConnector, PipeStream};
use std::io;

/// The named pipes of this Windows computer. On other systems nothing can be opened.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalPipes;

impl PipeConnector for LocalPipes {
    fn open(&mut self, name: &str) -> io::Result<Box<dyn PipeStream>> {
        // Anything else could lead to a pipe on another computer or to a file.
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        platform::open(name)
    }
}

#[cfg(windows)]
mod platform {
    use super::PipeStream;
    use std::fs::File;
    use std::io::{self, ErrorKind, Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{
        ERROR_BROKEN_PIPE, ERROR_PIPE_BUSY, ERROR_PIPE_NOT_CONNECTED, HANDLE,
    };
    use windows::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
    use windows::Win32::System::Pipes::{PeekNamedPipe, SetNamedPipeHandleState, PIPE_NOWAIT};

    struct Pipe(File);

    pub(super) fn open(name: &str) -> io::Result<Box<dyn PipeStream>> {
        let file = File::options()
            .read(true)
            .write(true)
            // The program behind the pipe may learn who we are, but not act as us.
            .security_qos_flags(SECURITY_IDENTIFICATION.0)
            .open(format!(r"\\.\pipe\{name}"))
            .map_err(|error| match error.raw_os_error() {
                Some(code) if code == ERROR_PIPE_BUSY.0 as i32 => ErrorKind::ResourceBusy.into(),
                _ => error,
            })?;
        let pipe = Pipe(file);
        // Without this a program that does not read could hold up `write` for ever.
        let mode = PIPE_NOWAIT;
        // SAFETY: The handle is open, and `mode` outlives the call.
        unsafe { SetNamedPipeHandleState(pipe.handle(), Some(&mode), None, None) }?;
        Ok(Box::new(pipe))
    }

    impl Pipe {
        fn handle(&self) -> HANDLE {
            HANDLE(self.0.as_raw_handle())
        }
    }

    impl Read for Pipe {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            // The standard library reports an empty pipe in this mode like a closed one, so
            // ask first and read only what is there. Nobody else reads from this handle.
            let mut waiting = 0;
            // SAFETY: The handle is open, and `waiting` outlives the call.
            let peeked =
                unsafe { PeekNamedPipe(self.handle(), None, 0, None, Some(&mut waiting), None) };
            match peeked {
                Ok(()) if waiting == 0 => Err(ErrorKind::WouldBlock.into()),
                Ok(()) => {
                    let count = buffer.len().min(waiting as usize);
                    self.0.read(&mut buffer[..count])
                }
                Err(error)
                    if [ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED]
                        .iter()
                        .any(|gone| error.code() == gone.to_hresult()) =>
                {
                    Ok(0)
                }
                Err(error) => Err(error.into()),
            }
        }
    }

    impl Write for Pipe {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            match self.0.write(bytes) {
                // How a full pipe answers in this mode.
                Ok(0) if !bytes.is_empty() => Err(ErrorKind::WouldBlock.into()),
                result => result,
            }
        }

        /// Written bytes are in the pipe already. Waiting until they are read could take for
        /// ever.
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::PipeStream;
    use std::io;

    pub(super) fn open(_: &str) -> io::Result<Box<dyn PipeStream>> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_are_opened() {
        for bad in ["", r"..\x", r"\\server\pipe\x", "a/b", "a b", "a.b", "管道"] {
            let refused = LocalPipes.open(bad).err().unwrap();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidInput, "{bad}");
        }
        let missing = LocalPipes.open("masterhub-rs-no-such-pipe").err().unwrap();
        let expected = if cfg!(windows) {
            io::ErrorKind::NotFound
        } else {
            io::ErrorKind::Unsupported
        };
        assert_eq!(missing.kind(), expected);
    }
}
