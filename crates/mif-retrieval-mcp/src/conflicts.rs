//! The tool that says where documents disagree with themselves.

use std::collections::BTreeMap;

use mif_retrieval_core::{DocId, Instant, Stage};
use mif_retrieval_graph::{Beside, ConflictKind, ConflictQuery, GraphError, Texts};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::{Answer, Body, DocRef};
use crate::engine::{Engine, Work};
use crate::envelope::{Name, Text};
use crate::{ToolError, args};

/// The answer of `find_conflicts`.
pub type Output = Body<Says, Found>;

/// What the server says of the conflicts.
#[derive(Serialize, JsonSchema)]
pub struct Says {
    /// The instant that the answer is for.
    #[schemars(with = "String")]
    as_of: Instant,
    /// How many conflicts there are, on this page and the others.
    total: usize,
    /// How many there are of each kind: "figure", "date", "unverifiable",
    /// "citation-not-linked", "citation-not-listed",
    /// "relationship-not-declared", "relationship-differs".
    #[schemars(with = "BTreeMap<String, usize>")]
    kinds: BTreeMap<ConflictKind, usize>,
    /// How many conflicts were found and are not in the answer, of each kind
    /// that was not asked for. "figure", "date", and "unverifiable" are left
    /// out unless `kinds` names them: to get them, call again with them in
    /// `kinds`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(with = "BTreeMap<String, usize>", default)]
    left_out: BTreeMap<ConflictKind, usize>,
    /// How many documents were read.
    documents: usize,
    /// How many of their lines link a document, and so were checked.
    lines: usize,
    /// The `ids` that are not there, or not for the caller.
    unresolved: Vec<String>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}

/// The conflicts. Those of lines first, by the path of their document, then
/// by line, then by kind; then those of citations, by kind, then by web
/// address.
#[derive(Serialize, JsonSchema)]
pub struct Found {
    conflicts: Vec<Disagreeing>,
}

/// A conflict: a lead to read, not a finding.
#[derive(Serialize, JsonSchema)]
struct Disagreeing {
    /// "figure", "date": the line states `missing`, which none of `sources`,
    /// the documents it links, states. "unverifiable": such a line, which
    /// names the `outside` sources; hold it to their pages by hand.
    /// "citation-not-linked": `text` is a web address that is in the
    /// citations of each of `docs`, whose text links it nowhere.
    /// "citation-not-listed": `text` is a web address that the text of each
    /// of `docs` links and its citations lack.
    /// "relationship-not-declared": the line states `type` toward `target`,
    /// to which the document that the line is about declares no
    /// relationship: `about` when there is one, each of `candidates` when
    /// there are some, else `doc`.
    /// "relationship-differs": that document declares only `declared` to it.
    /// A stated "relates-to" is a conflict only when none is declared. A
    /// relationship that has ended, or has not started, at `as_of` is not
    /// declared, unless `include_expired` is set.
    #[schemars(with = "String")]
    kind: ConflictKind,
    /// The document where the line is; none for a citation.
    #[serde(skip_serializing_if = "Option::is_none")]
    doc: Option<DocRef>,
    /// For a citation: the documents that the web address is a conflict of,
    /// by path. An address of more than 50 documents is in several conflicts,
    /// one after the other, which together have them all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(default)]
    docs: Vec<DocRef>,
    /// The line's number in the document's file, from 1; none for a citation.
    /// For a stated relationship, the line where its sentence starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    /// The line, whole, or the web address. For a stated relationship whose
    /// sentence is over several lines, those lines, each whole, joined by a
    /// space.
    text: Text,
    /// The figures and dates that no linked document states.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(default)]
    missing: Vec<Name>,
    /// The documents that the line links.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(default)]
    sources: Vec<DocRef>,
    /// The outside sources that the line names, which cannot be read here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(default)]
    outside: Vec<Source>,
    /// The relationship type that the text states. A type that reads the
    /// same in a sentence counts as this type: "relates-to" and
    /// "related-to", or "uses" and "farm:uses", are one statement, which any
    /// of them bears out. This is the first of them, and `alike` has the
    /// others.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    edge_type: Option<Name>,
    /// The other relationship types of the index that read the same in a
    /// sentence as `type`. None of them is declared either.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(default)]
    alike: Vec<Name>,
    /// The document that the statement is about, when it is not `doc`: the
    /// paragraph, or the clause, opens with a link to it, or stands under
    /// an entry of a list or a heading that is a link to it, or it is linked
    /// right before "which" ("[[ledger]], which flows to [[billing]]").
    #[serde(skip_serializing_if = "Option::is_none")]
    about: Option<DocRef>,
    /// The documents that the sentence may be about, when its subject is
    /// "it" or "this rule" and the paragraph links another document before
    /// it, or stands under an entry or a heading that is a link to one:
    /// `doc`, then that document. The sentence may be about either, and
    /// neither declares the stated type. Read the sentence to see which.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(default)]
    candidates: Vec<DocRef>,
    /// The relationship types that `about`, or else `doc`, declares to the
    /// target; with `candidates`, those that any of them declares.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(default)]
    declared: Vec<Name>,
    /// The document that the stated relationship is to.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<DocRef>,
}

