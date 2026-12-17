//! `mif_retrieval_search`.

use mif_retrieval_core::{DocId, Freshness, Instant, Stage};
use mif_retrieval_graph::{FoldOptions, FoldRow, Graph};
use mif_retrieval_pipeline::{Candidate, DEPTH, Found, Mode, Query, Reranked, Searcher};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::{Answer, Body, DocRef, Listed};
use crate::engine::{Engine, Work, resolve};
use crate::envelope::{Name, Text};
use crate::{ToolError, args};

/// The longest question.
const MAX_QUERY: usize = 1_000;

/// What the server says of the results.
#[derive(Serialize, JsonSchema)]
pub struct Says {
    #[serde(flatten)]
    listed: Listed,
    mode: &'static str,
    reranked: bool,
    folded_superseded: usize,
}

/// A result.
#[derive(Serialize, JsonSchema)]
struct Hit {
    #[serde(flatten)]
    doc: DocRef,
    /// Its own score, or that of the version it replaced.
    score: f64,
    #[schemars(with = "String")]
    freshness: Freshness,
    #[serde(skip_serializing_if = "Option::is_none")]
    replaced_by: Option<DocRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    superseded: Vec<DocRef>,
    #[serde(skip_serializing_if = "is_zero")]
    superseded_more: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    heading: Option<Name>,
    text: Text,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it")]
const fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The answer of the tool.
pub type Output = Body<Says, Results>;

/// The results, best first.
#[derive(Serialize, JsonSchema)]
pub struct Results {
    results: Vec<Hit>,
}

impl Engine {
    pub(crate) fn search(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::Search = args::read(arguments)?;
        check(&asked)?;
        let query = Query {
            text: asked.query.clone().unwrap_or_default(),
            mode: match asked.mode {
                _ if asked.similar_to.is_some() => Mode::Semantic,
                args::Mode::Auto => Mode::Auto,
                args::Mode::Hybrid => Mode::Hybrid,
                args::Mode::Semantic => Mode::Semantic,
                args::Mode::Graph => Mode::Graph,
            },
            as_of: asked.as_of,
            include_expired: asked.include_expired,
            namespaces: asked.namespace.list(),
            entity_types: asked.entity_type.list(),
            concept_types: asked.concept_type.list(),
        };
        let (mut found, graph, anchor) = match &asked.similar_to {
            None => {
                let found = self.find(&query, now, work)?;
                let graph = self.graph(work, found.as_of)?;
                (found, graph, None)
            },
            Some(name) => {
                let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
                let anchor = resolve(&graph, name)?;
                let found = self.nearest(&query, &anchor, now, work)?;
                (found, graph, Some(anchor))
            },
        };
        if let Some(least) = asked.min_cosine {
            found.documents.retain(|candidate| candidate.score >= least);
        }
        let hits = found.documents.into_iter().map(|c| (c.doc.clone(), c));
        let options = FoldOptions {
            include_expired: asked.include_expired,
            anchor,
        };
        let folded = graph.fold(hits.collect(), &options);
        let total = folded.rows.len();
        let limit = asked.limit.unwrap_or(10).clamp(1, DEPTH);
        let mut results = Vec::new();
        for row in folded.rows.into_iter().skip(asked.offset).take(limit) {
            results.extend(self.hit(&graph, row, work)?);
        }
        let next = asked.offset.saturating_add(limit);
        let says = Says {
            listed: Listed {
                as_of: found.as_of,
                total,
                excluded_expired: folded.excluded,
                next_offset: (next < total).then_some(next),
            },
            mode: if query.mode == Mode::Semantic {
                "semantic"
            } else if found.graph.is_some() {
                "graph"
            } else {
                "hybrid"
            },
            reranked: found.reranked == Reranked::Yes,
            folded_superseded: folded.folded,
        };
        let untrusted = Results { results };
        Answer::of(untrusted.results.len(), &Output { says, untrusted })
    }

