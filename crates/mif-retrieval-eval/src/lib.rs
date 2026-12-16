//! The evaluation harness of `mif-retrieval`.
//!
//! [`Corpus`] reads a MIF vault, from a folder or from a Git commit, and
//! resolves the edges its documents author. Later tasks of the concept plan
//! (`docs/specs/graph-rag/tasks.md`) add the arms, metrics, and gates.

mod corpus;
mod error;

pub use corpus::{Corpus, CorpusDoc};
pub use error::EvalError;