/// An outside source that a line names by its tag.
#[derive(Serialize, JsonSchema)]
struct Source {
    /// The tag, such as "S3".
    tag: Name,
    /// The web address that the document gives for it.
    url: Name,
}

impl Engine {
    pub(crate) fn conflicts(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::FindConflicts = args::read(arguments)?;
        let asked_for = asked.ids.as_ref().map_or(0, Vec::len);
        args::within("the number of ids", asked_for, 0, 50)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        let mut unresolved = Vec::new();
        // An empty list is no list: every document is read.
        let ids = asked.ids.filter(|names| !names.is_empty()).map(|names| {
            let mut ids: Vec<DocId> = Vec::new();
            for name in names {
                let id = name.parse::<DocId>().ok();
                match id.filter(|id| graph.doc(id).is_some()) {
                    Some(id) => ids.push(id),
                    None => unresolved.push(name),
                }
            }
            ids
        });
        let query = ConflictQuery {
            ids,
            kinds: asked.kinds.into_iter().map(ConflictKind::from).collect(),
            include_expired: asked.include_expired,
            page: args::page(asked.limit, 25, asked.offset),
        };
        let who = &self.settings.who;
        let found = work.step(Stage::Graph, |index| {
            let texts = Texts::load(index, who)?;
            let beside = Beside::load(index, who)?;
            Ok::<_, GraphError>(graph.conflicts(&texts, &beside, &query))
        })?;
        let names = |list: Vec<String>| list.into_iter().map(Name).collect();
        let conflicts = found.conflicts.into_iter().filter_map(|conflict| {
            let outside = conflict.outside.into_iter().map(|source| Source {
                tag: Name(source.tag),
                url: Name(source.url),
            });
            // The text is of the document where the line is, or of the first
            // of those that have the web address.
            let of = conflict
                .id
                .clone()
                .or_else(|| conflict.docs.first().cloned())?;
            let doc = match &conflict.id {
                Some(id) => Some(DocRef::of(&graph, id)?),
                None => None,
            };
            Some(Disagreeing {
                kind: conflict.kind,
                doc,
                docs: DocRef::all(&graph, &conflict.docs),
                line: conflict.line,
                text: Text {
                    doc: of,
                    text: conflict.text,
                },
                missing: names(conflict.missing),
                sources: DocRef::all(&graph, &conflict.sources),
                outside: outside.collect(),
                edge_type: conflict.edge_type.map(Name),
                alike: names(conflict.alike),
                about: conflict.about.and_then(|id| DocRef::of(&graph, &id)),
                candidates: DocRef::all(&graph, &conflict.candidates),
                declared: names(conflict.declared),
                target: conflict.target.and_then(|id| DocRef::of(&graph, &id)),
            })
        });
        let conflicts: Vec<Disagreeing> = conflicts.collect();
        let says = Says {
            as_of: graph.at(),
            total: found.total,
            kinds: found.kinds,
            left_out: found.left_out,
            documents: found.documents,
            lines: found.lines,
            unresolved,
            next_offset: found.next_offset,
        };
        Answer::of(
            conflicts.len(),
            &Output {
                says,
                untrusted: Found { conflicts },
            },
        )
    }
}
