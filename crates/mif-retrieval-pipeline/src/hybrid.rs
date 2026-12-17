//! Hybrid retrieval: full-text and vector search, fused.

use std::collections::HashMap;

use mif_retrieval_core::{DocId, DocMeta, Instant, Principal, Stage, StageTimes};
use mif_retrieval_models::Embedder;
use mif_retrieval_store::{Filter, Hit, Index, PassageKey, StoreError};

use crate::{PipelineError, Reranked, Reranking, date_expression};

/// The constant of reciprocal rank fusion (RRF).
const RRF: f64 = 60.0;
/// The most documents a search returns.
pub const DEPTH: usize = 50;

/// How to search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// By words and by meaning, fused.
    #[default]
    Hybrid,
    /// By meaning alone; the score is the cosine.
    Semantic,
}

/// What to search for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// The question.
    pub text: String,
    /// How to search.
    pub mode: Mode,
    /// The instant the answer is for. Without one it is the instant a date
    /// expression in the question names, else that of the request.
    pub as_of: Option<Instant>,
    /// Whether to return documents that do not hold at that instant too.
    pub include_expired: bool,
    /// Namespaces to search, each with those below it; all when empty.
    pub namespaces: Vec<String>,
    /// Entity types to search; all when empty.
    pub entity_types: Vec<String>,
    /// Concept types to search; all when empty.
    pub concept_types: Vec<String>,
}

impl Query {
    fn instant(&self, now: Instant) -> Instant {
        self.as_of
            .or_else(|| date_expression(&self.text, now))
            .unwrap_or(now)
    }
}

/// What a search found.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The instant the documents were chosen for.
    pub as_of: Instant,
    /// The documents, best first, each once; at most [`DEPTH`].
    pub documents: Vec<Candidate>,
    /// Whether the first of them are in the order of a reranker.
    pub reranked: Reranked,
    /// How long each stage took.
    pub stages: StageTimes,
}

/// A document that may answer the question.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// The document.
    pub doc: DocId,
    /// Its passage in the search that ranked it higher; the closest in
    /// meaning when both ranked it the same.
    pub passage: PassageKey,
    /// The score that ranked it: the reranker's, or else the fused one, or the
    /// cosine of a search by meaning alone, each times the factors that are
    /// switched on. They cannot be compared.
    pub score: f64,
}

/// What besides relevance counts in the score of a document. Both are off
/// until phase 3 of the concept plan has measured them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Factors {
    /// Whether a document that has decayed ranks lower.
    pub freshness: bool,
    /// Whether a less trusted document ranks lower.
    pub trust: bool,
}

impl Factors {
    /// What to multiply the score of `doc` by at `at`.
    fn of(self, doc: &DocMeta, at: Instant) -> f64 {
        let freshness = doc
            .strength(at)
            .filter(|_| self.freshness)
            .map_or(1.0, |strength| 0.2_f64.mul_add(strength, 0.8));
        let trust = match doc.trust_level.as_deref() {
            _ if !self.trust => 1.0,
            Some("verified") => 1.0,
            Some("user_stated") => 0.95,
            Some("high_confidence") => 0.9,
            Some("low_confidence") => 0.5,
            Some("uncertain") => 0.3,
            // `moderate_confidence`, and what says nothing.
            _ => 0.75,
        };
        freshness * trust
    }
}

/// Searches an index with the model it was built with.
pub struct Searcher<'a> {
    index: &'a Index,
    embedder: &'a dyn Embedder,
    reranking: Option<&'a Reranking>,
    factors: Factors,
}

impl<'a> Searcher<'a> {
    /// A searcher of `index`.
    ///
    /// # Errors
    ///
    /// Fails when `index` was built with another model than `embedder`.
    pub fn new(index: &'a Index, embedder: &'a dyn Embedder) -> Result<Self, PipelineError> {
        let id = embedder.id();
        index
            .check_embedder(&id.repository, &id.revision, embedder.dims())
            .map_err(|error| PipelineError::Store {
                stage: Stage::Dense,
                error,
            })?;
        Ok(Self {
            index,
            embedder,
            reranking: None,
            factors: Factors::default(),
        })
    }

