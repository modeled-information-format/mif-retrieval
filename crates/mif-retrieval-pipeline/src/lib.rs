//! The mif-retrieval pipeline.
//!
//! [`Searcher`] ranks the documents that a principal may see for a question,
//! by words and by meaning, among those that hold at an instant
//! ([`date_expression`]), and reranks the best when configured ([`Reranking`]).
//! Where [`Routing`] says so for a question's [`Route`], the graph that the
//! documents make with their relationships is a third ranking ([`Walk`]).

mod dates;
mod error;
mod hybrid;
mod links;
mod rerank;
mod route;
mod support;

pub use dates::date_expression;
pub use error::PipelineError;
pub use hybrid::{Candidate, DEPTH, Factors, Found, Mode, Query, Searcher, Trace};
pub use links::Link;
pub use rerank::{Reranked, Reranking};
pub use route::{Plan, Route, Routing, Walk};
