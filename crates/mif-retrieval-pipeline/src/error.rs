//! Problem types of the pipeline.

use mif_problem::{ProblemDetails, ToProblem};
use mif_retrieval_core::Stage;
use mif_retrieval_models::ModelError;
use mif_retrieval_store::StoreError;

/// An error from the pipeline.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PipelineError {
    /// The index failed.
    #[error("{error}")]
    Store {
        /// What it was read for.
        stage: Stage,
        /// Why it failed.
        #[source]
        error: StoreError,
    },
    /// A search model failed.
    #[error(transparent)]
    Model(#[from] ModelError),
}

impl PipelineError {
    /// The stage that failed.
    pub const fn stage(&self) -> Stage {
        match self {
            Self::Store { stage, .. } => *stage,
            Self::Model(_) => Stage::Embed,
        }
    }
}

impl ToProblem for PipelineError {
    fn to_problem(&self) -> ProblemDetails {
        match self {
            Self::Store { error, .. } => error.to_problem(),
            Self::Model(error) => error.to_problem(),
        }
    }
}
