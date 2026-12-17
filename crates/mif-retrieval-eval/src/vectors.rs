//! The passages of a corpus with their vectors, computed or read from a
//! committed cache (decision D24).

use std::collections::BTreeMap;
use std::path::Path;

use mif_embed::passages::{Span, passages as split};
use mif_retrieval_core::DocId;
use mif_retrieval_models::{Embedder, ModelId};
use serde::{Deserialize, Serialize};

use crate::gold::{GoldItem, digest};
use crate::{Corpus, EvalError};

/// One passage of a document.
#[derive(Debug, Clone, PartialEq)]
pub struct IndexedPassage {
    /// The document.
    pub doc: DocId,
    /// The heading the passage stands under.
    pub heading: Option<String>,
    /// The text that is embedded: header and body.
    pub text: String,
    /// The body alone.
    pub body: String,
    /// `(start_char, end_char, start_line, end_line)` in the document's body.
    pub span: Option<Span>,
    /// Tokens of `text` by the embedder's tokenizer.
    pub tokens: usize,
    /// The vector of `text`.
    pub vector: Vec<f32>,
}

/// A corpus's passages and a gold set's questions, embedded by one model.
#[derive(Debug, Clone, PartialEq)]
pub struct Embedded {
    /// The model.
    pub model: String,
    /// The model files' commit, when known.
    pub revision: Option<String>,
    /// What the vectors were computed from; see [`Embedded::source_digest`].
    pub source: String,
    /// The passages, by document in path order; a document's first passage is
    /// its summary.
    pub passages: Vec<IndexedPassage>,
    /// The vector of each question.
    pub questions: BTreeMap<String, Vec<f32>>,
}

/// What splits and embeds: its version decides the passages and the model. A
/// test holds this to the version in `Cargo.lock`.
pub const EMBEDDER: &str = "mif-embed 0.15.0";

/// The first line of a cache file. The vectors follow it as little-endian
/// `f32`: one for each passage, then one for each question.
#[derive(Debug, Serialize, Deserialize)]
struct Header {
    embedder: String,
    model: String,
    revision: Option<String>,
    source: String,
    dim: usize,
    passages: Vec<HeaderPassage>,
    questions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct HeaderPassage {
    doc: DocId,
    heading: Option<String>,
    text: String,
    body: String,
    span: Option<[usize; 4]>,
    tokens: usize,
}

/// Splits `corpus` into passages and embeds them.
pub fn embed_corpus(
    corpus: &Corpus,
    embedder: &dyn Embedder,
) -> Result<Vec<IndexedPassage>, EvalError> {
    let mut passages = Vec::new();
    for doc in corpus.docs() {
        let split = split(&doc.projection, &|text| embedder.count_tokens(text));
        let texts: Vec<&str> = split.iter().map(|p| p.text.as_str()).collect();
        let vectors = embedder.embed_passages(&texts)?;
        for (passage, vector) in split.into_iter().zip(vectors) {
            passages.push(IndexedPassage {
                doc: doc.id.clone(),
                heading: passage.heading,
                tokens: embedder.count_tokens(&passage.text),
                text: passage.text,
                body: passage.body,
                span: passage.span,
                vector,
            });
        }
    }
    Ok(passages)
}

impl Embedded {
    /// Puts the embedded `passages` of `corpus` together with the vectors of
    /// the questions of `items`.
    pub fn compute(
        corpus: &Corpus,
        items: &[GoldItem],
        passages: Vec<IndexedPassage>,
        embedder: &dyn Embedder,
    ) -> Result<Self, EvalError> {
        let texts: Vec<&str> = items.iter().map(|i| i.question.as_str()).collect();
        let vectors = embedder.embed_passages(&texts)?;
        Ok(Self {
            model: embedder.id().repository.clone(),
            revision: Some(embedder.id().revision.clone()),
            source: Self::source_digest(corpus, items),
            passages,
            questions: texts.into_iter().map(str::to_string).zip(vectors).collect(),
        })
    }

    /// A digest of every document and question, to tell whether cached vectors
    /// are still those of this corpus and gold set.
    pub fn source_digest(corpus: &Corpus, items: &[GoldItem]) -> String {
        let docs = corpus
            .docs()
            .iter()
            .map(|d| format!("{}\n{}\n{}", d.path, d.projection, d.body));
        let questions = items.iter().map(|i| i.question.clone());
        let parts: Vec<String> = docs
            .chain(questions)
            .map(|part| digest(&part, 64))
            .collect();
        digest(&parts.join("\n"), 64)
    }

