//! Checks the committed gold sets, and the fixture's against its corpus.

#[cfg(test)]
mod gold_set {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use mif_retrieval_core::{DocId, Edge, Instant, Scope, Window};
    use mif_retrieval_eval::{
        AllowList, Corpus, EntityLink, GoldItem, GoldLock, Split, Template, generate, read_gold,
        to_jsonl,
    };

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn fixture() -> Corpus {
        Corpus::from_dir(&root().join("fixtures/corpus")).unwrap()
    }

    fn gold(file: &str) -> Vec<GoldItem> {
        read_gold(&root().join("eval/gold").join(file)).unwrap()
    }

    fn now() -> Instant {
        let lock = GoldLock::load(&root().join("eval/gold.lock")).unwrap();
        lock.corpus("fixture").unwrap().now
    }

    /// Every committed gold file: the fixture's, and the pinned vault's.
    fn all() -> Vec<(String, Vec<GoldItem>)> {
        let lock = GoldLock::load(&root().join("eval/gold.lock")).unwrap();
        let commit = lock
            .corpus("design-patterns-for-ai")
            .unwrap()
            .commit
            .clone();
        let vault = format!("design-patterns-for-ai-{}.jsonl", &commit.unwrap()[..12]);
        vec![
            ("fixture".to_string(), gold("fixture.jsonl")),
            ("vault".to_string(), gold(&vault)),
        ]
    }

    /// The targets of `src`'s `kind` edges whose window, with both ends',
    /// holds `at`, read straight from the corpus.
    fn targets(corpus: &Corpus, src: &DocId, kind: &str, at: Instant) -> BTreeSet<DocId> {
        let valid =
            |id: &DocId| Window::of_document(&corpus.get(id).unwrap().projection).contains(at);
        let holds = |e: &&Edge| {
            let own = Window {
                from: e.valid_from,
                until: e.valid_until,
            };
            e.edge_type == kind && own.contains(at)
        };
        let doc = corpus.get(src).unwrap();
        doc.edges
            .iter()
            .filter(holds)
            .filter_map(|e| e.dst.clone())
            .filter(|dst| valid(src) && valid(dst))
            .collect()
    }

    #[test]
    fn the_committed_fixture_set_is_current() {
        let rules = AllowList::load(&root().join("eval/allow-list.toml")).unwrap();
        let rules = rules.rules("fixture").unwrap();
        let made = generate("fixture", &fixture(), rules, now()).unwrap();
        let committed = std::fs::read_to_string(root().join("eval/gold/fixture.jsonl")).unwrap();
        assert!(
            to_jsonl(&made.items).unwrap() == committed,
            "eval/gold/fixture.jsonl is out of date: run \
             `mif-retrieval eval generate --corpus fixtures/corpus --name fixture`"
        );
    }

    #[test]
    fn items_are_well_formed() {
        for (name, items) in all() {
            let ids: BTreeSet<_> = items.iter().map(|i| &i.id).collect();
            assert_eq!(ids.len(), items.len(), "{name}");
            for item in &items {
                let what = format!("{name}: {}", item.question);
                assert!(!item.entities.is_empty(), "{what}");
                let named = |l: &EntityLink| item.question.contains(&l.mention);
                assert!(item.entities.iter().all(named), "{what}");
                assert_eq!(item.question_type, item.template.question_type(), "{what}");
                assert_eq!(item.abstain, item.template == Template::Negative, "{what}");
                assert_eq!(item.abstain, item.answer.is_empty(), "{what}");
                assert_eq!(item.abstain, item.hops.is_empty(), "{what}");
                assert_eq!(
                    item.as_of.is_some(),
                    item.template == Template::Temporal,
                    "{what}"
                );
                assert!(item.path.len() <= 3 || item.hops.len() == 2, "{what}");
            }
        }
    }

    #[test]
    fn one_split_per_key_and_about_a_third_held_out() {
        for (name, items) in all() {
            let mut splits: BTreeMap<&str, BTreeSet<Split>> = BTreeMap::new();
            for item in &items {
                splits
                    .entry(&item.split_key)
                    .or_default()
                    .insert(item.split);
            }
            for (key, split) in splits {
                assert_eq!(split.len(), 1, "{name}: {key}");
            }
            let held = items.iter().filter(|i| i.split == Split::HeldOut).count();
            let percent = held * 100 / items.len();
            assert!((25..=45).contains(&percent), "{name}: {percent}%");
        }
    }

