//! The tools that follow relationships.

use mif_retrieval_core::{DocId, Instant, Stage};
use mif_retrieval_graph::{
    Counts, Direction, Graph, MAX_DEPTH, MAX_HOPS, MAX_NEIGHBORHOOD_DEPTH, MAX_PATH_STEPS, Omitted,
    PathStep, Related, RelationshipQuery, Texts, Via,
};
use mif_retrieval_store::Filter;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::answer::{Answer, DocRef, Listed};
use crate::engine::{Engine, Work, known_types, resolve};
use crate::envelope::{Name, Text};
use crate::{ToolError, args};

/// The most documents whose relationships are listed together.
const MAX_CONCEPTS: usize = 10;
/// How much of a document's text stands for it in a neighborhood.
const BEGINNING: usize = 300;

/// `counts` with the types as names.
pub fn named_counts(counts: &Counts) -> Value {
    let side = |counts: &std::collections::BTreeMap<String, usize>| {
        let counts = counts
            .iter()
            .map(|(edge_type, n)| (edge_type.clone(), json!(n)));
        counts.collect::<Map<String, Value>>()
    };
    json!({"outgoing": side(&counts.outgoing), "incoming": side(&counts.incoming)})
}

/// A relationship of a listing.
#[derive(Serialize)]
struct Row {
    hop: usize,
    from: DocId,
    #[serde(rename = "type")]
    edge_type: Name,
    direction: Direction,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<DocRef>,
    /// The target as written, when it leads to no document.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<Name>,
    strength: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    counts: Option<Value>,
}

impl Row {
    fn of(graph: &Graph, related: Related) -> Self {
        Self {
            hop: related.hop,
            from: related.from,
            edge_type: Name(related.edge_type),
            direction: related.direction,
            to: related.to.and_then(|id| DocRef::of(graph, &id)),
            target: related.target.map(Name),
            strength: related.strength,
            counts: related.counts.as_ref().map(named_counts),
        }
    }
}

#[derive(Serialize)]
struct RelationshipsSay {
    #[serde(flatten)]
    listed: Listed,
    /// With a second document: the hops to it; null when nothing leads there.
    #[serde(skip_serializing_if = "Option::is_none")]
    hops: Option<Value>,
}

#[derive(Serialize)]
struct NeighborhoodSays {
    as_of: Instant,
    total_nodes: usize,
    total_edges: usize,
    omitted: Omitted,
}

#[derive(Serialize)]
struct Neighbor {
    #[serde(flatten)]
    doc: DocRef,
    hop: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<Text>,
}

#[derive(Serialize)]
struct Between {
    from: DocId,
    #[serde(rename = "type")]
    edge_type: Name,
    to: DocId,
}

#[derive(Serialize)]
struct PathsSay {
    as_of: Instant,
    /// Null when there is no path.
    hops: Option<usize>,
    total: u64,
}

#[derive(Serialize)]
struct OnPath {
    #[serde(flatten)]
    doc: DocRef,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    to_next: Vec<WayOn>,
}

#[derive(Serialize)]
struct WayOn {
    #[serde(rename = "type")]
    edge_type: Name,
    direction: Direction,
}

#[derive(Serialize)]
struct DependentsSay {
    #[serde(flatten)]
    listed: Listed,
    concepts: usize,
}

#[derive(Serialize)]
struct Dependent {
    doc: DocRef,
    line: usize,
    text: Text,
    /// The line of the call that it rests on. It is the caller's, but quotes
    /// the document that changed.
    rests_on: Name,
    via: Via,
    shared_sources: Vec<DocRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    shared_figures: Vec<Name>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    declares: Vec<Name>,
}

#[derive(Serialize)]
struct ChangesSay {
    since: Instant,
    until: Instant,
    total: usize,
    superseded: usize,
    ended: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}