    /// This searcher with its best documents reranked, when there is a
    /// reranker.
    #[must_use]
    pub const fn with_reranking(mut self, reranking: Option<&'a Reranking>) -> Self {
        self.reranking = reranking;
        self
    }

    /// This searcher with `factors` in the score.
    #[must_use]
    pub const fn with_factors(mut self, factors: Factors) -> Self {
        self.factors = factors;
        self
    }

    /// The documents that `who` may see for `query`, asked at `now`.
    ///
    /// # Errors
    ///
    /// Fails when the model or the index does.
    pub fn search(
        &self,
        query: &Query,
        who: &Principal,
        now: Instant,
    ) -> Result<Found, PipelineError> {
        let mut stages = StageTimes::default();
        let vector = stages.time(Stage::Embed, || self.embedder.embed_query(&query.text))?;
        let mut found = self.search_with(query, &vector, who, now)?;
        found.stages.0.extend(stages.0);
        Ok(found)
    }

    /// [`Self::search`] with the question's vector.
    ///
    /// # Errors
    ///
    /// Fails when the index does.
    pub fn search_with(
        &self,
        query: &Query,
        vector: &[f32],
        who: &Principal,
        now: Instant,
    ) -> Result<Found, PipelineError> {
        let mut stages = StageTimes::default();
        let as_of = stages.time(Stage::Understand, || query.instant(now));
        let filter = Filter {
            namespaces: query.namespaces.clone(),
            entity_types: query.entity_types.clone(),
            concept_types: query.concept_types.clone(),
            at: (!query.include_expired).then_some(as_of),
        };
        let failed = |stage| move |error| PipelineError::Store { stage, error };
        let dense = stages
            .time(Stage::Dense, || self.index.dense(vector, &filter, who))
            .map_err(failed(Stage::Dense))?;
        let mut documents = match query.mode {
            Mode::Semantic => closest(dense),
            Mode::Hybrid => {
                let lexical = stages
                    .time(Stage::Lexical, || {
                        self.index.lexical(&query.text, &filter, who)
                    })
                    .map_err(failed(Stage::Lexical))?;
                stages.time(Stage::Fuse, || fuse([dense, lexical]))
            },
        };
        let reranked = match self.reranking {
            None => Reranked::Off,
            Some(reranking) => stages
                .time(Stage::Rerank, || {
                    self.rerank(reranking, &query.text, &mut documents, who)
                })
                .map_err(failed(Stage::Rerank))?,
        };
        let first = match (&reranked, self.reranking) {
            (Reranked::Yes, Some(reranking)) => reranking.candidates().min(documents.len()),
            _ => 0,
        };
        // A reranked document stays ahead of those that were not.
        let (best, rest) = documents.split_at_mut(first);
        self.weigh(best, as_of, who).map_err(failed(Stage::Fuse))?;
        self.weigh(rest, as_of, who).map_err(failed(Stage::Fuse))?;
        Ok(Found {
            as_of,
            documents,
            reranked,
            stages,
        })
    }

    /// Gives the first of `documents` the scores of the reranker.
    fn rerank(
        &self,
        reranking: &Reranking,
        question: &str,
        documents: &mut [Candidate],
        who: &Principal,
    ) -> Result<Reranked, StoreError> {
        let first = reranking.candidates().min(documents.len());
        let mut passages = Vec::with_capacity(first);
        for candidate in &documents[..first] {
            let passage = self.index.passage(candidate.passage, who)?;
            passages.push(passage.map_or_else(String::new, |passage| passage.text()));
        }
        Ok(match reranking.score(question, passages) {
            Ok(scores) => {
                for (candidate, score) in documents.iter_mut().zip(scores) {
                    candidate.score = f64::from(score);
                }
                Reranked::Yes
            },
            Err(reason) => Reranked::Failed(reason),
        })
    }

    /// Applies the factors to `documents` and puts them in the order of their
    /// scores; equal ones keep theirs.
    fn weigh(
        &self,
        documents: &mut [Candidate],
        at: Instant,
        who: &Principal,
    ) -> Result<(), StoreError> {
        if self.factors != Factors::default() {
            for candidate in &mut *documents {
                let doc = self.index.doc(&candidate.doc, who)?;
                candidate.score *= doc.map_or(1.0, |doc| self.factors.of(&doc, at));
            }
        }
        documents.sort_by(|a, b| b.score.total_cmp(&a.score));
        Ok(())
    }
}

