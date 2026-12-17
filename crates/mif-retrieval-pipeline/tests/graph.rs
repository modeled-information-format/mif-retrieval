//! What relationships add to a search, and for which questions.

#[cfg(test)]
mod graph {
    use std::path::Path;

    use mif_retrieval_core::{DocId, Instant, Principal};
    use mif_retrieval_models::{Embedder, ModelError, ModelId};
    use mif_retrieval_pipeline::{Found, Mode, Query, Route, Routing, Searcher, Walk};
    use mif_retrieval_store::Index;
    use rusqlite::{Connection, params};

    struct Fixed(ModelId);

    impl Embedder for Fixed {
        fn id(&self) -> &ModelId {
            &self.0
        }
        fn dims(&self) -> usize {
            2
        }
        fn count_tokens(&self, text: &str) -> usize {
            text.len()
        }
        fn embed_passages(&self, _: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            Ok(Vec::new())
        }
        fn embed_query(&self, _: &str) -> Result<Vec<f32>, ModelError> {
            Ok(vec![1.0, 0.0])
        }
    }

    fn model() -> ModelId {
        ModelId {
            repository: "a/b".to_string(),
            revision: "0".repeat(40),
        }
    }

    fn id(n: usize) -> DocId {
        DocId::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
    }

    /// The documents "Document 1" to "Document 60", each farther from every
    /// question than the one before, and edges as source, type, and target.
    fn index(name: &str, edges: &[(usize, &str, usize)]) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("graph-{name}.db"));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        let mut db = Connection::open(&path).unwrap();
        let db = db.transaction().unwrap();
        for (key, value) in [
            ("embedder", model().repository),
            ("embedder_revision", model().revision),
            ("dims", "2".to_string()),
        ] {
            db.execute("INSERT INTO index_meta VALUES (?1, ?2)", [key, &value])
                .unwrap();
        }
        let bytes = |a: f32, b: f32| [a.to_le_bytes(), b.to_le_bytes()].concat();
        for (n, away) in (1_usize..=60).zip(1_u16..) {
            let (id, title) = (id(n).to_string(), format!("Document {n}"));
            db.execute(
                "INSERT INTO doc_meta (id, acl_scope, source, title, content_hash, indexed_at) \
                 VALUES (?1, 'local/_local', ?1, ?2, 'h', '2026-01-01T00:00:00.000000Z')",
                [&id, &title],
            )
            .unwrap();
            db.execute(
                "INSERT INTO passages (doc_id, ord, header, body, dim, vector) \
                 VALUES (?1, 0, '', 'text', 2, ?2)",
                params![id, bytes(1.0, f32::from(away) / 10.0)],
            )
            .unwrap();
            db.execute(
                "INSERT INTO aliases (alias, target, kind, source_doc) VALUES (?1, ?2, 'title', ?2)",
                [&title, &id],
            )
            .unwrap();
        }
        for (ord, (src, edge_type, dst)) in edges.iter().enumerate() {
            db.execute(
                "INSERT INTO edges (origin_doc, origin, ord, derived, src_id, dst_id, dst_raw, \
                 type, strength, indexed_at) \
                 VALUES (?1, 'relationship', ?2, 0, ?1, ?3, 'x', ?4, 1.0, '2026-01-01')",
                params![id(*src).as_str(), ord, id(*dst).as_str(), edge_type],
            )
            .unwrap();
        }
        db.commit().unwrap();
        index
    }

    const ROUTING: &str = "damping = 0.5\ntyped_weights = false\n[relational]\ngraph = \"rank\"\n";

    fn search(index: &Index, text: &str, mode: Mode, walk: Walk) -> Found {
        let embedder = Fixed(model());
        let searcher = Searcher::new(index, &embedder)
            .unwrap()
            .with_routing(Routing::parse(ROUTING).unwrap())
            .with_walk(walk);
        let query = Query {
            text: text.to_string(),
            mode,
            ..Query::default()
        };
        let now = Instant::parse("2026-06-01").unwrap();
        searcher
            .search(&query, &Principal::implicit_local(), now)
            .unwrap()
    }

    fn place(found: &Found, n: usize) -> Option<usize> {
        found.documents.iter().position(|c| c.doc == id(n))
    }

    const EDGES: [(usize, &str, usize); 2] = [(58, "uses", 59), (59, "uses", 60)];

    #[test]
    fn a_document_that_only_a_relationship_leads_to_is_found() {
        let index = index("found", &EDGES);
        let text = "What uses Document 60?";
        let plain = search(&index, text, Mode::Hybrid, Walk::Rank);
        assert_eq!((place(&plain, 59), plain.graph.is_none()), (None, true));

        let found = search(&index, text, Mode::Graph, Walk::Rank);
        assert!(place(&found, 59).is_some());
        let trace = found.graph.unwrap();
        assert_eq!(trace.links[0].mention.as_deref(), Some("Document 60"));
        assert_eq!(trace.reached[&id(58)], 2);
        assert!(trace.seeds.contains(&id(60)));
        assert_eq!(trace.ties.len(), 2);

        let only = search(&index, text, Mode::Graph, Walk::Names);
        let found: Vec<DocId> = only.documents.iter().map(|c| c.doc.clone()).collect();
        assert_eq!(found, [id(60), id(59), id(58)]);
        let nothing = search(&index, "What is it?", Mode::Graph, Walk::Names);
        assert!(nothing.documents.is_empty());
    }

    #[test]
    fn neighbors_of_the_best_are_found() {
        let index = index("neighbors", &[(2, "uses", 60), (40, "uses", 59)]);
        let found = search(&index, "text", Mode::Graph, Walk::Neighbors);
        assert!(place(&found, 60).is_some());
        // Only the first ten lead on.
        assert!(place(&found, 59).is_none());
    }

    #[test]
    fn the_routing_says_when_the_graph_takes_part() {
        let index = index("routing", &EDGES);
        for (text, route, graph) in [
            ("What uses Document 60?", Route::Relational, true),
            ("What is Document 60?", Route::Factual, false),
            ("What used Document 60 in 2025?", Route::Temporal, false),
            ("How many use Document 60?", Route::Aggregate, false),
        ] {
            let found = search(&index, text, Mode::Auto, Walk::Rank);
            let took_part = found.graph.is_some();
            assert_eq!((found.route, took_part), (Some(route), graph), "{text}");
        }
    }

    #[test]
    fn a_relationship_that_is_not_there_is_told() {
        let index = index("unsupported", &EDGES);
        let unsupported = |text: &str| search(&index, text, Mode::Auto, Walk::Rank).unsupported;
        assert!(!unsupported("What uses Document 60?"));
        assert!(unsupported("What uses Document 1?"));
        assert!(!unsupported("What uses Document 60 and uses Document 60?"));
        assert!(unsupported("What uses Document 59 and uses Document 60?"));
    }

    /// The date in a name is no date of the question.
    #[test]
    fn a_date_in_a_name_is_not_the_questions() {
        let index = index("dated", &[]);
        let db = Connection::open(Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-dated.db"))
            .unwrap();
        db.execute(
            "INSERT INTO aliases (alias, target, kind, source_doc) \
             VALUES ('Fire of March 2020', ?1, 'name', ?1)",
            [id(1).as_str()],
        )
        .unwrap();
        let at = |text: &str| {
            let found = search(&index, text, Mode::Hybrid, Walk::Rank);
            found.as_of.to_string()[..7].to_string()
        };
        assert_eq!(at("What was the Fire of March 2020?"), "2026-06");
        assert_eq!(at("What was the Fire of March 2020 in 2024?"), "2024-01");
        assert_eq!(at("What burned in March 2020?"), "2020-03");
    }
}
