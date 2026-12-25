//! The tray icon's menu, without any window, WebView or operating system code.
//!
//! - [`TrayState`]: what the engine knows, filled in by the daemon.
//! - [`TrayController`]: turns a new state into a [`TrayMenu`] and a [`StatusSummary`], and
//!   checks a click against the state of that moment.
//! - [`TrayCommand`]: what a click asks for. [`TrayCommand::run`] carries it out on a
//!   [`TrayEngine`] and releases held keys before the program pauses or ends.
//!
//! A thin platform layer draws the [`TrayMenu`] and reports clicks. Labels are plain text: a
//! layer for Win32 menus has to double `&`, which marks a shortcut key there.

mod command;
mod controller;
mod menu;
mod state;
mod text;

pub use command::{TrayCommand, TrayEngine};
pub use controller::{TrayController, TrayUpdate};
pub use menu::{TrayMenu, TrayMenuItem, MAX_LISTED_PROFILES};
pub use state::{StatusSummary, TrayProfile, TrayState};
pub use text::Language;
