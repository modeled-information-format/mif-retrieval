//! What a graph that is loaded from an index holds: what the principal may
//! see, as it is at the instant.

#[cfg(test)]
mod loading {
    use std::collections::BTreeSet;
    use std::path::Path;

    use mif_retrieval_core::{
        Citation, DocId, DocMeta, Edge, EdgeOrigin, Instant, Names, Principal, Section,
    };
    use mif_retrieval_graph::{
        Beside, ConflictKind, ConflictQuery, Direction, Follow, Graph, Page, RelationshipQuery,
        Standing, Texts,
    };
    use mif_retrieval_store::{DocRows, Filter, Index};
    use serde_json::json;

    const PAGE: Page = Page {
        limit: 100,
        offset: 0,
    };

    fn at(text: &str) -> Instant {
        Instant::parse(text).unwrap()
    }

    fn id(n: usize) -> DocId {
        DocId::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
    }

    fn who(scopes: &[&str]) -> Principal {
        Principal {
            subject: "test".to_string(),
            scopes: scopes
                .iter()
                .map(|s| s.parse().unwrap())
                .collect::<BTreeSet<_>>(),
        }
    }

    /// The document `n` in `scope`, with edges as type, origin, target, and
    /// whether they are derived inverses that lead to `n`.
    fn rows(n: usize, scope: &str, edges: Vec<Edge>) -> DocRows {
        let meta: DocMeta = serde_json::from_value(json!({
            "id": id(n).as_str(),
            "acl_scope": scope,
            "source": format!("d{n}.md"),
            "title": format!("Document {n}"),
            "created": "2026-01-01T00:00:00Z",
            "content_hash": "h",
            "pii_findings": 0,
            "indexed_at": "2026-01-01T00:00:00Z",
        }))
        .unwrap();
        DocRows {
            meta,
            edges,
            sections: vec![Section {
                heading: None,
                text: "The limit is 45 widgets a day ([x](/d1.md)).".to_string(),
                start_line: 7,
                end_line: 7,
            }],
            passages: Vec::new(),
            vectors: Vec::new(),
            names: Names::default(),
            entity_vectors: Vec::new(),
        }
    }

    fn edge(from: usize, edge_type: &str, to: usize, ord: u32) -> Edge {
        Edge {
            origin_doc: id(from),
            src: id(from),
            dst: Some(id(to)),
            dst_raw: format!("/d{to}.md"),
            edge_type: edge_type.to_string(),
            strength: 1.0,
            origin: EdgeOrigin::Relationship,
            role: None,
            derived: false,
            ord,
            valid_from: None,
            valid_until: None,
            metadata: serde_json::Value::Null,
        }
    }

    /// The inverse that the indexer derives from `edge`.
    fn inverse(edge: &Edge, edge_type: &str) -> Edge {
        Edge {
            src: edge.dst.clone().unwrap(),
            dst: Some(edge.src.clone()),
            dst_raw: String::new(),
            edge_type: edge_type.to_string(),
            derived: true,
            ..edge.clone()
        }
    }

