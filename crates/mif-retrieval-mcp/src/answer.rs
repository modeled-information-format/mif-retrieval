//! How documents are written in an answer.

use mif_retrieval_core::{DocId, Instant};
use mif_retrieval_graph::{Graph, Standing};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ToolError;
use crate::envelope::Name;

/// What a document is, beside its identifier.
#[derive(Debug, Serialize)]
pub struct DocRef {
    /// The document.
    pub id: DocId,
    /// Its title, or the name of its file.
    title: Name,
    /// Its path in the bundle.
    path: Name,
    #[serde(skip_serializing_if = "Option::is_none")]
    concept_type: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_type: Option<Name>,
    /// How it stands, unless it is current.
    #[serde(skip_serializing_if = "Option::is_none")]
    standing: Option<Standing>,
}

impl DocRef {
    /// The document `id` of `graph`, when it is there.
    pub fn of(graph: &Graph, id: &DocId) -> Option<Self> {
        let doc = graph.doc(id)?;
        let name = |text: &Option<String>| text.as_deref().map(Name::from);
        let standing = graph.standing(id);
        Some(Self {
            id: id.clone(),
            title: doc.name().into(),
            path: doc.source.as_str().into(),
            concept_type: name(&doc.concept_type),
            entity_type: name(&doc.entity_type),
            standing: standing.filter(|standing| *standing != Standing::Current),
        })
    }

    /// The documents `ids` of `graph`.
    pub fn all<'i>(graph: &Graph, ids: impl IntoIterator<Item = &'i DocId>) -> Vec<Self> {
        ids.into_iter()
            .filter_map(|id| Self::of(graph, id))
            .collect()
    }
}

/// An answer, and how many results it has.
#[derive(Debug)]
pub struct Answer {
    pub body: Map<String, Value>,
    pub results: usize,
}

impl Answer {
    /// The answer with `says`, which the server says itself, and `untrusted`,
    /// which comes from documents.
    pub fn new(
        results: usize,
        says: &impl Serialize,
        untrusted: &impl Serialize,
    ) -> Result<Self, ToolError> {
        let mut answer = Self::plain(results, says)?;
        let untrusted = serde_json::to_value(untrusted)?;
        answer.body.insert("untrusted".to_string(), untrusted);
        Ok(answer)
    }

    /// The answer with nothing from documents.
    pub fn plain(results: usize, says: &impl Serialize) -> Result<Self, ToolError> {
        let body = match serde_json::to_value(says)? {
            Value::Object(body) => body,
            _ => Map::new(),
        };
        Ok(Self { body, results })
    }
}

/// What the server says of a page of a list.
#[derive(Debug, Serialize)]
pub struct Listed {
    /// The instant that the answer is for.
    pub as_of: Instant,
    /// How many there are, on this page and the others.
    pub total: usize,
    /// How many were left out because they do not hold then.
    pub excluded_expired: usize,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}
