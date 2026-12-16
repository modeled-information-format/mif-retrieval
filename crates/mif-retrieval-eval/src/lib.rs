//! The evaluation harness of `mif-retrieval`.
//!
//! [`Corpus`] reads a MIF vault, from a folder or from a Git commit, and
//! resolves the edges its documents author. [`generate`] walks those edges and
//! fills six question templates, giving the gold set ([`GoldItem`]) every
//! later stage is measured on. Later tasks of the concept plan
//! (`docs/specs/graph-rag/tasks.md`) add the arms, metrics, and gates.

mod bm25;
mod config;
mod corpus;
mod error;
mod generate;
mod gold;
mod graph;
mod review;
mod split;
mod templates;

pub use bm25::{Bm25, Hit, estimate_tokens};
pub use config::{AllowList, CorpusRules, EdgeRule, GoldLock, LockedCorpus};
pub use corpus::{Corpus, CorpusDoc};
pub use error::EvalError;
pub use generate::{Generated, TemplateCount, generate};
pub use gold::{
    EntityLink, GoldItem, PathEdge, QuestionType, Review, Split, Template, read_gold, to_jsonl,
};
pub use review::{
    ACCEPTED_PERCENT, REJECTED_PERCENT, ReviewRecord, ReviewStatus, SAMPLE_SIZE, Tally,
    apply_reviews, mark_stale, read_reviews, reviews_to_jsonl,
};
pub use split::assign_splits;