impl Engine {
    pub(crate) fn relationships(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work,
    ) -> Result<Answer, ToolError> {
        let asked: args::ListRelationships = args::read(arguments)?;
        let names = asked.concept.list();
        args::within("the number of concept", names.len(), 1, MAX_CONCEPTS)?;
        args::within("the length of path", asked.path.len(), 0, MAX_PATH_STEPS)?;
        let depth = args::within("depth", asked.depth.unwrap_or(1), 1, MAX_DEPTH)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        known_types(&graph, &asked.types)?;
        known_types(&graph, asked.path.iter().map(|hop| &hop.edge_type))?;
        let concepts: Result<Vec<DocId>, _> =
            names.iter().map(|name| resolve(&graph, name)).collect();
        let path_to = asked.path_to.as_deref().map(|name| resolve(&graph, name));
        let path = asked.path.into_iter().map(|hop| PathStep {
            edge_type: hop.edge_type,
            direction: match hop.direction {
                args::OneWay::Outgoing => Direction::Outgoing,
                args::OneWay::Incoming => Direction::Incoming,
            },
        });
        let query = RelationshipQuery {
            concepts: concepts?,
            combine: asked.combine.into(),
            depth,
            follow: args::follow(asked.types, asked.direction, asked.include_expired),
            path: path.collect(),
            path_to: path_to.transpose()?,
            neighbor_counts: asked.neighbor_counts,
            counts_only: asked.counts_only,
            page: args::page(asked.limit, 50, asked.offset),
        };
        let found = work.step(Stage::Graph, |_| graph.relationships(&query))?;
        let concepts: Vec<Value> = found
            .concepts
            .iter()
            .map(|c| {
                let counts = named_counts(&c.relationship_counts);
                json!({"concept": DocRef::of(&graph, &c.id), "relationship_counts": counts})
            })
            .collect();
        let says = RelationshipsSay {
            listed: Listed {
                as_of: graph.at(),
                total: found.total,
                excluded_expired: found.excluded_expired,
                next_offset: found.next_offset,
            },
            hops: query.path_to.is_some().then(|| json!(found.hops)),
        };
        let types: Vec<Name> = found.types.into_iter().map(Name).collect();
        let rows = found.relationships.into_iter();
        let rows: Vec<Row> = rows.map(|row| Row::of(&graph, row)).collect();
        Answer::new(
            rows.len(),
            &says,
            &json!({"concepts": concepts, "types": types, "relationships": rows}),
        )
    }

    pub(crate) fn neighborhood(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work,
    ) -> Result<Answer, ToolError> {
        let asked: args::ExpandNeighborhood = args::read(arguments)?;
        let depth = asked.depth.unwrap_or(1);
        let depth = args::within("depth", depth, 1, MAX_NEIGHBORHOOD_DEPTH)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        known_types(&graph, &asked.types)?;
        let follow = args::follow(asked.types, asked.direction, asked.include_expired);
        let limit = asked.limit.unwrap_or(25);
        let found = work.step(Stage::Graph, |_| {
            graph.neighborhood(&asked.id, depth, limit, &follow)
        })?;
        let mut nodes = Vec::with_capacity(found.nodes.len());
        for node in found.nodes {
            let text = if asked.include_text {
                self.beginning(&node.id, work)?
            } else {
                None
            };
            let doc = DocRef::of(&graph, &node.id);
            nodes.extend(doc.map(|doc| Neighbor {
                doc,
                hop: node.hop,
                text,
            }));
        }
        let edges = found.edges.into_iter().map(|edge| Between {
            from: edge.from,
            edge_type: Name(edge.edge_type),
            to: edge.to,
        });
        let edges: Vec<Between> = edges.collect();
        let says = NeighborhoodSays {
            as_of: graph.at(),
            total_nodes: found.total_nodes,
            total_edges: found.total_edges,
            omitted: found.omitted,
        };
        Answer::new(nodes.len(), &says, &json!({"nodes": nodes, "edges": edges}))
    }

    /// The summary of `id`, or else the beginning of its text.
    fn beginning(&self, id: &DocId, work: &mut Work) -> Result<Option<Text>, ToolError> {
        let rows = self.rows(work, id)?;
        let text = rows.and_then(|rows| {
            let first = rows.passages.into_iter().next().map(|p| p.body);
            rows.meta.summary.or(first)
        });
        Ok(text.map(|text| Text {
            doc: id.clone(),
            text: text.chars().take(BEGINNING).collect(),
        }))
    }

