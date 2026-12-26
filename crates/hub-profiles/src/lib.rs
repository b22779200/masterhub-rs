//! Sharing profiles between people: a review before an import, and a check before an export.
//!
//! Import, in three steps that cannot be skipped or swapped:
//!
//! 1. [`ProfileImportInspector::inspect`] reads the JSON, brings it to the current schema and
//!    works out the risk of every key from its actions. Consent flags in the file are ignored.
//! 2. The caller shows the [`ImportReviewReport`] once and asks. [`PendingImport::finish`]
//!    takes the answer as a [`ConsentDecision`]. Until then no profile can be reached.
//! 3. [`ApprovedImport::merge_into`] adds the profiles to a copy of the user's configuration.
//!
//! Export: [`export_verified_clean`] runs the sanitisers of the other crates, then one last
//! scan of the finished file.
//!
//! No file, network or operating system access. The caller reads, asks and saves.

mod describe;
mod export;
mod inspect;
mod merge;
mod refs;
mod risk;
mod scan;
mod schema;
mod text;

pub use export::{export_verified_clean, CleanupReport, ExportError, VerifiedExport};
pub use inspect::{
    ApprovedImport, ConsentDecision, ConsentItem, IgnoredItem, IgnoredReason, ImportReviewReport,
    PendingImport, Place, ProfileImportInspector, DEFAULT_MAX_IMPORT_BYTES,
};
pub use merge::{ConflictPolicy, MergeOutcome, MergeResult, MergedProfile};
pub use risk::{RiskKind, RiskyAction};
pub use scan::ScanCounts;
pub use schema::{migrate_to_current, CURRENT_SCHEMA_VERSION, MAX_IMPORT_PROFILES};
pub use text::LocalizedText;

use thiserror::Error;

/// Why a file cannot be imported. Holds no text from the file.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImportError {
    #[error("the file has {actual} bytes, more than the limit of {max}")]
    TooLarge { actual: usize, max: usize },
    #[error("the file is not valid JSON (line {line}, column {column})")]
    InvalidJson { line: usize, column: usize },
    #[error("the file has no usable schema_version")]
    MissingSchemaVersion,
    #[error("the file uses schema version {found}, this program knows up to {supported}")]
    NewerSchemaVersion { found: u64, supported: u32 },
    #[error("the file is JSON, but not a profile this program can read")]
    InvalidStructure,
    #[error("the file has no profile in it")]
    NoProfiles,
    #[error("the file has {actual} profiles, more than the limit of {max}")]
    TooManyProfiles { actual: usize, max: usize },
    #[error("the decision names item {0}, which is not in the review")]
    UnknownItem(usize),
}

impl ImportError {
    /// What to tell the user.
    pub fn message(&self) -> LocalizedText {
        match self {
            Self::TooLarge { max, .. } => LocalizedText::each(|tongue| {
                let zh = "這個檔案太大，超過 {0} KB 的上限，沒有匯入。";
                let en = "This file is over the {0} KB limit. Nothing was imported.";
                tongue.say(zh, en, &[&(max / 1024)])
            }),
            Self::InvalidJson { line, column } => LocalizedText::each(|tongue| {
                let zh = "這個檔案不完整或已損壞（第 {0} 行第 {1} 字），沒有匯入。";
                let en = "This file is incomplete or damaged (line {0}, column {1}). Nothing was imported.";
                tongue.say(zh, en, &[line, column])
            }),
            Self::NewerSchemaVersion { .. } => LocalizedText::new(
                "這個檔案來自較新的版本，請先更新程式再匯入。",
                "This file comes from a newer version. Update this program, then import it again.",
            ),
            Self::MissingSchemaVersion | Self::InvalidStructure => LocalizedText::new(
                "這不是本程式看得懂的設定檔，沒有匯入。",
                "This is not a profile file that this program can read. Nothing was imported.",
            ),
            Self::NoProfiles => LocalizedText::new(
                "這個檔案裡沒有任何設定頁。",
                "There is no profile in this file.",
            ),
            Self::TooManyProfiles { max, .. } => LocalizedText::each(|tongue| {
                let zh = "這個檔案的設定頁超過 {0} 個，沒有匯入。";
                let en = "This file has more than {0} profiles. Nothing was imported.";
                tongue.say(zh, en, &[max])
            }),
            Self::UnknownItem(_) => LocalizedText::new(
                "選擇的項目和審查清單對不上，請重新匯入一次。",
                "The selection does not match the review. Please import the file again.",
            ),
        }
    }
}
