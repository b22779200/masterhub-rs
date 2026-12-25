//! What the background program needs around itself on a user's computer. Nothing here asks
//! for administrator rights.
//!
//! - [`SingleInstanceGuard`]: only one copy runs, so two do not fight over the USB device.
//! - [`AutostartManager`]: starts it when the user signs in, through the user's own `Run`
//!   key. The registry sits behind [`RegistryBackend`], so tests never touch the real one.
//! - [`DiagnosticReport`]: facts for a bug report. It has no field that could hold a free
//!   text, so there is nothing in it to clean up.

mod autostart;
mod command_line;
mod diagnostics;
mod instance;
mod registry;

pub use autostart::{AutostartError, AutostartManager, AutostartStatus, DAEMON_ARGS, VALUE_NAME};
pub use diagnostics::{
    ConfigSummary, DiagnosticReport, ModuleSummary, OfficialSoftware, RiskSummary,
};
pub use instance::{InstanceError, SingleInstanceGuard, DAEMON_INSTANCE_NAME};
pub use registry::{HkcuRunKey, MemoryRegistry, RegistryBackend, RegistryError};