    pub(crate) fn paths(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work,
    ) -> Result<Answer, ToolError> {
        let asked: args::FindPath = args::read(arguments)?;
        let hops = args::within("max_hops", asked.max_hops.unwrap_or(4), 1, MAX_HOPS)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        known_types(&graph, &asked.types)?;
        let follow = args::follow(asked.types, asked.direction, asked.include_expired);
        let limit = asked.limit.unwrap_or(3);
        let found = work.step(Stage::Graph, |_| {
            graph.paths(&asked.from, &asked.to, hops, limit, &follow)
        })?;
        let on_path = |step: mif_retrieval_graph::Step| {
            let ways = step.to_next.into_iter().map(|way| WayOn {
                edge_type: Name(way.edge_type),
                direction: way.direction,
            });
            let to_next = ways.collect();
            DocRef::of(&graph, &step.id).map(|doc| OnPath { doc, to_next })
        };
        let paths = found.paths.into_iter();
        let paths: Vec<Vec<OnPath>> = paths
            .map(|path| path.into_iter().filter_map(on_path).collect())
            .collect();
        let says = PathsSay {
            as_of: graph.at(),
            hops: found.hops,
            total: found.total,
        };
        Answer::new(paths.len(), &says, &json!({ "paths": paths }))
    }

    pub(crate) fn dependents(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work,
    ) -> Result<Answer, ToolError> {
        let asked: args::ListDependents = args::read(arguments)?;
        args::within("the number of old_lines", asked.old_lines.len(), 1, 50)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        let id = resolve(&graph, &asked.concept)?;
        let who = &self.settings.who;
        let page = args::page(asked.limit, 25, asked.offset);
        let found = work.step(Stage::Graph, |index| {
            let texts = Texts::load(index, who)?;
            graph.dependents(&texts, &id, &asked.old_lines, asked.include_expired, page)
        })?;
        let names = |list: Vec<String>| list.into_iter().map(Name).collect();
        let lines = found.dependents.into_iter().filter_map(|line| {
            Some(Dependent {
                doc: DocRef::of(&graph, &line.id)?,
                line: line.line,
                text: Text {
                    doc: line.id,
                    text: line.text,
                },
                rests_on: Name(line.rests_on),
                via: line.via,
                shared_sources: DocRef::all(&graph, &line.shared_sources),
                shared_figures: names(line.shared_figures),
                declares: names(line.declares),
            })
        });
        let lines: Vec<Dependent> = lines.collect();
        let says = DependentsSay {
            listed: Listed {
                as_of: graph.at(),
                total: found.total,
                excluded_expired: found.excluded_expired,
                next_offset: found.next_offset,
            },
            concepts: found.concepts,
        };
        Answer::new(lines.len(), &says, &json!({ "dependents": lines }))
    }

    pub(crate) fn changes(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work,
    ) -> Result<Answer, ToolError> {
        let asked: args::ListChanges = args::read(arguments)?;
        let until = asked.until.unwrap_or(now);
        if asked.since > until {
            let reason = "`since` must not be after `until`".to_string();
            return Err(ToolError::Argument(reason));
        }
        let graph = self.graph(work, until)?;
        let filter = Filter {
            namespaces: asked.namespace.list(),
            entity_types: asked.entity_type.list(),
            concept_types: asked.concept_type.list(),
            at: None,
        };
        let page = args::page(asked.limit, 50, asked.offset);
        let found = work.stages.time(Stage::Graph, || {
            graph.changes(asked.since, until, &filter, page)
        });
        let changes = found.changes.iter().map(|change| {
            let mut row = json!({
                "kind": change.kind,
                "at": change.at,
                "from": DocRef::of(&graph, &change.from),
            });
            if let Some(to) = &change.to {
                row["to"] = json!(DocRef::of(&graph, to));
            }
            if let Some(reason) = &change.reason {
                row["reason"] = json!(reason);
            }
            if !change.replaced_by.is_empty() {
                row["replaced_by"] = json!(DocRef::all(&graph, &change.replaced_by));
            }
            row
        });
        let changes: Vec<Value> = changes.collect();
        let says = ChangesSay {
            since: asked.since,
            until,
            total: found.total,
            superseded: found.superseded,
            ended: found.ended,
            next_offset: found.next_offset,
        };
        Answer::new(changes.len(), &says, &json!({ "changes": changes }))
    }
}
