use crate::menu::open_console;
use crate::{StatusSummary, TrayCommand, TrayMenu, TrayState};

/// What the platform layer has to show now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayUpdate {
    pub menu: TrayMenu,
    /// For the tooltip and the log.
    pub summary: StatusSummary,
}

/// Keeps the menu in step with the engine.
///
/// The engine alone decides what is true. A click only yields a command; the menu changes when
/// the engine reports its new state through [`update`](Self::update). The exception is
/// [`TrayCommand::Shutdown`], after which no other command is let through.
#[derive(Debug)]
pub struct TrayController {
    state: TrayState,
    is_shutting_down: bool,
}

impl TrayController {
    pub fn new(state: TrayState) -> Self {
        Self {
            state,
            is_shutting_down: false,
        }
    }

    /// The whole view, for when the tray icon is first shown or has to be drawn again.
    pub fn view(&self) -> TrayUpdate {
        let summary = self.state.summary(self.is_shutting_down);
        TrayUpdate {
            menu: TrayMenu::build(&self.state, &summary),
            summary,
        }
    }

    /// Takes the engine's current state. Returns `None` if the user would see no difference,
    /// so an open menu is not redrawn for nothing.
    pub fn update(&mut self, state: TrayState) -> Option<TrayUpdate> {
        if state == self.state {
            return None;
        }
        let before = self.view();
        self.state = state;
        Some(self.view()).filter(|after| *after != before)
    }

    /// Checks a clicked command and returns it if the engine should carry it out.
    ///
    /// A menu can stay open while things change, so a click may come too late: the profile is
    /// gone, control is paused already or the settings page has another port.
    pub fn activate(&mut self, command: &TrayCommand) -> Option<TrayCommand> {
        if self.is_shutting_down {
            return None;
        }
        match command {
            TrayCommand::OpenConsole { .. } => self.state.console_port.map(open_console),
            TrayCommand::SelectProfile { id } => {
                let is_known = self.state.profiles.iter().any(|profile| profile.id == *id);
                (is_known && *id != self.state.active_profile_id).then(|| command.clone())
            }
            TrayCommand::Pause => (!self.state.paused).then_some(TrayCommand::Pause),
            TrayCommand::Resume => self.state.paused.then_some(TrayCommand::Resume),
            TrayCommand::Shutdown => {
                self.is_shutting_down = true;
                Some(TrayCommand::Shutdown)
            }
        }
    }
}
