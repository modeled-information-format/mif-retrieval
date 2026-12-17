//! A search ranks only what its filter and principal let through.

#[cfg(test)]
mod search {
    use std::path::Path;

    use mif_retrieval_core::{Instant, Principal};
    use mif_retrieval_store::{Filter, Hit, Index};
    use rusqlite::Connection;

    type Passages = &'static [(&'static str, [f32; 2])];

    /// Documents by number: scope, namespace, entity type, valid from, valid
    /// until, lapses at, and passages with their vectors.
    const DOCS: [(&str, &str, &str, [&str; 3], Passages); 5] = [
        (
            "local/_local",
            "board",
            "decision",
            ["", "", ""],
            &[
                ("nothing here", [0.0, 1.0]),
                ("the greenhouse roof", [1.0, 0.0]),
            ],
        ),
        (
            "local/_shared",
            "board/notes",
            "note",
            ["2026-03-01", "2026-06-01", ""],
            &[("a greenhouse greenhouse", [0.8, 0.6])],
        ),
        (
            "local/_local",
            "boarding",
            "note",
            ["", "", "2026-02-01"],
            &[(
                "a greenhouse for rent, by the sea, in the summer",
                [0.6, 0.8],
            )],
        ),
        (
            "other/_local",
            "board",
            "decision",
            ["", "", ""],
            &[("greenhouse", [1.0, 0.0])],
        ),
        (
            "local/_local",
            "",
            "",
            ["", "", ""],
            &[("a shed", [-1.0, 0.0])],
        ),
    ];

    fn index(name: &str) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("search-{name}.db"));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        let db = Connection::open(&path).unwrap();
        for (number, (scope, namespace, entity, dates, passages)) in DOCS.iter().enumerate() {
            let id = format!("urn:mif:00000000-0000-4000-8000-00000000000{number}");
            let time = |date: &str| (!date.is_empty()).then(|| format!("{date}T00:00:00.000000Z"));
            let text = |text: &str| (!text.is_empty()).then(|| text.to_string());
            db.execute(
                "INSERT INTO doc_meta (id, acl_scope, source, namespace, entity_type, concept_type, \
                 valid_from, valid_until, lapses_at, content_hash, indexed_at) \
                 VALUES (?1, ?2, ?1, ?3, ?4, 'semantic', ?5, ?6, ?7, 'h', '2026-01-01')",
                rusqlite::params![
                    id, scope, text(namespace), text(entity),
                    time(dates[0]), time(dates[1]), time(dates[2])
                ],
            )
            .unwrap();
            for (ord, (body, vector)) in passages.iter().enumerate() {
                let bytes: Vec<u8> = vector.iter().flat_map(|x| x.to_le_bytes()).collect();
                db.execute(
                    "INSERT INTO passages (doc_id, ord, header, body, dim, vector) \
                     VALUES (?1, ?2, '', ?3, 2, ?4)",
                    rusqlite::params![id, ord, body, bytes],
                )
                .unwrap();
            }
        }
        index
    }

    /// The numbers of the documents found, in order.
    fn numbers(hits: &[Hit]) -> Vec<char> {
        hits.iter()
            .filter_map(|hit| hit.doc.as_str().chars().last())
            .collect()
    }

    /// Both searches of `index`, which must find the same documents among
    /// those about greenhouses.
    fn found(index: &Index, filter: &Filter) -> Vec<char> {
        let who = Principal::implicit_local();
        let mut words = numbers(&index.lexical("greenhouse?", filter, &who).unwrap());
        let mut vectors = numbers(&index.dense(&[1.0, 0.0], filter, &who).unwrap());
        vectors.retain(|number| *number != '4');
        words.sort_unstable();
        vectors.sort_unstable();
        assert_eq!(words, vectors, "{filter:?}");
        words
    }

    #[test]
    fn the_best_passage_ranks_its_document() {
        let index = index("best");
        let who = Principal::implicit_local();
        let dense = index.dense(&[2.0, 0.0], &Filter::default(), &who).unwrap();
        assert_eq!(numbers(&dense), ['0', '1', '2', '4']);
        let best = index.passage(dense[0].passage, &who).unwrap().unwrap();
        assert_eq!(best.body, "the greenhouse roof");
        assert!((dense[0].score - 1.0).abs() < 1e-6);

        let lexical = index
            .lexical("greenhouse", &Filter::default(), &who)
            .unwrap();
        assert_eq!(numbers(&lexical), ['1', '0', '2']);
        let none = index.lexical("\" - ?", &Filter::default(), &who).unwrap();
        assert!(none.is_empty());
        // A vector of another length is comparable with none.
        assert!(
            index
                .dense(&[1.0], &Filter::default(), &who)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn each_filter_holds_for_both_searches() {
        let index = index("filters");
        let list = |value: &str| vec![value.to_string()];
        let at = |date: &str| Filter {
            at: Some(Instant::parse(date).unwrap()),
            ..Filter::default()
        };
        assert_eq!(found(&index, &Filter::default()), ['0', '1', '2']);
        // A window holds its start and not its end.
        assert_eq!(found(&index, &at("2026-01-31")), ['0', '2']);
        assert_eq!(found(&index, &at("2026-02-01")), ['0']);
        assert_eq!(found(&index, &at("2026-03-01")), ['0', '1']);
        assert_eq!(found(&index, &at("2026-06-01")), ['0']);
        // Whole segments: not `boarding`.
        let board = Filter {
            namespaces: list("board"),
            ..Filter::default()
        };
        assert_eq!(found(&index, &board), ['0', '1']);
        let notes = Filter {
            entity_types: list("note"),
            ..board
        };
        assert_eq!(found(&index, &notes), ['1']);
        let episodic = Filter {
            concept_types: list("episodic"),
            ..Filter::default()
        };
        assert_eq!(found(&index, &episodic), []);
    }

    #[test]
    fn another_scope_is_never_found_or_read() {
        let index = index("scopes");
        let local = Principal::implicit_local();
        let mut other = local.clone();
        other.scopes = std::iter::once("other/_local".parse().unwrap()).collect();
        let hits = index
            .dense(&[1.0, 0.0], &Filter::default(), &other)
            .unwrap();
        assert_eq!(numbers(&hits), ['3']);
        assert!(index.passage(hits[0].passage, &other).unwrap().is_some());
        assert!(index.passage(hits[0].passage, &local).unwrap().is_none());
        other.scopes.clear();
        assert!(
            index
                .lexical("greenhouse", &Filter::default(), &other)
                .unwrap()
                .is_empty()
        );
    }
}
