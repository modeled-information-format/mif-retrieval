//! The retrieval arms that can run before the index exists: BM25, dense, and
//! hybrid (design, "Arms").

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use mif_retrieval_core::DocId;
use mif_retrieval_models::Reranker;
use mif_store::{
    DocumentVectors, PassageSpan, PassageVector, SearchFilter, SearchMode, SearchQuery, VectorStore,
};

use crate::bm25::Bm25;
use crate::gold::PathEdge;
use crate::vectors::{Embedded, IndexedPassage};
use crate::{Corpus, EvalError};

/// The most documents an arm returns, the largest k a metric uses.
pub const DEPTH: usize = 50;
/// The most tokens of context an arm's answer may hold.
pub const CONTEXT_TOKENS: usize = 2_000;

/// One document an arm found, with its best passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The document.
    pub doc: DocId,
    /// The heading the passage is under.
    pub heading: Option<String>,
    /// The passage.
    pub text: String,
    /// Tokens of the passage by the fixed tokenizer.
    pub tokens: usize,
}

/// What an arm returned for one question.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ranking {
    /// The documents, best first, each once.
    pub found: Vec<Found>,
    /// Whether the arm says that nothing answers the question.
    pub abstained: bool,
    /// What a graph arm did; `None` for an arm that uses no graph.
    pub graph: Option<GraphTrace>,
}

/// How a graph arm reached its documents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphTrace {
    /// The documents the question's names were linked to.
    pub linked: BTreeMap<String, DocId>,
    /// The documents the walk started from.
    pub seeds: BTreeSet<DocId>,
    /// Every document reached, with the fewest hops from a seed.
    pub reached: BTreeMap<DocId, usize>,
    /// The edges the arm returned.
    pub edges: Vec<PathEdge>,
}

impl Ranking {
    /// The passages of the assembled context: the best first, up to the first
    /// that would pass [`CONTEXT_TOKENS`].
    pub fn context(&self) -> &[Found] {
        let mut used = 0;
        let fits = self.found.iter().take_while(|found| {
            used += found.tokens;
            used <= CONTEXT_TOKENS
        });
        self.found.get(..fits.count()).unwrap_or_default()
    }
}

/// One way of retrieving.
pub trait Arm {
    /// The arm's name in reports.
    fn name(&self) -> &'static str;

    /// Whether the arm uses the question's vector. Its latency includes
    /// embedding the question only if it does.
    fn uses_vector(&self) -> bool {
        true
    }

    /// Ranks at most [`DEPTH`] documents for `question`, whose vector is
    /// `vector`.
    fn rank(&self, question: &str, vector: &[f32]) -> Result<Ranking, EvalError>;
}

/// Arm 1: FTS5 BM25 over passage header and body.
#[derive(Debug)]
pub struct Bm25Arm {
    index: Bm25,
    tokens: Tokens,
}

impl Bm25Arm {
    /// Indexes the passages of `embedded`.
    ///
    /// The index is a new database at `path`, which may be `:memory:`.
    pub fn build(path: &Path, embedded: &Embedded) -> Result<Self, EvalError> {
        let passages = embedded.passages.iter();
        Ok(Self {
            index: Bm25::create(path, passages.map(|p| (p.doc.as_str(), p.text.as_str())))?,
            tokens: Tokens::new(&embedded.passages, |p| &p.text),
        })
    }
}

impl Bm25Arm {
    /// Opens the index at `path` for timing: its passages have no token
    /// counts.
    pub fn open(path: &Path) -> Result<Self, EvalError> {
        Ok(Self {
            index: Bm25::open(path)?,
            tokens: Tokens::default(),
        })
    }
}

impl Arm for Bm25Arm {
    fn name(&self) -> &'static str {
        "bm25"
    }

    fn uses_vector(&self) -> bool {
        false
    }

    fn rank(&self, question: &str, _vector: &[f32]) -> Result<Ranking, EvalError> {
        let found = self.index.search(question, DEPTH)?.into_iter();
        Ok(Ranking {
            found: found
                .map(|hit| self.tokens.found(hit.doc, hit.text))
                .collect(),
            ..Ranking::default()
        })
    }
}

/// The `mif-store` database that arms 2 and 3 search.
pub struct StoreIndex {
    store: VectorStore,
    tokens: Tokens,
    bytes: u64,
}

impl StoreIndex {
    /// Writes a new database at `path`, then opens it for searching.
    pub fn build(
        path: &Path,
        corpus: &Corpus,
        passages: &[IndexedPassage],
    ) -> Result<Self, EvalError> {
        let store = VectorStore::open(path)?;
        let mut rest = passages;
        for doc in corpus.docs() {
            let count = rest.iter().take_while(|p| p.doc == doc.id).count();
            let (mine, others) = rest.split_at_checked(count).unwrap_or_default();
            rest = others;
            let Some(summary) = mine.first() else {
                continue;
            };
            let vectors: Vec<PassageVector<'_>> = mine.iter().map(stored).collect();
            store.upsert_document(&DocumentVectors {
                id: doc.id.as_str(),
                vector: &summary.vector,
                passages: &vectors,
                content_hash: "",
                updated_at: "",
                title: Some(&doc.title),
                ..DocumentVectors::default()
            })?;
        }
        // Closing folds the write-ahead log into the file, so its size is whole.
        drop(store);
        let file = std::fs::metadata(path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Ok(Self {
            store: VectorStore::open(path)?,
            tokens: Tokens::new(passages, |p| &p.body),
            bytes: file.len(),
        })
    }

    /// Opens the database at `path` for timing: its passages have no token
    /// counts.
    pub fn open(path: &Path) -> Result<Self, EvalError> {
        Ok(Self {
            store: VectorStore::open(path)?,
            tokens: Tokens::default(),
            bytes: 0,
        })
    }

    /// The database file's size.
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Arm 2 ([`SearchMode::Semantic`]) or arm 3 ([`SearchMode::Hybrid`]).
    pub const fn arm(&self, mode: SearchMode) -> StoreArm<'_> {
        StoreArm { index: self, mode }
    }
}

