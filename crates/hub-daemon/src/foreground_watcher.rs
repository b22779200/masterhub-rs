//! One bounded-state, interruptible polling thread; no foreground history or event queue.
use std::io;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub(crate) struct ForegroundWatcher {
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl ForegroundWatcher {
    pub(crate) fn start(
        mut probe: impl FnMut() -> Option<String> + Send + 'static,
        mut changed: impl FnMut(Option<&str>) + Send + 'static,
    ) -> io::Result<Self> {
        let (stop, receiver) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("foreground-watcher".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                let mut previous = None;
                loop {
                    let current = probe();
                    if current != previous {
                        changed(current.as_deref());
                        previous = current;
                    }
                    if receiver.recv_timeout(Duration::from_millis(300))
                        != Err(mpsc::RecvTimeoutError::Timeout)
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    pub(crate) fn is_active(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }
}

impl Drop for ForegroundWatcher {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emits_only_changes_including_lost_foreground_and_joins_on_stop() {
        let mut names = [Some("a.exe"), Some("a.exe"), Some("b.exe"), None].into_iter();
        let (send, receive) = mpsc::channel();
        let watcher = ForegroundWatcher::start(
            move || names.next().flatten().map(str::to_owned),
            move |name| {
                send.send(name.map(str::to_owned)).unwrap();
            },
        )
        .unwrap();
        assert_eq!(
            receive
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .as_deref(),
            Some("a.exe")
        );
        assert_eq!(
            receive
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .as_deref(),
            Some("b.exe")
        );
        assert_eq!(receive.recv_timeout(Duration::from_secs(3)).unwrap(), None);
        drop(watcher);
        assert!(matches!(receive.recv(), Err(mpsc::RecvError)));
    }
}
