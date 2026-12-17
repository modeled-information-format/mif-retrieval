//! Problem types of the pipeline.

use mif_problem::{ProblemDetails, ToProblem};
use mif_retrieval_models::ModelError;
use mif_retrieval_store::StoreError;

/// An error from the pipeline.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PipelineError {
    /// The index failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A search model failed.
    #[error(transparent)]
    Model(#[from] ModelError),
}

impl ToProblem for PipelineError {
    fn to_problem(&self) -> ProblemDetails {
        match self {
            Self::Store(error) => error.to_problem(),
            Self::Model(error) => error.to_problem(),
        }
    }
}