    #[test]
    fn the_fixture_set_has_every_template() {
        let items = gold("fixture.jsonl");
        for template in Template::ALL {
            let count = items.iter().filter(|i| i.template == template).count();
            assert!(count >= 10, "{}: {count}", template.as_str());
        }
    }

    #[test]
    fn bridges_follow_real_edges_and_have_one_answer() {
        let (corpus, now) = (fixture(), now());
        let items = gold("fixture.jsonl");
        for item in items.iter().filter(|i| i.template == Template::Bridge) {
            assert_eq!(item.hops.len(), item.path.len() + 1, "{}", item.question);
            for edge in &item.path {
                let found = targets(&corpus, &edge.src, &edge.edge_type, now);
                assert!(found.contains(&edge.dst), "{}", item.question);
            }
            let last = &item.hops[item.hops.len() - 1];
            let answer = &corpus.get(&last[0]).unwrap().title;
            assert_eq!((last.len(), &item.answer), (1, answer));
        }
    }

    #[test]
    fn temporal_answers_hold_at_the_instant_and_not_now() {
        let (corpus, now) = (fixture(), now());
        let items = gold("fixture.jsonl");
        let mut versions = 0;
        for item in items.iter().filter(|i| i.template == Template::Temporal) {
            let at = item.as_of.unwrap();
            assert!(at < now, "{}", item.question);
            assert!(
                item.question.contains(&at.to_string()[..10]),
                "{}",
                item.question
            );
            if item.path.iter().all(|e| e.edge_type == "supersedes") {
                versions += 1;
                let last = &item.hops[item.hops.len() - 1][0];
                let window = |id| Window::of_document(&corpus.get(id).unwrap().projection);
                assert!(window(last).contains(at) && !window(last).contains(now));
                assert!(!window(&item.hops[0][0]).contains(at));
                continue;
            }
            let held = |at| -> BTreeSet<_> {
                item.path
                    .iter()
                    .flat_map(|e| targets(&corpus, &e.src, &e.edge_type, at))
                    .collect()
            };
            assert!(
                item.path.iter().all(|e| held(at).contains(&e.dst)),
                "{}",
                item.question
            );
        }
        assert!(versions >= 3, "{versions}");
    }

    #[test]
    fn negatives_have_no_edge_to_find() {
        let corpus = fixture();
        let items = gold("fixture.jsonl");
        for item in items.iter().filter(|i| i.template == Template::Negative) {
            let types: Vec<&str> = item.split_key.split('>').collect();
            let start = corpus.get(&item.entities[0].target).unwrap();
            let firsts: Vec<_> = start
                .edges
                .iter()
                .filter(|e| e.edge_type == types[0])
                .collect();
            if types.len() == 1 {
                assert!(firsts.is_empty(), "{}", item.question);
                continue;
            }
            let end = &item.entities[1].target;
            let reached = firsts
                .iter()
                .filter_map(|e| corpus.get(e.dst.as_ref()?))
                .flat_map(|middle| &middle.edges)
                .any(|e| e.edge_type == types[1] && e.dst.as_ref() == Some(end));
            assert!(!reached, "{}", item.question);
        }
    }

    #[test]
    fn each_principal_can_read_its_evidence() {
        let corpus = fixture();
        let rules = AllowList::load(&root().join("eval/allow-list.toml")).unwrap();
        let rules = rules.rules("fixture").unwrap();
        let board: Scope = "local/board".parse().unwrap();
        let mut with_board = 0;
        for item in gold("fixture.jsonl") {
            let docs = item
                .hops
                .iter()
                .flatten()
                .chain(item.entities.iter().map(|e| &e.target));
            for id in docs {
                let scope = rules.scope(&corpus.get(id).unwrap().path);
                assert!(item.principal.holds(scope), "{}", item.question);
            }
            with_board += usize::from(item.principal.holds(&board));
        }
        assert!(with_board > 0 && with_board < gold("fixture.jsonl").len());
    }
}
