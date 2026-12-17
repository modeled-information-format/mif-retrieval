//! Problem types of ingest.

use mif_ontology::OntologyError;
use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};
use mif_retrieval_core::CoreError;

/// Why a document, or a whole corpus, is not indexed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum IngestError {
    /// The document could not be parsed.
    #[error(transparent)]
    Unreadable(#[from] CoreError),
    /// The document is not a valid MIF document.
    #[error("'{path}' is not a valid MIF document: {reason}")]
    Invalid {
        /// Bundle-relative path of the document.
        path: String,
        /// What the validator reported.
        reason: String,
    },
    /// The document holds personal data and `pii.block` is on.
    #[error("'{path}' is left out because it holds personal data ({count} findings)")]
    PersonalData {
        /// Bundle-relative path of the document.
        path: String,
        /// The number of findings.
        count: usize,
    },
    /// No scope rule covers the document and there is no default.
    #[error("'{path}' is left out because no scope rule matches it and there is no default scope")]
    NoScope {
        /// Bundle-relative path of the document.
        path: String,
    },
    /// The scope rules cannot be used.
    #[error("cannot use the scope rules in '{name}': {reason}")]
    Scopes {
        /// The file.
        name: String,
        /// What is wrong with it.
        reason: String,
    },
    /// The ontology definitions cannot be used.
    #[error(transparent)]
    Ontology(#[from] OntologyError),
}

impl ToProblem for IngestError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title) = match self {
            Self::Unreadable(error) => return error.to_problem(),
            Self::Ontology(error) => return error.to_problem(),
            Self::NoScope { .. } => ("no-scope", "No scope rule matches"),
            Self::Scopes { .. } => ("invalid-scopes", "Invalid scope rules"),
            Self::Invalid { .. } => ("invalid-mif", "Invalid MIF document"),
            Self::PersonalData { .. } => ("personal-data", "Document holds personal data"),
        };
        ProblemMeta {
            slug,
            version: "v1",
            title,
            status: 422,
            exit_code: 2,
        }
        .into_details(env!("CARGO_PKG_NAME"), self.to_string())
    }
}
