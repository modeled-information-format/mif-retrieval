//! The typed graph questions are built from.

use std::collections::{BTreeMap, BTreeSet};

use mif_retrieval_core::{DocId, Edge, EdgeOrigin, Instant, Window};

use crate::config::{CorpusRules, EdgeRule};
use crate::corpus::{Corpus, CorpusDoc};
use crate::gold::PathEdge;

/// An allowed edge between two documents of the corpus.
pub(crate) struct Link<'a> {
    pub(crate) src: &'a CorpusDoc,
    pub(crate) dst: &'a CorpusDoc,
    pub(crate) rule: &'a EdgeRule,
    /// Validity of the edge and both its ends.
    pub(crate) window: Window,
    /// Whether this is the reading of a symmetric edge against its direction.
    pub(crate) reversed: bool,
}

impl Link<'_> {
    pub(crate) fn path_edge(&self) -> PathEdge {
        let (src, dst) = if self.reversed {
            (self.dst, self.src)
        } else {
            (self.src, self.dst)
        };
        PathEdge {
            src: src.id.clone(),
            edge_type: self.rule.edge_type.clone(),
            dst: dst.id.clone(),
        }
    }
}

/// Groups of links keyed by a document and an edge type.
pub(crate) type Groups<'g, 'a> = BTreeMap<(&'a DocId, &'a str), Vec<&'g Link<'a>>>;

/// The documents and allowed edges questions are built from.
pub(crate) struct Graph<'a> {
    pub(crate) rules: &'a CorpusRules,
    /// Documents a question may name, with their validity.
    pub(crate) docs: Vec<(&'a CorpusDoc, Window)>,
    pub(crate) links: Vec<Link<'a>>,
    /// `(document, edge type)` pairs with an edge that has no link: its target
    /// is dangling, excluded, or not a document.
    pub(crate) unlinked: BTreeSet<(&'a DocId, &'a str)>,
}

impl<'a> Graph<'a> {
    pub(crate) fn new(corpus: &'a Corpus, rules: &'a CorpusRules) -> Self {
        let mut titles: BTreeMap<&str, usize> = BTreeMap::new();
        for doc in corpus.docs() {
            *titles.entry(doc.title.as_str()).or_default() += 1;
        }
        // A question names a document by title, so the title must be unique.
        let usable =
            |doc: &CorpusDoc| titles.get(doc.title.as_str()) == Some(&1) && !rules.excludes(doc);
        let docs: Vec<_> = corpus
            .docs()
            .iter()
            .filter(|d| usable(d))
            .map(|d| (d, Window::of_document(&d.projection)))
            .collect();
        let windows: BTreeMap<&DocId, Window> = docs.iter().map(|(d, w)| (&d.id, *w)).collect();

        let (links, unlinked) = links(corpus, rules, &windows);
        Self {
            rules,
            docs,
            links,
            unlinked,
        }
    }

    pub(crate) fn at(&self, at: Instant) -> impl Iterator<Item = &Link<'a>> {
        self.links.iter().filter(move |l| l.window.contains(at))
    }

    /// Links valid at `at`, by source and type.
    pub(crate) fn forward(&self, at: Instant) -> Groups<'_, 'a> {
        group(self.at(at), |l| l.src)
    }

    /// Links valid at `at`, by target and type.
    pub(crate) fn backward(&self, at: Instant) -> Groups<'_, 'a> {
        group(self.at(at), |l| l.dst)
    }

    /// Whether an allowed edge joins the two documents, in either direction
    /// and at any time.
    pub(crate) fn adjacent(&self, a: &CorpusDoc, b: &CorpusDoc) -> bool {
        self.links.iter().any(|l| {
            (l.src.id == a.id && l.dst.id == b.id) || (l.src.id == b.id && l.dst.id == a.id)
        })
    }
}

/// The allowed edges of `corpus` between documents in `windows`, and the
/// `(document, edge type)` pairs with an edge that gives no link.
fn links<'a>(
    corpus: &'a Corpus,
    rules: &'a CorpusRules,
    windows: &BTreeMap<&'a DocId, Window>,
) -> (Vec<Link<'a>>, BTreeSet<(&'a DocId, &'a str)>) {
    let mut links: Vec<Link<'a>> = Vec::new();
    let mut unlinked = BTreeSet::new();
    for edge in corpus.edges().filter(|e| is_typed(e.origin)) {
        let Some(rule) = rules.edges.iter().find(|r| r.edge_type == edge.edge_type) else {
            continue;
        };
        let Some((src, dst, window)) = ends(corpus, windows, edge) else {
            unlinked.insert((&edge.src, rule.edge_type.as_str()));
            continue;
        };
        let readings = [(src, dst, false), (dst, src, true)];
        for (src, dst, reversed) in readings.into_iter().take(1 + usize::from(rule.symmetric)) {
            let known = links.iter().any(|l| {
                l.src.id == src.id && l.dst.id == dst.id && l.rule.edge_type == rule.edge_type
            });
            if !known {
                links.push(Link {
                    src,
                    dst,
                    rule,
                    window,
                    reversed,
                });
            }
        }
    }
    (links, unlinked)
}

const fn is_typed(origin: EdgeOrigin) -> bool {
    matches!(origin, EdgeOrigin::Relationship | EdgeOrigin::BodyLink)
}

/// Both ends of `edge` and its validity, when both are in `windows`.
fn ends<'a>(
    corpus: &'a Corpus,
    windows: &BTreeMap<&'a DocId, Window>,
    edge: &'a Edge,
) -> Option<(&'a CorpusDoc, &'a CorpusDoc, Window)> {
    let target = edge.dst.as_ref().filter(|dst| **dst != edge.src)?;
    let own = Window {
        from: edge.valid_from,
        until: edge.valid_until,
    };
    let window = own
        .intersect(windows.get(&edge.src)?)
        .intersect(windows.get(target)?);
    Some((corpus.get(&edge.src)?, corpus.get(target)?, window))
}

pub(crate) fn group<'g, 'a: 'g>(
    links: impl Iterator<Item = &'g Link<'a>>,
    end: impl Fn(&Link<'a>) -> &'a CorpusDoc,
) -> Groups<'g, 'a> {
    let mut out: Groups<'g, 'a> = BTreeMap::new();
    for link in links {
        out.entry((&end(link).id, link.rule.edge_type.as_str()))
            .or_default()
            .push(link);
    }
    out
}
