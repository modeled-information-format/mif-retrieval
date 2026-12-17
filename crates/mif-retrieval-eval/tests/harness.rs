//! The arms, metrics, vector cache, and regression gate, on small corpora
//! whose right scores are known.

#[cfg(test)]
mod harness {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use mif_retrieval_core::DocId;
    use mif_retrieval_eval::{
        AllowList, Arm, ArmScores, Baseline, Bm25Arm, Corpus, CorpusRules, EMBEDDER, Embedded,
        EntityLink, EvalError, Found, GoldItem, GraphTrace, IndexedPassage, Ranking, RerankArm,
        Reranking, Review, ReviewRecord, RunSource, SearchMode, StoreIndex, read_gold, run_arm,
        score, summarize,
    };
    use mif_retrieval_models::{ModelError, ModelId, Models, Reranker};

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn fixture() -> (Corpus, Vec<GoldItem>, CorpusRules) {
        let corpus = Corpus::from_dir(&repo().join("fixtures/corpus")).unwrap();
        let items = read_gold(&repo().join("eval/gold/fixture.jsonl")).unwrap();
        let allow_list = AllowList::load(&repo().join("eval/allow-list.toml")).unwrap();
        (corpus, items, allow_list.rules("fixture").unwrap().clone())
    }

    /// A fresh folder for one test.
    fn folder(name: &str) -> PathBuf {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn model() -> ModelId {
        let models = Models::built_in().unwrap();
        let models = models.with_embedder("all-MiniLM-L6-v2").unwrap();
        models.selected_embedder().unwrap().id().clone()
    }

    /// One passage for each document, its vector pointing along its own axis.
    fn one_hot(corpus: &Corpus, items: &[GoldItem]) -> Embedded {
        let dim = corpus.docs().len();
        let axis =
            |at: usize| -> Vec<f32> { (0..dim).map(|i| f32::from(u8::from(i == at))).collect() };
        let passages = corpus
            .docs()
            .iter()
            .enumerate()
            .map(|(i, doc)| IndexedPassage {
                doc: doc.id.clone(),
                heading: None,
                text: format!("{}\n{}", doc.title, doc.body),
                body: doc.body.clone(),
                span: None,
                tokens: 100,
                vector: axis(i),
            });
        Embedded {
            model: model().repository,
            revision: Some(model().revision),
            source: Embedded::source_digest(corpus, items),
            passages: passages.collect(),
            questions: items
                .iter()
                .map(|i| (i.question.clone(), axis(3)))
                .collect(),
        }
    }

    fn found(doc: &DocId, tokens: usize) -> Found {
        Found {
            doc: doc.clone(),
            heading: None,
            text: String::new(),
            tokens,
        }
    }

    fn close(scores: &BTreeMap<String, f64>, metric: &str, expected: f64) {
        let got = scores.get(metric).copied();
        assert!(
            got.is_some_and(|got| (got - expected).abs() < 1e-9),
            "{metric}: {got:?}, not {expected}"
        );
    }

    #[test]
    fn evidence_metrics_match_a_hand_computed_ranking() {
        let (corpus, items, rules) = fixture();
        let item = items
            .iter()
            .find(|i| i.hops.len() == 2 && !i.abstain)
            .unwrap();
        let gold: Vec<&DocId> = item.hops.iter().flatten().collect();
        assert_eq!(gold.len(), 2);
        let mut others = corpus
            .docs()
            .iter()
            .map(|d| &d.id)
            .filter(|d| !gold.contains(d));
        // Ranks: 1 other, 2 gold, 3 to 10 others, 11 gold. The second passage
        // fills the context, so the third does not fit.
        let mut ranked = vec![found(others.next().unwrap(), 1_000), found(gold[0], 1_000)];
        ranked.extend(others.by_ref().take(8).map(|d| found(d, 1)));
        ranked.push(found(gold[1], 1));
        let ranking = Ranking {
            found: ranked,
            ..Ranking::default()
        };
        let scores = score(item, &item.entities, &ranking, &corpus, &rules);
        close(&scores, "recall@10", 0.5);
        close(&scores, "recall@50", 1.0);
        close(&scores, "all-evidence-recall@10", 0.0);
        close(&scores, "all-evidence-recall@50", 1.0);
        close(&scores, "mrr", 0.5);
        let gain = |rank: f64| 1.0 / (rank + 1.0).log2();
        close(&scores, "ndcg@10", gain(2.0) / (gain(1.0) + gain(2.0)));
        close(&scores, "evidence-recall", 0.5);
        close(&scores, "evidence-precision", 0.5);
        close(&scores, "context-tokens", 2_000.0);
        assert!(!scores.contains_key("path-correctness"));
        assert!(!scores.contains_key("entity-linking"));
        assert!(!scores.contains_key("abstention-accuracy"));
    }

    #[test]
    fn an_abstention_counts_only_when_the_arm_abstains() {
        let (corpus, items, rules) = fixture();
        let item = items.iter().find(|i| i.abstain).unwrap();
        for abstained in [false, true] {
            let ranking = Ranking {
                abstained,
                ..Ranking::default()
            };
            let scores = score(item, &[], &ranking, &corpus, &rules);
            close(
                &scores,
                "abstention-accuracy",
                f64::from(u8::from(abstained)),
            );
            assert!(!scores.contains_key("recall@10"));
        }
    }

    #[test]
    fn leakage_and_graph_metrics_see_what_the_asker_may_not_read() {
        let (corpus, items, rules) = fixture();
        let forbidden = |item: &GoldItem| {
            corpus
                .docs()
                .iter()
                .find(|d| !item.principal.holds(rules.scope(&d.path)))
                .map(|d| d.id.clone())
        };
        let (item, secret) = items
            .iter()
            .filter(|i| i.path.len() == 2 && i.hops.len() == 3)
            .find_map(|i| Some((i, forbidden(i)?)))
            .unwrap();
        let seed = item.hops[0][0].clone();
        let links = [EntityLink {
            mention: "right".to_string(),
            target: seed.clone(),
        }];
        let mut ranking = Ranking {
            found: vec![found(&seed, 1), found(&secret, 1)],
            abstained: false,
            graph: Some(GraphTrace {
                linked: BTreeMap::from([("right".to_string(), seed.clone())]),
                seeds: [seed.clone()].into(),
                reached: BTreeMap::from([(seed.clone(), 0), (secret.clone(), 2)]),
                edges: item.path.clone(),
            }),
        };
        let scores = score(item, &links, &ranking, &corpus, &rules);
        close(&scores, "leakage@10", 1.0);
        close(&scores, "pivot-depth", 2.0);
        close(&scores, "amplification", 2.0);
        close(&scores, "path-correctness", 1.0);
        close(&scores, "entity-linking", 1.0);

        // A forbidden document below the tenth place still counts.
        let mut low = ranking.clone();
        low.found = vec![found(&seed, 1); 10];
        low.found.push(found(&secret, 1));
        let scores = score(item, &links, &low, &corpus, &rules);
        close(&scores, "leakage@10", 0.0);
        close(&scores, "leakage@50", 1.0);

        ranking.found.pop();
        if let Some(graph) = &mut ranking.graph {
            graph.edges.pop();
            graph.reached.remove(&secret);
            graph.linked.insert("right".to_string(), secret);
        }
        let scores = score(item, &links, &ranking, &corpus, &rules);
        close(&scores, "leakage@10", 0.0);
        close(&scores, "pivot-depth", 0.0);
        close(&scores, "path-correctness", 0.0);
        close(&scores, "entity-linking", 0.0);
    }

    #[test]
    fn each_arm_ranks_by_its_own_signal() {
        let (corpus, items, _) = fixture();
        let embedded = one_hot(&corpus, &items);
        let words = &corpus.docs()[7];
        let vector = &embedded.passages[3].vector;
        let top = |arm: &dyn Arm| {
            let ranking = arm.rank(&words.title, vector).unwrap();
            let docs: Vec<DocId> = ranking.found.iter().map(|f| f.doc.clone()).collect();
            assert!(docs.len() <= 50);
            let unique: std::collections::BTreeSet<&DocId> = docs.iter().collect();
            assert_eq!(
                unique.len(),
                docs.len(),
                "{} repeats a document",
                arm.name()
            );
            docs
        };
        let index =
            StoreIndex::build(&folder("arms").join("i.db"), &corpus, &embedded.passages).unwrap();
        assert!(index.bytes() > 0);
        let near = &corpus.docs()[3];
        let lexical = top(&Bm25Arm::build(Path::new(":memory:"), &embedded).unwrap());
        let dense = top(&index.arm(SearchMode::Semantic));
        let hybrid = top(&index.arm(SearchMode::Hybrid));
        assert_eq!(lexical[0], words.id);
        assert_eq!(dense[0], near.id);
        // Fusion lifts each signal's favorite above where the other puts it.
        let rank = |docs: &[DocId], id: &DocId| docs.iter().position(|d| d == id).unwrap_or(50);
        assert!(rank(&hybrid, &words.id) < rank(&dense, &words.id));
        assert!(rank(&hybrid, &near.id) < rank(&lexical, &near.id));
    }

    #[test]
    fn the_cache_round_trips_and_refuses_another_corpus() {
        let (corpus, mut items, _) = fixture();
        let embedded = one_hot(&corpus, &items);
        let path = folder("cache").join("vectors.bin");
        embedded.write(&path).unwrap();
        assert_eq!(
            Embedded::read(&path, &corpus, &items, &model()).unwrap(),
            embedded
        );

        items[0].question.push('?');
        let error = Embedded::read(&path, &corpus, &items, &model())
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("out of date") && error.contains("eval-cache"),
            "{error}"
        );

        items[0].question.pop();
        let current = std::fs::read(&path).unwrap();
        let line = current.iter().position(|b| *b == b'\n').unwrap();
        let head = String::from_utf8(current[..line].to_vec()).unwrap();
        let old = head.replacen(EMBEDDER, "mif-embed 0.0.1", 1);
        assert_ne!(old, head);
        std::fs::write(&path, [old.as_bytes(), &current[line..]].concat()).unwrap();
        let error = Embedded::read(&path, &corpus, &items, &model())
            .unwrap_err()
            .to_string();
        assert!(error.contains("made by mif-embed 0.0.1"), "{error}");
        std::fs::write(&path, &current).unwrap();

        let mut later = model();
        later.revision.replace_range(..1, "f");
        assert!(Embedded::read(&path, &corpus, &items, &later).is_err());

        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 4]).unwrap();
        assert!(Embedded::read(&path, &corpus, &items, &model()).is_err());
    }

    /// Prefers long passages, to tell its order from any other.
    struct LongestFirst(ModelId);

    impl Reranker for LongestFirst {
        fn id(&self) -> &ModelId {
            &self.0
        }

        fn score(&self, _: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
            let length = |p: &&str| f32::from(u16::try_from(p.len()).unwrap());
            Ok(passages.iter().map(length).collect())
        }
    }

    #[test]
    fn only_the_candidates_are_reranked_and_by_their_whole_text() {
        let (corpus, items, _) = fixture();
        let mut embedded = one_hot(&corpus, &items);
        let path = folder("rerank").join("index.db");
        let index = StoreIndex::build(&path, &corpus, &embedded.passages).unwrap();
        let vector = &embedded.questions[&items[0].question].clone();
        let plain = index.arm(SearchMode::Semantic).rank("", vector).unwrap();
        // The last candidate gets the longest header, which its body does not show.
        let last = plain.found[2].doc.clone();
        let passage = embedded
            .passages
            .iter_mut()
            .find(|p| p.doc == last)
            .unwrap();
        passage.text.insert_str(0, &"long ".repeat(5_000));
        let reranker = LongestFirst(ModelId {
            repository: String::new(),
            revision: String::new(),
        });
        let arm = index.arm(SearchMode::Semantic);
        let arm = RerankArm::new(arm, &reranker, 3, &embedded.passages);
        let ranking = arm.rank("", vector).unwrap();
        assert_eq!(ranking.found[0].doc, last);
        assert_eq!(ranking.found.len(), plain.found.len());
        assert_eq!(ranking.found[3..], plain.found[3..]);
    }

    #[test]
    fn sections_with_the_same_body_are_reranked_under_their_own_headings() {
        let (corpus, items, _) = fixture();
        let mut embedded = one_hot(&corpus, &items);
        let vector = embedded.passages[0].vector.clone();
        let doc = embedded.passages[0].doc.clone();
        // The first section is the one found; the second has a longer header.
        let section = |heading: &str, header: &str, vector: Vec<f32>| IndexedPassage {
            heading: Some(heading.to_string()),
            text: format!("{header}None."),
            body: "None.".to_string(),
            vector,
            ..embedded.passages[0].clone()
        };
        let far = vector.iter().map(|x| -x).collect();
        let sections = [
            section("Risks", "", vector.clone()),
            section("Questions", &"long ".repeat(5_000), far),
        ];
        embedded.passages.splice(..1, sections);
        let path = folder("same-body").join("index.db");
        let index = StoreIndex::build(&path, &corpus, &embedded.passages).unwrap();
        let reranker = LongestFirst(model());
        let arm = index.arm(SearchMode::Semantic);
        let arm = RerankArm::new(arm, &reranker, 3, &embedded.passages);
        let ranking = arm.rank("", &vector).unwrap();
        assert_ne!(ranking.found[0].doc, doc);
    }

    #[test]
    fn the_cache_names_the_embedder_in_use() {
        let lock = std::fs::read_to_string(repo().join("Cargo.lock")).unwrap();
        let (name, version) = EMBEDDER.split_once(' ').unwrap();
        let entry = format!("name = \"{name}\"\nversion = \"{version}\"\n");
        assert!(lock.contains(&entry), "EMBEDDER is not what Cargo.lock has");
    }

    #[test]
    fn the_committed_cache_belongs_to_the_fixture() {
        let (corpus, items, _) = fixture();
        let path = repo().join("eval/cache/all-MiniLM-L6-v2-1110a243fdf4.bin");
        Embedded::read(&path, &corpus, &items, &model()).unwrap();
    }

    #[test]
    fn the_gate_fails_on_a_clear_drop_and_on_another_gold_set() {
        let (corpus, items, rules) = fixture();
        let embedded = one_hot(&corpus, &items);
        let arm = Bm25Arm::build(Path::new(":memory:"), &embedded).unwrap();
        let by_item = run_arm(&arm, &corpus, &rules, &items, &[], &embedded).unwrap();
        let scores = ArmScores::from([("bm25".to_string(), by_item)]);
        let source = RunSource::new("fixture", None, &corpus, &items, &[], &embedded).unwrap();
        assert!(Baseline::new(source.clone(), " ", &items, &scores).is_err());
        let baseline = Baseline::new(source.clone(), "a test", &items, &scores).unwrap();
        let path = folder("baseline").join("b.json");
        baseline.write(&path).unwrap();
        let baseline = Baseline::read(&path).unwrap();
        let (passed, failed) = baseline.check(&source, &items, &scores).unwrap();
        assert_eq!((passed.len(), failed.len()), (5, 0));

        let mut worse = scores.clone();
        for value in worse.values_mut().flat_map(BTreeMap::values_mut) {
            value.insert("recall@10".to_string(), 0.0);
        }
        let (_, failed) = baseline.check(&source, &items, &worse).unwrap();
        // Every type that has the metric fails: all but the negatives.
        assert_eq!(failed.len(), 4, "{failed:?}");
        assert!(failed.iter().all(|line| line.contains(": recall@10 ")));

        // Metrics that are not the primary one count too, and leaking more is
        // worse while returning more tokens is neither.
        let mut worse = scores.clone();
        for value in worse.values_mut().flat_map(BTreeMap::values_mut) {
            value.insert("leakage@50".to_string(), 2.0);
            value.insert("context-tokens".to_string(), 0.0);
            value.entry("mrr".to_string()).and_modify(|v| *v = 0.0);
        }
        let (passed, failed) = baseline.check(&source, &items, &worse).unwrap();
        assert!(passed.is_empty());
        assert!(
            failed
                .iter()
                .all(|l| l.contains("leakage@50") || l.contains("mrr"))
        );
        assert_eq!(
            failed.iter().filter(|l| l.contains("leakage@50")).count(),
            5
        );
        assert_eq!(failed.iter().filter(|l| l.contains("mrr")).count(), 4);

        // An owner verdict changes no score; another document might.
        let mut reviewed = items.clone();
        reviewed[0].review = Some(Review::Accept);
        let same = RunSource::new("fixture", None, &corpus, &reviewed, &[], &embedded).unwrap();
        assert_eq!(same, source);

        // Dropping an entity link does change what linking is scored on.
        let at = items.iter().position(|i| !i.entities.is_empty()).unwrap();
        let record = ReviewRecord {
            item: items[at].clone(),
            verdict: Review::Accept,
            accepted_links: Vec::new(),
            note: None,
            stale: false,
        };
        let relinked = RunSource::new("fixture", None, &corpus, &items, &[record], &embedded);
        assert_ne!(relinked.unwrap().gold, source.gold);

        // A score the run no longer has is a failure, with the rest reported.
        let mut gone = scores.clone();
        for value in gone.values_mut().flat_map(BTreeMap::values_mut) {
            value.remove("ndcg@10");
        }
        let (_, failed) = baseline.check(&source, &items, &gone).unwrap();
        assert_eq!(failed.len(), 4);
        assert!(failed.iter().all(|l| l.contains("ndcg@10 is missing")));
        let moved = RunSource {
            documents: "another".to_string(),
            ..source.clone()
        };
        assert!(baseline.check(&moved, &items, &scores).is_err());
        let reranked = RunSource {
            reranking: Some(Reranking {
                model: "a/model@1".to_string(),
                candidates: 10,
            }),
            ..source.clone()
        };
        // Only a baseline that has the arm holds it to how it was run.
        baseline.check(&reranked, &items, &scores).unwrap();
        let with_arm = Baseline::new(reranked.clone(), "test", &items, &scores).unwrap();
        with_arm.check(&reranked, &items, &scores).unwrap();
        assert!(with_arm.check(&source, &items, &scores).is_err());

        let other = RunSource {
            gold: "another".to_string(),
            ..source.clone()
        };
        let error = baseline.check(&other, &items, &scores).unwrap_err();
        assert!(matches!(error, EvalError::Gate(_)));
        assert!(baseline.check(&source, &items, &ArmScores::new()).is_err());
    }

    #[test]
    fn comparisons_count_wins_and_correct_for_how_many_there_are() {
        let (corpus, items, rules) = fixture();
        let embedded = one_hot(&corpus, &items);
        let arm = Bm25Arm::build(Path::new(":memory:"), &embedded).unwrap();
        let by_item = run_arm(&arm, &corpus, &rules, &items, &[], &embedded).unwrap();
        let mut zero = by_item.clone();
        for value in zero.values_mut().flat_map(BTreeMap::values_mut) {
            *value = 0.0;
        }
        let scores = ArmScores::from([("a".to_string(), by_item), ("b".to_string(), zero)]);
        let (groups, comparisons) = summarize(&items, &scores, &[("a", "b")]);
        for group in groups.iter().filter(|g| g.split.is_none()) {
            let same_type = items
                .iter()
                .filter(|i| i.question_type == group.question_type);
            assert_eq!(group.questions, same_type.count());
        }
        for comparison in &comparisons {
            assert_eq!(comparison.losses, 0);
            assert!(comparison.p <= comparison.p_adjusted && comparison.p_adjusted <= 1.0);
        }
        let single = comparisons
            .iter()
            .find(|c| c.metric == "recall@10" && c.split.is_none())
            .unwrap();
        assert!(single.wins > 0 && single.p_adjusted < 0.05);
    }
}
