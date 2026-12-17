//! What a build tells its operator about the documents it read.

use mif_problem::ProblemDetails;
use serde::Serialize;

use crate::Finding;

/// The report of one build. It never holds the personal data
/// found, though a problem may quote another value that is not valid.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BuildReport {
    /// Documents that were not indexed, and why.
    pub skipped: Vec<Skipped>,
    /// Documents that hidden text was removed from.
    pub cleaned: Vec<Cleaned>,
    /// Documents that hold personal data, indexed or not.
    pub personal_data: Vec<Flagged>,
}

/// A document that was not indexed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    /// Bundle-relative path.
    pub path: String,
    /// The problem.
    pub problem: ProblemDetails,
}

/// A document that hidden text was removed from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cleaned {
    /// Bundle-relative path.
    pub path: String,
    /// The number of bytes removed.
    pub removed_bytes: usize,
}

/// A document that holds personal data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flagged {
    /// Bundle-relative path.
    pub path: String,
    /// Where, and of what kind.
    pub findings: Vec<Finding>,
}
