//! Problem types of the pipeline.

use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};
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
    /// The routing cannot be used.
    #[error("invalid routing: {0}")]
    Routing(String),
    /// A search model failed.
    #[error(transparent)]
    Model(#[from] ModelError),
}

impl PipelineError {
    /// The stage that failed.
    pub const fn stage(&self) -> Stage {
        match self {
            Self::Store { stage, .. } => *stage,
            Self::Routing(_) => Stage::Understand,
            Self::Model(_) => Stage::Embed,
        }
    }
}

impl ToProblem for PipelineError {
    fn to_problem(&self) -> ProblemDetails {
        match self {
            Self::Store { error, .. } => error.to_problem(),
            Self::Routing(_) => ProblemMeta {
                slug: "invalid-routing",
                version: "v1",
                title: "Invalid routing",
                status: 400,
                exit_code: 2,
            }
            .into_details(env!("CARGO_PKG_NAME"), self.to_string()),
            Self::Model(error) => error.to_problem(),
        }
    }
}