    /// Writes the cache file at `path`.
    pub fn write(&self, path: &Path) -> Result<(), EvalError> {
        let header = Header {
            embedder: EMBEDDER.to_string(),
            model: self.model.clone(),
            revision: self.revision.clone(),
            source: self.source.clone(),
            dim: self.passages.first().map_or(0, |p| p.vector.len()),
            passages: self
                .passages
                .iter()
                .map(|p| HeaderPassage {
                    doc: p.doc.clone(),
                    heading: p.heading.clone(),
                    text: p.text.clone(),
                    body: p.body.clone(),
                    span: p
                        .span
                        .map(|s| [s.start_char, s.end_char, s.start_line, s.end_line]),
                    tokens: p.tokens,
                })
                .collect(),
            questions: self.questions.keys().cloned().collect(),
        };
        let vectors = self.passages.iter().map(|p| &p.vector);
        let bytes = to_bytes(&header, vectors.chain(self.questions.values()))?;
        crate::write_file(path, &bytes)
    }

    /// Reads a cache file, failing when it was not computed from `corpus` and
    /// `items` by `model`.
    pub fn read(
        path: &Path,
        corpus: &Corpus,
        items: &[GoldItem],
        model: &ModelId,
    ) -> Result<Self, EvalError> {
        let bad = |why: &str| EvalError::Config(format!("{}: {why}", path.display()));
        let bytes = std::fs::read(path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let (header, numbers): (Header, _) = from_bytes(&bytes).map_err(|e| bad(&e))?;
        let expected = Self::source_digest(corpus, items);
        if header.source != expected {
            return Err(bad(&format!(
                "out of date: computed from {}, not from this corpus and gold set ({expected}); \
                 compute it again (`just eval-cache` for the fixture's)",
                header.source
            )));
        }
        let made_by = ModelId {
            repository: header.model.clone(),
            revision: header.revision.clone().unwrap_or_default(),
        };
        if header.embedder != EMBEDDER || made_by != *model {
            return Err(bad(&format!(
                "out of date: made by {} with {}, not by {EMBEDDER} with {model}; \
                 compute it again (`just eval-cache` for the fixture's)",
                header.embedder, made_by
            )));
        }
        if header.dim == 0
            || numbers.len() != header.dim * (header.passages.len() + header.questions.len())
        {
            return Err(bad("the vectors do not match the header"));
        }
        let mut vectors = numbers.chunks(header.dim).map(<[f32]>::to_vec);
        let passages = header
            .passages
            .into_iter()
            .zip(vectors.by_ref())
            .map(|(p, vector)| IndexedPassage {
                doc: p.doc,
                heading: p.heading,
                text: p.text,
                body: p.body,
                span: p
                    .span
                    .map(|[start_char, end_char, start_line, end_line]| Span {
                        start_char,
                        end_char,
                        start_line,
                        end_line,
                    }),
                tokens: p.tokens,
                vector,
            })
            .collect();
        Ok(Self {
            model: header.model,
            revision: header.revision,
            source: header.source,
            passages,
            questions: header.questions.into_iter().zip(vectors).collect(),
        })
    }
}

/// `header` as a line of JSON, and after it `vectors` as little-endian `f32`.
pub fn to_bytes<'a>(
    header: &impl Serialize,
    vectors: impl Iterator<Item = &'a Vec<f32>>,
) -> Result<Vec<u8>, EvalError> {
    let mut bytes = serde_json::to_vec(header).map_err(|e| EvalError::Config(e.to_string()))?;
    bytes.push(b'\n');
    for value in vectors.flatten() {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Ok(bytes)
}

/// The header and the numbers that [`to_bytes`] wrote, or what is wrong.
pub fn from_bytes<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<(T, Vec<f32>), String> {
    let end = bytes.iter().position(|b| *b == b'\n');
    let (head, rest) = end
        .and_then(|end| bytes.split_at_checked(end))
        .ok_or("no header line")?;
    let header = serde_json::from_slice(head).map_err(|e| e.to_string())?;
    let (numbers, _) = rest.get(1..).unwrap_or_default().as_chunks::<4>();
    Ok((
        header,
        numbers.iter().map(|b| f32::from_le_bytes(*b)).collect(),
    ))
}
