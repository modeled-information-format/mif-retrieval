//! What an agent reads of the documents found (design, "Context assembly").

use std::collections::BTreeSet;

use mif_retrieval_core::{Citation, DocId, DocMeta, Freshness, Principal, Stage};
use mif_retrieval_graph::{Graph, MAX_RELATIONSHIPS, Page, Related, RelationshipQuery};
use mif_retrieval_store::{Index, PassageKey, StoreError};

use crate::PipelineError;

/// The most tokens of context.
pub const CONTEXT_TOKENS: usize = 2_000;
/// The most relationships of a document in it.
pub const MAX_LINES: usize = 6;
/// The part of the context that one section may take: one that is longer is
/// given as the passage that was found, or the best documents would leave no
/// room for the others.
const SHARE: usize = 5;
/// The type of a relationship to a document that says otherwise.
const CONFLICT: &str = "conflicts-with";

/// A document in the context.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The document.
    pub doc: DocId,
    /// The heading of the section that the text is from.
    pub heading: Option<String>,
    /// The section that answers best, whole unless it is [`Self::cut`].
    pub text: String,
    /// Whether the text is only a part of the section.
    pub cut: bool,
    /// Some of its relationships: those to other documents in the list first.
    pub relationships: Vec<Related>,
    /// The documents that it says otherwise than, or that do so of it.
    pub conflicts_with: Vec<DocId>,
    /// What it cites.
    pub citations: Vec<Citation>,
    /// How fresh it is at the instant of the graph.
    pub freshness: Freshness,
    /// How many tokens its text and its relationships have.
    pub tokens: usize,
}

/// Puts together what an agent reads of `documents`, best first, each with the
/// passage that was found, or none to take its beginning.
///
/// Each gives its whole section, unless that has more than a fifth of the
/// `most` tokens of the context, which `count` counts, or no longer fits; then
/// it gives the passage that was found. The first that does not fit ends the
/// context, but for the very first, which is cut.
///
/// # Errors
///
/// Fails when the index does.
pub fn assemble(
    index: &Index,
    graph: &Graph,
    who: &Principal,
    documents: &[(DocId, Option<PassageKey>)],
    most: usize,
    count: &dyn Fn(&str) -> usize,
) -> Result<Vec<Piece>, PipelineError> {
    let listed: BTreeSet<&DocId> = documents.iter().map(|(doc, _)| doc).collect();
    let mut left = most;
    let mut pieces = Vec::new();
    for (doc, passage) in documents {
        let read = read(index, who, doc, *passage).map_err(|error| PipelineError::Store {
            stage: Stage::Assemble,
            error,
        })?;
        // The index has lost it since the search.
        let Some(read) = read else { continue };
        let (relationships, conflicts_with) = related(graph, doc, &listed);
        let name = |id: &DocId| {
            graph
                .doc(id)
                .map_or_else(String::new, |d| d.name().to_string())
        };
        let lines = relationships.iter().map(|r| {
            let to = r.to.as_ref().map(&name).or_else(|| r.target.clone());
            count(&format!("{} {}", r.edge_type, to.unwrap_or_default()))
        });
        let lines: usize = lines.sum();
        let room = left.saturating_sub(lines);
        let fits = |text: &str| count(text) <= room;
        let (text, cut) = if count(&read.section) <= room.min(most / SHARE) {
            (read.section, false)
        } else if fits(&read.passage) {
            (read.passage, true)
        } else if pieces.is_empty() {
            (first_lines(&read.passage, &fits), true)
        } else {
            break;
        };
        let tokens = count(&text) + lines;
        left = left.saturating_sub(tokens);
        pieces.push(Piece {
            doc: doc.clone(),
            heading: read.heading,
            text,
            cut,
            relationships,
            conflicts_with,
            citations: read.citations,
            freshness: read.meta.freshness(graph.at()),
            tokens,
        });
    }
    Ok(pieces)
}

/// What the index holds of a document that its context needs.
struct Read {
    meta: DocMeta,
    heading: Option<String>,
    section: String,
    passage: String,
    citations: Vec<Citation>,
}

fn read(
    index: &Index,
    who: &Principal,
    doc: &DocId,
    passage: Option<PassageKey>,
) -> Result<Option<Read>, StoreError> {
    let found = passage.map(|key| index.passage(key, who)).transpose()?;
    let Some(rows) = index.rows(doc, who)? else {
        return Ok(None);
    };
    // Where only a version that it replaced was found: how it begins.
    let found = found.flatten().or_else(|| rows.passages.first().cloned());
    let Some(found) = found else { return Ok(None) };
    let section = found.section.and_then(|place| rows.sections.get(place));
    Ok(Some(Read {
        section: section.map_or_else(|| found.body.clone(), |section| section.text.clone()),
        heading: found.heading,
        passage: found.body,
        citations: rows.names.citations,
        meta: rows.meta,
    }))
}

/// Some of the relationships of `doc` that hold, those to the documents of
/// `listed` first, and the documents that it conflicts with.
fn related(graph: &Graph, doc: &DocId, listed: &BTreeSet<&DocId>) -> (Vec<Related>, Vec<DocId>) {
    let query = RelationshipQuery {
        page: Page {
            limit: MAX_RELATIONSHIPS,
            offset: 0,
        },
        ..RelationshipQuery::of(vec![doc.clone()])
    };
    // Only a document that the graph does not have has none.
    let found = graph.relationships(&query).map(|found| found.relationships);
    let mut found = found.unwrap_or_default();
    let conflicts = found.iter().filter(|r| r.edge_type == CONFLICT);
    let mut against: Vec<DocId> = Vec::new();
    for other in conflicts.filter_map(|r| r.to.as_ref()) {
        if !against.contains(other) {
            against.push(other.clone());
        }
    }
    found.sort_by_key(|r| !r.to.as_ref().is_some_and(|to| listed.contains(to)));
    found.truncate(MAX_LINES);
    (found, against)
}

/// The first lines of `text` that fit, or the words of the first line that do.
fn first_lines(text: &str, fits: &dyn Fn(&str) -> bool) -> String {
    let start = |ends: &mut dyn DoubleEndedIterator<Item = usize>| {
        ends.rev()
            .filter_map(|end| text.get(..end))
            .find(|part| fits(part))
    };
    let lines = start(&mut text.match_indices('\n').map(|(end, _)| end));
    let part = lines.or_else(|| start(&mut text.match_indices(' ').map(|(end, _)| end)));
    part.unwrap_or_default().to_string()
}