    /// The documents for a question.
    fn find(&self, query: &Query, now: Instant, work: &mut Work<'_>) -> Result<Found, ToolError> {
        work.begins(Stage::Lexical)?;
        let settings = &self.settings;
        let reranks = query.mode != Mode::Semantic;
        let reranking = settings.reranking.as_ref().ok().and_then(Option::as_ref);
        let searcher = Searcher::new(&work.index, settings.embedder.as_ref())?
            .with_reranking(reranking.filter(|_| reranks))
            .with_routing(settings.routing.clone())
            .with_calibration(settings.calibration.clone());
        let found = searcher.search(query, &settings.who, now)?;
        work.stages.0.extend(found.stages.0.clone());
        work.not_reranked = reranks
            && (settings.reranking.is_err() || matches!(found.reranked, Reranked::Failed(_)));
        Ok(found)
    }

    /// The documents nearest in meaning to `anchor`: to the middle of its
    /// passages.
    fn nearest(
        &self,
        query: &Query,
        anchor: &DocId,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Found, ToolError> {
        let rows = self.rows(work, anchor)?;
        let middle = middle(&rows.map(|rows| rows.vectors).unwrap_or_default());
        work.begins(Stage::Dense)?;
        let settings = &self.settings;
        let searcher = Searcher::new(&work.index, settings.embedder.as_ref())?;
        let found = searcher.search_with(query, &middle, &settings.who, now)?;
        work.stages.0.extend(found.stages.0.clone());
        Ok(found)
    }

    /// The result of a row; none when the index has lost its document since
    /// the search.
    fn hit(
        &self,
        graph: &Graph,
        row: FoldRow<Candidate>,
        work: &mut Work<'_>,
    ) -> Result<Option<Hit>, ToolError> {
        let Some((doc, rows)) = DocRef::of(graph, &row.id).zip(self.rows(work, &row.id)?) else {
            return Ok(None);
        };
        let who = &self.settings.who;
        let score = row.hit.as_ref().map(|hit| hit.score);
        let score = score.or_else(|| row.superseded.first().map(|(_, hit)| hit.score));
        let passage = match &row.hit {
            Some(hit) => work.step(Stage::Assemble, |index| index.passage(hit.passage, who))?,
            // Only a version that it replaced was found: how it begins.
            None => rows.passages.first().cloned(),
        };
        let (heading, text) = passage.map_or((None, String::new()), |p| (p.heading, p.body));
        Ok(Some(Hit {
            doc,
            score: score.unwrap_or_default(),
            freshness: rows.meta.freshness(graph.at()),
            replaced_by: row.replaced_by.and_then(|id| DocRef::of(graph, &id)),
            superseded: DocRef::all(graph, row.superseded.iter().map(|(id, _)| id)),
            superseded_more: row.superseded_more,
            heading: heading.map(Name),
            text: Text { doc: row.id, text },
        }))
    }
}

fn check(asked: &args::Search) -> Result<(), ToolError> {
    let refuse = |reason: &str| Err(ToolError::Argument(reason.to_string()));
    match (&asked.query, &asked.similar_to) {
        (Some(_), Some(_)) | (None, None) => {
            return refuse("give `query` or `similar_to`, and not both");
        },
        (Some(query), None) if query.trim().is_empty() || query.chars().count() > MAX_QUERY => {
            return refuse("`query` must have from 1 to 1,000 characters");
        },
        (None, Some(_)) if matches!(asked.mode, args::Mode::Hybrid | args::Mode::Graph) => {
            return refuse("`similar_to` is by meaning alone; leave out `mode`");
        },
        _ => {},
    }
    let by_cosine = asked.similar_to.is_some() || asked.mode == args::Mode::Semantic;
    if asked.min_cosine.is_some() && !by_cosine {
        return refuse("`min_cosine` needs `similar_to` or the mode \"semantic\"");
    }
    Ok(())
}

/// The middle of `vectors`, which are of one length.
fn middle(vectors: &[Vec<f32>]) -> Vec<f32> {
    let mut sum = vec![0.0; vectors.first().map_or(0, Vec::len)];
    for vector in vectors {
        for (sum, x) in sum.iter_mut().zip(vector) {
            *sum += x;
        }
    }
    sum
}
