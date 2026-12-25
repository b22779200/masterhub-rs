//! Transport-free third-party plugin contracts. This crate neither loads code nor grants OS access.
mod manifest;
mod protocol;

pub use manifest::*;
pub use protocol::*;

/// Errors deliberately contain no untrusted text, file paths, or JSON parser diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginError {
    TooLarge,
    InvalidJson,
    InvalidManifest,
    UnsupportedApi,
    InvalidId,
    TooManyActions,
    DuplicateId,
    SafetyMismatch,
    ApprovalRequired,
    UnknownAction,
    InvalidMessage,
    UnexpectedResponse,
    TooManyPending,
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "plugin contract error: {self:?}")
    }
}

impl std::error::Error for PluginError {}
