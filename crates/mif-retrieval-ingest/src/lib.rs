//! Reading, sanitizing, personal-data scan, scope assignment, extraction, contextual headers, and entity linking for mif-retrieval.
//!
//! [`Reader::read`] turns one Markdown file into a validated, sanitized
//! document. The rest is added by later tasks of the concept plan
//! (`docs/specs/graph-rag/tasks.md`).

mod error;
mod personal;
mod read;
mod report;
mod sanitize;

pub use error::IngestError;
pub use personal::{Finding, FindingKind, scan_personal_data};
pub use read::{PersonalDataCheck, Reader};
pub use report::{BuildReport, Cleaned, Flagged, Skipped};
pub use sanitize::{sanitize, strip_invisible};