/// The first [`DEPTH`] documents of one list, with the scores they have there.
fn closest(hits: Vec<Hit>) -> Vec<Candidate> {
    let candidates = hits.into_iter().take(DEPTH).map(|hit| Candidate {
        doc: hit.doc,
        passage: hit.passage,
        score: hit.score,
    });
    candidates.collect()
}

/// The best [`DEPTH`] documents of `lists` by RRF.
fn fuse(lists: [Vec<Hit>; 2]) -> Vec<Candidate> {
    // Each document with its best share so far, which says whose passage it has.
    let mut documents: HashMap<DocId, (Candidate, f64)> = HashMap::new();
    for list in lists {
        for (hit, share) in shares(list) {
            let (candidate, best) = documents.entry(hit.doc.clone()).or_insert((
                Candidate {
                    doc: hit.doc,
                    passage: hit.passage,
                    score: 0.0,
                },
                share,
            ));
            candidate.score += share;
            if share > *best {
                (candidate.passage, *best) = (hit.passage, share);
            }
        }
    }
    let mut documents: Vec<Candidate> = documents.into_values().map(|(c, _)| c).collect();
    documents.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.doc.cmp(&b.doc)));
    documents.truncate(DEPTH);
    documents
}

/// What each hit adds to its document's score. Hits with the same score have
/// the same rank: text that many documents share matches equally in all, and
/// an order made up among them must not decide anything.
fn shares(hits: Vec<Hit>) -> impl Iterator<Item = (Hit, f64)> {
    let mut rank = 0.0;
    let mut previous = None;
    hits.into_iter().zip(1_u32..).map(move |(hit, place)| {
        if previous != Some(hit.score) {
            (rank, previous) = (f64::from(place), Some(hit.score));
        }
        (hit, 1.0 / (RRF + rank))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(number: u8, passage: i64, score: f64) -> Hit {
        let doc = format!("urn:mif:00000000-0000-4000-8000-00000000000{number}");
        Hit {
            doc: doc.parse().unwrap(),
            passage: PassageKey(passage),
            score,
        }
    }

    #[test]
    fn a_document_in_both_lists_comes_first_with_its_better_passage() {
        let dense = vec![hit(1, 10, 0.9), hit(2, 20, 0.8)];
        let lexical = vec![hit(2, 21, 7.0), hit(3, 30, 5.0)];
        let found = fuse([dense, lexical]);
        let passages: Vec<_> = found.iter().map(|c| c.passage).collect();
        assert_eq!(passages, [PassageKey(21), PassageKey(10), PassageKey(30)]);
        assert!((found[0].score - (1.0 / 62.0 + 1.0 / 61.0)).abs() < 1e-12);
    }

    #[test]
    fn equal_scores_share_a_rank_and_at_most_the_depth_is_returned() {
        let list = vec![hit(1, 1, 0.5), hit(2, 2, 0.5), hit(3, 3, 0.4)];
        let added: Vec<f64> = shares(list).map(|(_, share)| share).collect();
        assert_eq!(added, [1.0 / 61.0, 1.0 / 61.0, 1.0 / 63.0]);

        let many = (0_u32..60).map(|n| Hit {
            doc: format!("urn:mif:00000000-0000-4000-8000-{n:012}")
                .parse()
                .unwrap(),
            passage: PassageKey(i64::from(n)),
            score: -f64::from(n),
        });
        assert_eq!(fuse([many.collect(), Vec::new()]).len(), DEPTH);
    }

    #[test]
    fn the_instant_is_the_callers_then_the_questions_then_now() {
        let day = |date: &str| Instant::parse(date).unwrap();
        let now = day("2026-12-16");
        let as_of = |text: &str, given: Option<Instant>| {
            let query = Query {
                text: text.to_string(),
                as_of: given,
                ..Query::default()
            };
            query.instant(now)
        };
        let dated = "who led on 2025-03-04?";
        assert_eq!(as_of(dated, Some(day("2024-01-01"))), day("2024-01-01"));
        assert_eq!(Some(as_of(dated, None)), date_expression(dated, now));
        assert_ne!(as_of(dated, None), now);
        assert_eq!(as_of("who leads?", None), now);
    }
}
