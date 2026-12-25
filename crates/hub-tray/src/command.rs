/// What a click in the menu asks the engine to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    /// Start the settings page or bring it to the front. The address is always this computer.
    OpenConsole {
        url: String,
    },
    SelectProfile {
        id: String,
    },
    Pause,
    Resume,
    /// Let go of every held key, then end the program.
    Shutdown,
}

/// The parts of the daemon a [`TrayCommand`] needs.
///
/// Nothing is returned here: the outcome shows in the next [`crate::TrayState`].
pub trait TrayEngine {
    fn open_console(&mut self, url: &str);
    fn select_profile(&mut self, id: &str);
    fn set_paused(&mut self, paused: bool);
    /// Sends the release of every key that is still held down.
    fn release_all_held(&mut self);
    fn exit(&mut self);
}

impl TrayCommand {
    /// Carries the command out. Keys are released before control stops, so none stays stuck.
    pub fn run(&self, engine: &mut dyn TrayEngine) {
        match self {
            Self::OpenConsole { url } => engine.open_console(url),
            Self::SelectProfile { id } => engine.select_profile(id),
            Self::Pause => {
                // Paused first, so no new key can go down after the release.
                engine.set_paused(true);
                engine.release_all_held();
            }
            Self::Resume => engine.set_paused(false),
            Self::Shutdown => {
                engine.set_paused(true);
                engine.release_all_held();
                engine.exit();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder(Vec<String>);

    impl TrayEngine for Recorder {
        fn open_console(&mut self, url: &str) {
            self.0.push(format!("open {url}"));
        }
        fn select_profile(&mut self, id: &str) {
            self.0.push(format!("select {id}"));
        }
        fn set_paused(&mut self, paused: bool) {
            self.0.push(format!("paused {paused}"));
        }
        fn release_all_held(&mut self) {
            self.0.push("release".to_string());
        }
        fn exit(&mut self) {
            self.0.push("exit".to_string());
        }
    }

    #[test]
    fn keys_are_released_before_the_program_pauses_or_ends() {
        let cases: [(TrayCommand, &[&str]); 5] = [
            (TrayCommand::Shutdown, &["paused true", "release", "exit"]),
            (TrayCommand::Pause, &["paused true", "release"]),
            (TrayCommand::Resume, &["paused false"]),
            (
                TrayCommand::SelectProfile {
                    id: "game".to_string(),
                },
                &["select game"],
            ),
            (
                TrayCommand::OpenConsole {
                    url: "http://127.0.0.1:1".to_string(),
                },
                &["open http://127.0.0.1:1"],
            ),
        ];
        for (command, expected) in cases {
            let mut engine = Recorder::default();
            command.run(&mut engine);
            assert_eq!(engine.0, expected);
        }
    }
}