    fn index(name: &str, documents: &[DocRows]) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("graph-{name}.db"));
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
        let mut index = Index::open(&path).unwrap();
        let writer = index.writer().unwrap();
        for rows in documents {
            writer.put_rows(rows).unwrap();
        }
        writer.commit().unwrap();
        index
    }

    fn load(index: &Index, scopes: &[&str], when: &str) -> Graph {
        Graph::load(index, &who(scopes), at(when)).unwrap()
    }

    fn around(graph: &Graph, n: usize) -> (Vec<DocId>, usize) {
        let found = graph
            .neighborhood(&id(n), 2, PAGE, &Follow::default())
            .unwrap();
        let nodes = found.nodes.into_iter().map(|node| node.id).collect();
        (nodes, found.omitted.unresolved)
    }

    const ALL: [&str; 2] = ["local/_local", "other/board"];

    /// 1 → 2 (another scope) → 3, and 2 supersedes 3.
    fn scoped(name: &str) -> Index {
        let uses = edge(1, "uses", 2, 0);
        let replaces = edge(2, "supersedes", 3, 0);
        let by = inverse(&replaces, "superseded-by");
        let one = vec![uses.clone(), inverse(&uses, "used-by")];
        index(
            name,
            &[
                rows(1, ALL[0], one),
                rows(2, ALL[1], vec![replaces, by]),
                rows(3, ALL[0], Vec::new()),
            ],
        )
    }

    #[test]
    fn a_document_out_of_scope_is_as_if_it_did_not_exist() {
        let index = scoped("scopes");
        let all = load(&index, &ALL, "2026-06-01");
        assert_eq!(around(&all, 1), (vec![id(1), id(2), id(3)], 0));
        assert_eq!(all.standing(&id(3)), Some(Standing::Superseded));

        let local = load(&index, &ALL[..1], "2026-06-01");
        assert_eq!(around(&local, 1), (vec![id(1)], 1));
        assert_eq!(around(&local, 3), (vec![id(3)], 0));
        assert_eq!(local.standing(&id(3)), Some(Standing::Current));
        assert_eq!(local.standing(&id(2)), None);
        assert!(
            local
                .neighborhood(&id(2), 1, PAGE, &Follow::default())
                .is_err()
        );
        assert!(
            local
                .paths(&id(1), &id(2), 4, 3, &Follow::default())
                .is_err()
        );
        let path = local
            .paths(&id(1), &id(3), 4, 3, &Follow::default())
            .unwrap();
        assert_eq!(path.hops, None);
        let query = RelationshipQuery::of(vec![id(1), id(3)]);
        let listed = serde_json::to_string(&local.relationships(&query).unwrap()).unwrap();
        assert!(!listed.contains(id(2).as_str()));
        let filter = Filter::default();
        let changes = local.changes(at("2025-01-01"), at("2027-01-01"), &filter, PAGE);
        assert_eq!(changes.total, 0);

        // Nor do its lines rest on anything.
        let old = ["A limit of 45 widgets a day".to_string()];
        let lines = |graph: &Graph, scopes: &[&str]| {
            let texts = Texts::load(&index, &who(scopes)).unwrap();
            let found = graph.dependents(&texts, &id(1), &old, false, PAGE).unwrap();
            let found = found
                .dependents
                .into_iter()
                .map(|line| (line.id, line.line));
            found.collect::<Vec<_>>()
        };
        assert_eq!(lines(&all, &ALL), [(id(2), 7)]);
        assert_eq!(lines(&local, &ALL[..1]), [(id(3), 7)]);
        // Texts of more than the graph has change nothing.
        assert_eq!(lines(&local, &ALL), [(id(3), 7)]);
    }

    /// Document 1 states a cost and links 2, of another scope, which states
    /// it, and 3, which does not. It says that it uses 2, and cites a page.
    /// A line of document 4 opens with a link to 2 and says that it uses 3,
    /// and a line of document 5 links 2 and then says that "it" uses 3,
    /// which may be said of 5 or of 2. Document 6 links 2 and says "which
    /// uses" 3, which is said of 2.
    #[test]
    fn a_document_out_of_scope_is_no_source_and_no_target_of_a_conflict() {
        use ConflictKind::{CitationNotLinked, Figure, RelationshipNotDeclared};
        let text = |n: usize, text: &str, edges: Vec<Edge>| {
            let mut rows = rows(n, ALL[usize::from(n == 2)], edges);
            rows.sections[0].text = text.to_string();
            rows
        };
        let mut one = text(
            1,
            "Costs 40 a day per [x](/d2.md) and [y](/d3.md). Uses [x](/d2.md).",
            Vec::new(),
        );
        one.names.citations = vec![Citation {
            url: "https://example.test/a".to_string(),
            title: None,
            role: None,
            citation_type: None,
            relevance: None,
        }];
        let two = text(2, "Costs 40 a day, and 7 at night.", Vec::new());
        // The graph knows the type from a document that all may see.
        let three = text(3, "Nothing is costed here.", vec![edge(3, "uses", 1, 0)]);
        let four = text(4, "- [x](/d2.md): a store. Uses [y](/d3.md).", Vec::new());
        let five = text(5, "See [x](/d2.md). It uses [y](/d3.md).", Vec::new());
        let six = text(6, "See [x](/d2.md), which uses [y](/d3.md).", Vec::new());
        let index = index("conflicts", &[one, two, three, four, five, six]);
        let found = |scopes: &[&str]| {
            let graph = load(&index, scopes, "2026-06-01");
            let texts = Texts::load(&index, &who(&ALL)).unwrap();
            let beside = Beside::load(&index, &who(scopes)).unwrap();
            let query = ConflictQuery {
                ids: None,
                kinds: vec![Figure, CitationNotLinked, RelationshipNotDeclared],
                include_expired: false,
                page: PAGE,
            };
            graph.conflicts(&texts, &beside, &query)
        };
        let listed = |scopes: &[&str]| {
            let found = found(scopes).conflicts.into_iter();
            let found = found.map(|c| {
                let of = c.id.map_or(c.docs, |id| vec![id]);
                assert!(c.candidates.is_empty() || c.candidates == [id(5), id(2)]);
                let about = c.about.or_else(|| c.candidates.get(1).cloned());
                (c.kind, of, c.sources, about, c.target)
            });
            found.collect::<Vec<_>>()
        };
        let undeclared = |doc: usize, about: Option<DocId>, target: usize| {
            let of = (RelationshipNotDeclared, vec![id(doc)], vec![]);
            (of.0, of.1, of.2, about, Some(id(target)))
        };
        assert_eq!(
            listed(&ALL),
            [
                undeclared(1, None, 2),
                // The line of 4 is about 2, which declares nothing to 3.
                undeclared(4, Some(id(2)), 3),
                // In 5, "it" is 5 or 2, the last document linked before
                // it, and neither declares it: both are named.
                undeclared(5, Some(id(2)), 3),
                // In 6, "which" is 2.
                undeclared(6, Some(id(2)), 3),
                (CitationNotLinked, vec![id(1)], vec![], None, None),
            ]
        );
        // The one that states the cost cannot be seen: it is no source, the
        // link to it is no link, and nothing is stated toward it. The line
        // of 4 opens with a link to it, so what the line is about is not
        // known: it states nothing, 4 is not blamed, and the hidden one is
        // not named. In 5 no link that can be seen comes before "it", which
        // is then 5 alone. In 6 "which" is something that cannot be seen:
        // nothing is stated, and 6 is not blamed.
        assert_eq!(
            listed(&ALL[..1]),
            [
                (Figure, vec![id(1)], vec![id(3)], None, None),
                undeclared(5, None, 3),
                (CitationNotLinked, vec![id(1)], vec![], None, None),
            ]
        );
        let (all, local) = (found(&ALL), found(&ALL[..1]));
        assert_eq!((all.documents, local.documents), (6, 5));
        let local = serde_json::to_string(&local).unwrap();
        assert!(
            !local.contains(id(2).as_str()) && !local.contains("d2.md\""),
            "{local}"
        );
        // Nor are its summary and citations loaded, or its own conflicts found.
        let cited = index.cited(&who(&ALL[..1])).unwrap();
        let ids: Vec<DocId> = cited.into_iter().map(|doc| doc.id).collect();
        assert_eq!(ids, [id(1), id(3), id(4), id(5), id(6)]);
        let other = found(&ALL[1..]);
        assert_eq!((other.documents, other.lines, other.total), (1, 0, 0));
    }

    #[test]
    fn a_relationship_is_listed_once_from_each_end_and_its_inverse_is_not() {
        let index = scoped("inverse");
        let graph = load(&index, &ALL, "2026-06-01");
        assert_eq!(
            graph.types().into_iter().collect::<Vec<_>>(),
            ["supersedes", "uses"]
        );
        let query = RelationshipQuery::of(vec![id(2)]);
        let found = graph.relationships(&query).unwrap().relationships;
        let found: Vec<_> = found.iter().map(|r| (&*r.edge_type, r.direction)).collect();
        assert_eq!(
            found,
            [
                ("supersedes", Direction::Outgoing),
                ("uses", Direction::Incoming)
            ]
        );
    }

    #[test]
    fn a_relationship_holds_within_its_own_window() {
        let windowed = Edge {
            valid_from: Some(at("2026-03-01")),
            valid_until: Some(at("2026-04-01")),
            ..edge(1, "uses", 2, 0)
        };
        let replaces = Edge {
            edge_type: "supersedes".to_string(),
            ord: 1,
            ..windowed.clone()
        };
        let documents = [
            rows(1, ALL[0], vec![windowed, replaces]),
            rows(2, ALL[0], Vec::new()),
        ];
        let index = index("window", &documents);
        for (when, held) in [
            ("2026-02-01", false),
            ("2026-03-01", true),
            ("2026-04-01", false),
        ] {
            let graph = load(&index, &ALL, when);
            assert_eq!(
                around(&graph, 1).0.len(),
                if held { 2 } else { 1 },
                "{when}"
            );
            let path = graph.paths(&id(1), &id(2), 4, 3, &Follow::default());
            assert_eq!(path.unwrap().hops.is_some(), held, "{when}");
            let standing = if held {
                Standing::Superseded
            } else {
                Standing::Current
            };
            assert_eq!(graph.standing(&id(2)), Some(standing), "{when}");
            let query = RelationshipQuery::of(vec![id(1)]);
            let listed = graph.relationships(&query).unwrap();
            let counts = (listed.total, listed.excluded_expired);
            assert_eq!(counts, if held { (2, 0) } else { (0, 2) }, "{when}");
            let expired = Follow {
                include_expired: true,
                ..Follow::default()
            };
            let found = graph.neighborhood(&id(1), 1, PAGE, &expired).unwrap();
            assert_eq!(found.edges.len(), 2, "{when}");
        }
    }

    #[test]
    fn a_document_that_says_it_is_superseded_is() {
        let by = edge(1, "superseded-by", 2, 0);
        let replaces = inverse(&by, "supersedes");
        let documents = [
            rows(1, ALL[0], vec![by, replaces]),
            rows(2, ALL[0], Vec::new()),
        ];
        let graph = load(&index("by", &documents), &ALL, "2026-06-01");
        assert_eq!(graph.standing(&id(1)), Some(Standing::Superseded));
        assert_eq!(graph.current_version(&id(1)), Some(&id(2)));
    }

    #[test]
    fn only_typed_relationships_are_followed() {
        let of = |origin, to, ord| Edge {
            origin,
            ..edge(1, "uses", to, ord)
        };
        let edges = vec![
            of(EdgeOrigin::BodyLink, 2, 0),
            of(EdgeOrigin::Citation, 3, 0),
            of(EdgeOrigin::Lineage, 3, 0),
        ];
        let documents = [
            rows(1, ALL[0], edges),
            rows(2, ALL[0], Vec::new()),
            rows(3, ALL[0], Vec::new()),
        ];
        let graph = load(&index("origins", &documents), &ALL, "2026-06-01");
        assert_eq!(around(&graph, 1), (vec![id(1), id(2)], 0));
    }

    #[test]
    fn changes_pass_the_filter_when_either_document_does() {
        let mut old = rows(3, ALL[0], Vec::new());
        old.meta.namespace = Some("board/notes".to_string());
        let new = rows(2, ALL[0], vec![edge(2, "supersedes", 3, 0)]);
        let graph = load(&index("filter", &[old, new]), &ALL, "2026-06-01");
        for (namespace, total) in [("board", 1), ("boar", 0), ("board/notes", 1)] {
            let filter = Filter {
                namespaces: vec![namespace.to_string()],
                ..Filter::default()
            };
            let found = graph.changes(at("2025-01-01"), at("2027-01-01"), &filter, PAGE);
            assert_eq!(
                (found.total, found.superseded),
                (total, total),
                "{namespace}"
            );
        }
    }
}
