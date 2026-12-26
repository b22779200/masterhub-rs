//! Multi-Action sequences and recorded macros built on top of `hub-actions`.
//!
//! - [`ActionSequence`]: a flat list of actions and millisecond delays bound to one key.
//! - [`RecordedMacro`]: an editable recording (action + delay before it) stored as JSON.
//! - [`SequenceRunner`]: plays a sequence, stops at once on cancel or disconnect, and
//!   never leaves a hotkey held down.
//!
//! Pure Rust with no OS calls: all side effects go through `hub_actions::ActionBackend`.

mod export;
mod model;
mod runner;

pub use export::scrub_user_paths;
pub use model::{
    ActionSequence, MacroStep, RecordedMacro, SequenceStep, Snippet, MACRO_SCHEMA_VERSION,
    MAX_DELAY_MS, MAX_EXPANDED_STEPS, MAX_NESTING, MAX_ROUNDS, MAX_SEQUENCE_STEPS, MAX_STEPS,
    MAX_TOTAL_DELAY_MS,
};
pub use runner::{
    CancelReason, CancelToken, RealTimeWaiter, RunStatus, RunSummary, SequenceRunner, Waiter,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum MacroError {
    #[error("delay of {actual} ms at step {index} exceeds the {max} ms limit")]
    DelayTooLong { index: usize, actual: u64, max: u64 },
    #[error("{actual} steps exceed the limit of {max}")]
    TooManySteps { actual: usize, max: usize },
    #[error("total delay of {actual} ms exceeds the {max} ms limit")]
    TotalDelayTooLong { actual: u64, max: u64 },
    #[error("step {0} is not possible here")]
    BadStep(usize),
    #[error("a part of this sequence is not in the library any more")]
    NoSuchPart,
    #[error("no step at index {0}")]
    NoSuchStep(usize),
    #[error("unsupported macro schema version {0}")]
    UnsupportedSchema(u32),
    #[error("blocked pending import consent: {0}")]
    ConsentRequired(String),
    #[error("macro json error: {0}")]
    Json(#[from] serde_json::Error),
}