/// Arms 2 and 3: the two modes of `mif-store`.
pub struct StoreArm<'a> {
    index: &'a StoreIndex,
    mode: SearchMode,
}

fn stored(passage: &IndexedPassage) -> PassageVector<'_> {
    PassageVector {
        heading: passage.heading.as_deref(),
        vector: &passage.vector,
        text: Some(&passage.body),
        span: passage.span.map(|s| PassageSpan {
            start_char: s.start_char,
            end_char: s.end_char,
            start_line: s.start_line,
            end_line: s.end_line,
        }),
        section: None,
    }
}

impl Arm for StoreArm<'_> {
    fn name(&self) -> &'static str {
        match self.mode {
            SearchMode::Semantic => "dense",
            SearchMode::Hybrid => "hybrid",
        }
    }

    fn rank(&self, question: &str, vector: &[f32]) -> Result<Ranking, EvalError> {
        let matches = self.index.store.query(&SearchQuery {
            vector,
            text: question,
            mode: self.mode,
            limit: DEPTH,
            filter: &SearchFilter::default(),
        })?;
        let mut found = Vec::with_capacity(matches.len());
        for hit in matches {
            let doc = DocId::parse(&hit.id).map_err(|e| EvalError::InvalidCorpus(e.to_string()))?;
            found.push(Found {
                heading: hit.heading,
                ..self.index.tokens.found(doc, hit.text.unwrap_or_default())
            });
        }
        Ok(Ranking {
            found,
            ..Ranking::default()
        })
    }
}

/// An arm whose first documents are put in the order a reranker gives them.
pub struct RerankArm<'a> {
    arm: StoreArm<'a>,
    reranker: &'a dyn Reranker,
    candidates: usize,
    /// The whole text, header included, of each passage by document, heading,
    /// and body: sections may have the same body.
    texts: BTreeMap<(&'a DocId, Option<&'a str>, &'a str), &'a str>,
}

impl<'a> RerankArm<'a> {
    /// Reranks the first `candidates` documents of `arm`.
    pub fn new(
        arm: StoreArm<'a>,
        reranker: &'a dyn Reranker,
        candidates: usize,
        passages: &'a [IndexedPassage],
    ) -> Self {
        let texts = passages.iter();
        Self {
            arm,
            reranker,
            candidates,
            texts: texts
                .map(|p| {
                    (
                        (&p.doc, p.heading.as_deref(), p.body.as_str()),
                        p.text.as_str(),
                    )
                })
                .collect(),
        }
    }
}

impl Arm for RerankArm<'_> {
    fn name(&self) -> &'static str {
        "reranked"
    }

    fn rank(&self, question: &str, vector: &[f32]) -> Result<Ranking, EvalError> {
        let mut ranking = self.arm.rank(question, vector)?;
        let rest = ranking
            .found
            .split_off(self.candidates.min(ranking.found.len()));
        let whole = |found: &Found| {
            let text = self
                .texts
                .get(&(&found.doc, found.heading.as_deref(), found.text.as_str()));
            text.map_or_else(|| found.text.clone(), |text| (*text).to_string())
        };
        let texts: Vec<String> = ranking.found.iter().map(whole).collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let scores = self.reranker.score(question, &texts)?;
        let mut ranked: Vec<(f32, Found)> = scores.into_iter().zip(ranking.found).collect();
        ranked.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        ranking.found = ranked
            .into_iter()
            .map(|(_, found)| found)
            .chain(rest)
            .collect();
        Ok(ranking)
    }
}

/// Token counts of the passages an arm can return, by document and text.
#[derive(Debug, Default)]
struct Tokens(BTreeMap<DocId, BTreeMap<String, usize>>);

impl Tokens {
    fn new(passages: &[IndexedPassage], text: impl Fn(&IndexedPassage) -> &String) -> Self {
        let mut counts: BTreeMap<DocId, BTreeMap<String, usize>> = BTreeMap::new();
        for passage in passages {
            counts
                .entry(passage.doc.clone())
                .or_default()
                .insert(text(passage).clone(), passage.tokens);
        }
        Self(counts)
    }

    fn found(&self, doc: DocId, text: String) -> Found {
        let known = self.0.get(&doc).and_then(|texts| texts.get(&text));
        Found {
            tokens: known.copied().unwrap_or(text.len()),
            doc,
            heading: None,
            text,
        }
    }
}
