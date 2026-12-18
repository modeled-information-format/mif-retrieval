//! What a search says of the documents that a question names: what each has
//! declared, and what there is between them. Facts to check, and no verdict
//! on whether the documents answer the question (D64).

use mif_retrieval_core::DocId;
use mif_retrieval_graph::{Direction, Graph};
use schemars::JsonSchema;
use serde::Serialize;

use crate::answer::DocRef;
use crate::envelope::Name;

/// The most documents of a question that facts are given of.
const NAMED: usize = 4;

/// The documents that a question names, and what is declared.
#[derive(Serialize, JsonSchema)]
pub struct Question {
    /// The documents whose whole title the question has, in its order, and
    /// how many relationships of each type each has, whatever their dates. A
    /// type that is not listed is one that the document has none of.
    names: Vec<Named>,
    /// What there is between each document and the next one named.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pairs: Vec<Pair>,
}

/// A document that the question names.
#[derive(Serialize, JsonSchema)]
struct Named {
    #[serde(flatten)]
    doc: DocRef,
    relationships: Vec<Count>,
}

/// How many relationships of a type a document has.
#[derive(Serialize, JsonSchema)]
struct Count {
    #[serde(rename = "type")]
    edge_type: Name,
    /// How many the document declares.
    declares: usize,
    /// How many other documents declare to it.
    declared_by: usize,
    /// How many of the two do not hold at `as_of`, or lead to a document
    /// that does not.
    #[serde(skip_serializing_if = "is_zero")]
    not_holding: usize,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it")]
const fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Two documents that the question names, one after the other.
#[derive(Serialize, JsonSchema)]
struct Pair {
    #[schemars(with = "String")]
    from: DocId,
    #[schemars(with = "String")]
    to: DocId,
    /// The relationships that one declares to the other; none when neither
    /// declares any.
    declared: Vec<Direct>,
    /// The relationships on the shortest path between the two; null when no
    /// path of at most six joins them.
    hops: Option<usize>,
    /// How many documents have a relationship with both.
    shared: usize,
}

/// A relationship between the two documents of a pair.
#[derive(Serialize, JsonSchema)]
struct Direct {
    #[serde(rename = "type")]
    edge_type: Name,
    /// "from" when the first declares it, "to" when the second does.
    declared_by: &'static str,
}

/// The facts of the documents `ids`, which the question names, the first [`NAMED`] of them; none when
/// there are none.
pub fn question(graph: &Graph, ids: &[DocId]) -> Option<Question> {
    let ids = &ids[..ids.len().min(NAMED)];
    let names = ids.iter().filter_map(|id| {
        let counts = graph.by_type(id).ok()?.into_iter().map(|count| Count {
            edge_type: Name(count.edge_type),
            declares: count.declares,
            declared_by: count.declared_by,
            not_holding: count.not_holding,
        });
        Some(Named {
            doc: DocRef::of(graph, id)?,
            relationships: counts.collect(),
        })
    });
    let names: Vec<Named> = names.collect();
    let pairs = ids.windows(2).filter_map(|pair| {
        let [from, to] = pair else { return None };
        let between = graph.between(from, to).ok()?;
        let declared = between.declared.into_iter().map(|way| Direct {
            edge_type: Name(way.edge_type),
            declared_by: match way.direction {
                Direction::Outgoing => "from",
                Direction::Incoming => "to",
            },
        });
        Some(Pair {
            from: from.clone(),
            to: to.clone(),
            declared: declared.collect(),
            hops: between.hops,
            shared: between.shared,
        })
    });
    let pairs = pairs.collect();
    (!names.is_empty()).then_some(Question { names, pairs })
}
