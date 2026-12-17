//! The mif-retrieval pipeline.
//!
//! [`Searcher`] ranks the documents that a principal may see for a question,
//! by words and by meaning, among those that hold at an instant
//! ([`date_expression`]), and reranks the best when configured ([`Reranking`]).
//! Routing, the graph, context assembly, and claim checks are added by later tasks of the concept plan
//! (`docs/specs/graph-rag/tasks.md`).

mod dates;
mod error;
mod hybrid;
mod rerank;

pub use dates::date_expression;
pub use error::PipelineError;
pub use hybrid::{Candidate, DEPTH, Factors, Found, Mode, Query, Searcher};
pub use rerank::{Reranked, Reranking};
