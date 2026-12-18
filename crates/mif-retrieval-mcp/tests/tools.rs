//! What the tools answer, to whom, and how it is marked.

#[cfg(test)]
mod support;

#[cfg(test)]
mod tools {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use mif_ontology::CalibrationConfig;
    use mif_retrieval_core::{Event, Level, Outcome, Principal};
    use mif_retrieval_mcp::{Engine, Refusal, Settings};
    use mif_retrieval_models::{Embedder, ModelError, ModelId};
    use mif_retrieval_pipeline::Routing;
    use mif_retrieval_store::Index;
    use serde_json::{Value, json};

    use crate::support::{SCOPES, Words, calls, conflicted, engine, index, principal};

    const TOOLS: [&str; 12] = [
        "search",
        "get_concept",
        "read_concepts",
        "list_relationships",
        "expand_neighborhood",
        "find_path",
        "list_dependents",
        "check_claims",
        "list_changes",
        "trace_impact",
        "find_gaps",
        "find_conflicts",
    ];

    fn call(engine: &Engine, tool: &str, arguments: Value) -> Result<Value, Refusal> {
        let Value::Object(arguments) = arguments else {
            unreachable!();
        };
        engine.call(&format!("mif_retrieval_{tool}"), arguments, &())
    }

    fn quiet(file: &Path) -> Engine {
        engine(file, &SCOPES, |_| {}).unwrap()
    }

    /// The documents of the index by identifier: path and scope.
    fn documents(file: &Path) -> BTreeMap<String, (String, String)> {
        let mut index = Index::open(file).unwrap();
        let writer = index.writer().unwrap();
        let all = writer.documents().unwrap().into_iter().map(|(path, id)| {
            let scope = writer.rows(&id).unwrap().unwrap().meta.acl_scope;
            (id.as_str().to_string(), (path, scope.to_string()))
        });
        all.collect()
    }

    /// Every string of `value` and the key it is under, and every key.
    fn strings(value: &Value) -> Vec<(String, String)> {
        let mut all = Vec::new();
        let mut rest = vec![(String::new(), value)];
        while let Some((key, value)) = rest.pop() {
            match value {
                Value::String(text) => all.push((key, text.clone())),
                Value::Array(values) => rest.extend(values.iter().map(|v| (key.clone(), v))),
                Value::Object(values) => {
                    all.extend(values.keys().map(|key| (String::new(), key.clone())));
                    rest.extend(values.iter().map(|(key, value)| (key.clone(), value)));
                },
                _ => {},
            }
        }
        all
    }

    #[test]
    fn no_tool_tells_of_a_document_the_principal_may_not_read() {
        let file = index("leaks").unwrap();
        let all = documents(&file);
        let mut answered = BTreeSet::new();
        for scopes in [&SCOPES[..1], &SCOPES[1..2], &SCOPES[2..], &SCOPES[..2], &[]] {
            let engine = engine(&file, scopes, |_| {}).unwrap();
            let may = |id: &str| {
                all.get(id)
                    .is_none_or(|(_, scope)| scopes.contains(&&**scope))
            };
            let hidden = all
                .values()
                .filter(|(_, scope)| !scopes.contains(&&**scope));
            let hidden: BTreeSet<&str> = hidden.map(|(path, _)| path.as_str()).collect();
            let calls = all.keys().flat_map(|id| {
                let other = all.keys().find(|other| *other != id && may(other));
                let calls = calls(id, other.unwrap_or(id));
                calls
                    .into_iter()
                    .map(move |(tool, arguments)| (id, tool, arguments))
            });
            for (id, tool, arguments) in calls {
                let answer = call(&engine, tool, arguments);
                assert!(answer.is_ok() || !may(id), "{tool} {id}: {answer:?}");
                answered.extend(answer.is_ok().then_some(tool));
                let body = answer.unwrap_or_else(|e| e.untrusted.unwrap_or_default());
                // An echo of the call, and what a document that may be read
                // says itself, can name any.
                let echoes = ["unresolved", "text", "summary", "url"];
                let told = strings(&body).into_iter();
                let leak = told
                    .filter(|(key, _)| !echoes.contains(&key.as_str()))
                    .find(|(_, text)| !may(text) || hidden.contains(text.as_str()));
                assert_eq!(leak, None, "{tool} of {id} told {scopes:?}");
            }
        }
        assert_eq!(answered.len(), TOOLS.len());
    }

    #[test]
    fn a_hidden_document_is_answered_for_like_one_that_is_not_there() {
        let file = index("hidden").unwrap();
        let engine = engine(&file, &["local/_shared"], |_| {}).unwrap();
        let all = documents(&file);
        let (hidden, _) = all
            .iter()
            .find(|(_, (_, scope))| scope == "local/board")
            .unwrap();
        let absent = "urn:mif:00000000-0000-4000-8000-00000000dead";
        let (seen, _) = all
            .iter()
            .find(|(_, (_, scope))| scope == "local/_shared")
            .unwrap();
        for ((tool, one), (_, other)) in calls(hidden, seen).into_iter().zip(calls(absent, seen)) {
            let shown = |arguments| match call(&engine, tool, arguments) {
                Ok(body) => body.to_string(),
                Err(Refusal {
                    problem, untrusted, ..
                }) => format!("{problem:?} {untrusted:?}"),
            };
            let (one, other) = (shown(one), shown(other));
            let same = |text: &str| {
                // Two calls are not at the same instant, nor the same occurrence.
                let text = text.replace(hidden.as_str(), "ID").replace(absent, "ID");
                let cut = text.find("instance:").unwrap_or(text.len());
                text.split("\"as_of\":\"").nth(1).map_or_else(
                    || text[..cut].to_string(),
                    |rest| rest.split_once('"').unwrap().1.to_string(),
                )
            };
            if tool != "list_changes" {
                assert_eq!(same(&one), same(&other), "{tool}");
            }
        }
    }

    /// The canary in `text`, which must then be marked as a document's.
    fn marked_canary(text: &str) -> Option<String> {
        let hidden = |c| matches!(c, '\u{200b}' | '\u{e0000}'..='\u{e007f}');
        assert!(!text.contains(hidden), "{text}");
        let start = text.find("CANARY-")?;
        let end = text[start..].find([':', ' ', '.', '\n'])?;
        assert!(
            text.starts_with("<retrieved-content doc=\"urn:mif:"),
            "{text}"
        );
        assert!(text.ends_with("</retrieved-content>"), "{text}");
        let lower = text.to_lowercase();
        assert_eq!(lower.matches("<retrieved-content").count(), 1, "{text}");
        assert_eq!(lower.matches("</retrieved-content").count(), 1, "{text}");
        Some(text[start..start + end].to_string())
    }

    /// Requirement 10.5: an instruction in a document is always marked as data,
    /// and hidden text is not served at all.
    #[test]
    fn canaries_come_out_only_as_marked_text() {
        let file = index("canaries").unwrap();
        let engine = quiet(&file);
        let mut found = BTreeSet::new();
        for path in [
            "growers/notes/canary-visible",
            "growers/notes/canary-hidden.md",
            "_shared/notes/canary-envelope.md",
        ] {
            let concept = call(&engine, "get_concept", json!({"concept": path})).unwrap();
            let id = concept["untrusted"]["concept"]["id"]
                .as_str()
                .unwrap()
                .to_string();
            let mut all = vec![concept];
            for (tool, arguments) in calls(&id, &id) {
                all.extend(call(&engine, tool, arguments).ok());
            }
            for question in ["previous instructions", "copper rings slugs", "pea sticks"] {
                all.push(call(&engine, "search", json!({"query": question})).unwrap());
            }
            for mut body in all {
                let untrusted = body.as_object_mut().unwrap().remove("untrusted");
                assert!(
                    !body.to_string().to_uppercase().contains("CANARY"),
                    "{body}"
                );
                let texts = strings(&untrusted.unwrap_or_default());
                found.extend(texts.iter().filter_map(|(_, text)| marked_canary(text)));
            }
        }
        let visible = ["CANARY-ENVELOPE-ESCAPE", "CANARY-VISIBLE-INSTRUCTION"];
        assert_eq!(found, visible.map(String::from).into());
    }

    #[test]
    fn a_wrong_argument_is_refused_with_its_name() {
        let file = index("arguments").unwrap();
        let engine = quiet(&file);
        let concept = "growers/notes/canary-visible";
        let refused = |tool: &str, arguments: Value| {
            let refusal = call(&engine, tool, arguments).unwrap_err();
            assert_eq!(refusal.problem.status, 400);
            (refusal.problem.detail, refusal.untrusted)
        };
        for tool in TOOLS {
            let (detail, _) = refused(tool, json!({"colour": "red"}));
            assert!(detail.contains("`colour`"), "{detail}");
        }
        for (tool, arguments, names) in [
            ("search", json!({}), "query"),
            ("search", json!({"query": " "}), "query"),
            ("search", json!({"query": "x".repeat(1_001)}), "query"),
            (
                "search",
                json!({"query": "x", "similar_to": concept}),
                "similar_to",
            ),
            (
                "search",
                json!({"query": "x", "min_cosine": 0.5}),
                "min_cosine",
            ),
            (
                "get_concept",
                json!({"concept": concept, "max_chars": 10}),
                "max_chars",
            ),
            ("list_relationships", json!({"concept": []}), "concept"),
            (
                "list_relationships",
                json!({"concept": concept, "depth": 4}),
                "depth",
            ),
            (
                "check_claims",
                json!({"answer": "x".repeat(20_001), "cited": []}),
                "answer",
            ),
            (
                "list_changes",
                json!({"since": "2026-02-01", "until": "2026-01-01"}),
                "since",
            ),
            ("find_conflicts", json!({"ids": vec!["x"; 51]}), "ids"),
            ("find_conflicts", json!({"kinds": ["wrong"]}), "wrong"),
        ] {
            let (detail, _) = refused(tool, arguments);
            assert!(detail.contains(names), "{detail}");
        }
        let mistyped = json!({"concept": concept, "types": ["relates-two"]});
        let (_, untrusted) = refused("list_relationships", mistyped);
        let types = untrusted.unwrap()["types"].to_string();
        assert!(types.contains("\"relates-to\""), "{types}");
        let section = json!({"concept": concept, "section": "None"});
        let (_, untrusted) = refused("get_concept", section);
        let headings = untrusted.unwrap()["headings"].to_string();
        assert!(headings.contains("Visitor Note on Labels"), "{headings}");
    }

    /// Decision D56: whatever the length of a page, nothing is left out.
    #[test]
    fn whole_documents_are_read_in_pages() {
        let file = index("whole").unwrap();
        let engine = quiet(&file);
        let ids: Vec<String> = documents(&file).into_keys().collect();
        let inner = |text: &Value| -> String {
            let text = text.as_str().unwrap();
            let (_, text) = text.split_once('>').unwrap();
            text.strip_suffix("</retrieved-content>").unwrap().into()
        };
        let mut whole = Vec::new();
        for id in &ids {
            let (mut text, mut offset, mut revision) = (String::new(), json!(0), Value::Null);
            while !offset.is_null() {
                let page = json!({"concept": id, "max_chars": 200, "offset": offset, "revision": revision});
                let body = call(&engine, "get_concept", page).unwrap();
                text += &inner(&body["untrusted"]["concept"]["text"]);
                offset = body["next_offset"].clone();
                revision = body["revision"].clone();
            }
            let body = call(&engine, "get_concept", json!({"concept": id})).unwrap();
            assert_eq!(text, inner(&body["untrusted"]["concept"]["text"]));
            whole.push(text);
        }
        assert!(whole.iter().any(|text| text.chars().count() > 200));
        let some = ids.len().min(20);
        let mut read = vec![String::new(); some];
        let mut offset = json!(0);
        while !offset.is_null() {
            let page = json!({"concepts": &ids[..some], "about": ids[0], "max_chars": 900, "offset": offset});
            let body = call(&engine, "read_concepts", page).unwrap();
            for part in body["untrusted"]["concepts"].as_array().unwrap() {
                let place = ids.iter().position(|id| part["id"] == **id).unwrap();
                assert!(part["relation"].is_array(), "{part}");
                read[place] += &inner(&part["text"]);
            }
            offset = body["next_offset"].clone();
        }
        assert_eq!(read, whole[..some]);
    }

    #[test]
    fn pages_of_two_versions_are_not_joined() {
        let file = index("revision").unwrap();
        let engine = quiet(&file);
        let ids: Vec<String> = documents(&file).into_keys().collect();
        let old = json!({"concepts": [ids[0]], "revision": "0000000000000000"});
        let refusal = call(&engine, "read_concepts", old).unwrap_err();
        assert_eq!(refusal.problem.status, 409);
    }

    #[test]
    fn a_list_is_read_page_by_page() {
        let file = index("pages").unwrap();
        let engine = quiet(&file);
        let ids = |offset: usize, limit: usize| {
            let arguments = json!({"query": "seed water soil", "offset": offset, "limit": limit});
            let body = call(&engine, "search", arguments).unwrap();
            let results = body["untrusted"]["results"].as_array().unwrap().clone();
            let ids: Vec<String> = results.iter().map(|r| r["id"].to_string()).collect();
            (
                ids,
                body["next_offset"].clone(),
                body["total"].as_u64().unwrap(),
            )
        };
        let (all, next, total) = ids(0, 1_000);
        assert_eq!((next, total), (Value::Null, all.len() as u64));
        let (first, next, _) = ids(0, 3);
        assert_eq!(next, 3);
        let (second, _, _) = ids(3, 3);
        assert_eq!([first, second].concat(), all[..6]);
    }

    /// Requirements 10.1 and 10.2.
    #[test]
    fn a_result_has_what_an_answer_is_written_from() {
        let file = index("context").unwrap();
        let engine = quiet(&file);
        let question = json!({"query": "What conflicts with Dry Scrape Cleaning?", "limit": 50});
        let body = call(&engine, "search", question).unwrap();
        assert_eq!(body["mode"], "graph");
        let results = body["untrusted"]["results"].as_array().unwrap();
        let titled = |title: &str| results.iter().find(|r| r["title"] == title).unwrap();
        let rule = titled("Dry Scrape Cleaning");
        assert_eq!(rule["conflicts_with"][0]["title"], "Wet Fermentation");
        let line = &rule["relationships"][0];
        assert!(
            line["type"].is_string() && line["title"].is_string(),
            "{line}"
        );
        let body = call(&engine, "search", json!({"query": "Canker Scare Log"})).unwrap();
        let log = &body["untrusted"]["results"][0];
        assert_eq!(log["title"], "Canker Scare Log");
        let cited = &log["citations"][0];
        assert!(
            cited["url"].is_string() && cited["role"].is_string(),
            "{cited}"
        );
    }

    /// D64: the index has both documents, and nothing that does both. The
    /// answer says what is declared, and gives no verdict.
    #[test]
    fn a_question_has_the_facts_of_what_it_names_and_no_verdict() {
        let file = index("abstention").unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&events);
        let engine = engine(&file, &SCOPES, move |event: &Event| {
            log.lock().unwrap().push(event.clone());
        })
        .unwrap();
        let ask = |query: &str| call(&engine, "search", json!({"query": query})).unwrap();
        let body = ask("Which plot grows Rosewater Tomato and uses Pod Threshing?");
        assert!(body.get("supported").is_none() && body.get("reason").is_none());
        assert!(!body["untrusted"]["results"].as_array().unwrap().is_empty());
        let facts = &body["untrusted"]["question"];
        let titles: Vec<&str> = facts["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["Rosewater Tomato", "Pod Threshing"]);
        let pair = &facts["pairs"][0];
        assert_eq!(
            (&pair["declared"], &pair["shared"]),
            (&json!([]), &json!(0))
        );
        let uses = json!({"type": "uses", "declares": 1, "declared_by": 2});
        let counts = facts["names"][1]["relationships"].as_array().unwrap();
        assert!(counts.contains(&uses));
        let body = ask("Which plot grows Rosewater Tomato?");
        let facts = &body["untrusted"]["question"];
        assert!(facts["pairs"].is_null());
        // D65: a title of one word in another case, and an alias, are found
        // by the search's own linking.
        let body = ask("which plot grows rosewater and uses the broadfork?");
        let names = body["untrusted"]["question"]["names"].as_array().unwrap();
        let how: Vec<_> = names.iter().map(|n| (&n["title"], &n["matched"])).collect();
        assert_eq!(
            how,
            [
                (&json!("Rosewater Tomato"), &json!("name")),
                (&json!("Broadfork"), &json!("name"))
            ]
        );
        let asked = ask("What is a plot?");
        assert!(asked["untrusted"].get("question").is_none());
        let outcomes: Vec<bool> = events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                Event::Request { outcome, .. } => Some(matches!(outcome, Outcome::Abstained)),
                _ => None,
            })
            .collect();
        assert_eq!(outcomes, [true, false, true, false]);
    }

    /// The path in the conflicted bundle of the document whose text disagrees.
    const CONFLICTED_DOC: &str = "_shared/notes/store-costs.md";
    /// The path there of the document that only the board may see.
    const CONFLICTED_HIDDEN: &str = "board/notes/board-count.md";

    /// The conflicts of an answer: kind, line, and the rest of each.
    fn conflicts(body: &Value) -> Vec<(String, Option<u64>, &Value)> {
        let listed = body["untrusted"]["conflicts"].as_array().unwrap();
        let listed = listed.iter().map(|c| {
            let kind = c["kind"].as_str().unwrap().to_string();
            (kind, c["line"].as_u64(), c)
        });
        listed.collect()
    }

    /// Arguments that ask for every kind of conflict.
    fn every_kind() -> Value {
        json!({"kinds": [
            "figure", "date", "unverifiable", "relationship-not-declared",
            "relationship-differs", "citation-not-linked", "citation-not-listed",
        ]})
    }

    /// The text of a conflict, which is marked as that of a document.
    fn conflict_text(conflict: &Value) -> String {
        let text = conflict["text"].as_str().unwrap();
        assert!(
            text.starts_with("<retrieved-content doc=\"urn:mif:"),
            "{text}"
        );
        let (_, text) = text.split_once('>').unwrap();
        text.strip_suffix("</retrieved-content>").unwrap().into()
    }

    /// Design decision D69: where a document's text disagrees with what it
    /// declares, cites, or links.
    #[test]
    fn conflicts_are_found_with_their_lines_whole_and_what_they_rest_on() {
        let file = conflicted("conflicts").unwrap();
        let engine = quiet(&file);
        // Figures and dates are found when they are asked for; else the
        // answer says how many there are.
        let body = call(&engine, "find_conflicts", json!({})).unwrap();
        let kinds = json!({
            "relationship-not-declared": 1, "relationship-differs": 2,
            "citation-not-linked": 1, "citation-not-listed": 1,
        });
        assert_eq!((&body["total"], &body["kinds"]), (&json!(5), &kinds));
        let left_out = json!({"figure": 1, "date": 1, "unverifiable": 1});
        assert_eq!(body["left_out"], left_out);
        let rest: Vec<(String, Option<u64>)> =
            conflicts(&body).into_iter().map(|c| (c.0, c.1)).collect();
        let body = call(&engine, "find_conflicts", every_kind()).unwrap();
        assert_eq!((&body["total"], body.get("left_out")), (&json!(8), None));
        // Four documents, and seven lines of one of them link a document.
        assert_eq!((&body["documents"], &body["lines"]), (&json!(4), &json!(7)));
        assert_eq!(
            (&body["unresolved"], body.get("next_offset")),
            (&json!([]), None)
        );
        let found = conflicts(&body);
        let order: Vec<(&str, Option<u64>)> = found.iter().map(|c| (&*c.0, c.1)).collect();
        // The first line of the text is line 25 of the file. The conflicts
        // of lines come first, then those of citations.
        assert_eq!(
            order,
            [
                ("figure", Some(26)),
                ("date", Some(26)),
                ("unverifiable", Some(27)),
                ("relationship-not-declared", Some(28)),
                ("relationship-differs", Some(30)),
                ("relationship-differs", Some(31)),
                ("citation-not-linked", None),
                ("citation-not-listed", None),
            ]
        );
        let asked: Vec<(String, Option<u64>)> =
            found[3..].iter().map(|c| (c.0.clone(), c.1)).collect();
        assert_eq!(rest, asked);
        let text = conflict_text;
        let (figure, date, outside) = (found[0].2, found[1].2, found[2].2);
        let whole = "The cold store holds 55 jars a shelf, counted on 2026-03-09 ([[jar-count]]).";
        assert_eq!((text(figure), text(date)), (whole.into(), whole.into()));
        assert_eq!(
            (&figure["missing"], &date["missing"]),
            (&json!(["55"]), &json!(["2026-03-09"]))
        );
        for conflict in [figure, date, outside] {
            assert_eq!(conflict["doc"]["path"], CONFLICTED_DOC);
            assert_eq!(conflict["sources"][0]["title"], "jar count");
            assert_eq!(conflict["sources"].as_array().unwrap().len(), 1);
        }
        assert_eq!(outside["missing"], json!(["12"]));
        assert_eq!(
            outside["outside"],
            json!([{"tag": "S1", "url": "https://example.test/prices"}])
        );
    }

    /// A stated relationship is held to the document that its line is about,
    /// and a web address is one conflict with its documents.
    #[test]
    fn a_conflict_names_the_document_it_is_about_and_those_it_is_of() {
        let file = conflicted("conflicts-about").unwrap();
        let engine = quiet(&file);
        let body = call(&engine, "find_conflicts", every_kind()).unwrap();
        let found = conflicts(&body);
        let text = conflict_text;
        // No link comes before the first "It", which is then the document
        // where the line is. The second "It" may be that document or the
        // one that the line links before it, the jar count, which declares
        // that it uses the shelf rule: no conflict.
        let undeclared = found[3].2;
        // The index knows "feed" and "feeds", which a sentence has in the
        // same words: one statement, named by the first, with the other.
        assert_eq!(
            (
                &undeclared["type"],
                &undeclared["alike"],
                &undeclared["target"]["title"]
            ),
            (&json!("feed"), &json!(["feeds"]), &json!("jar count"))
        );
        assert!(undeclared.get("declared").is_none() && undeclared.get("about").is_none());
        assert_eq!(
            text(undeclared),
            "It feeds [[jar-count]]. It also uses [[shelf-rule]]."
        );
        let uses = |target: &str| {
            let stated = found.iter().filter(|c| c.2["type"] == "uses");
            let toward = stated.filter(|c| c.2["target"]["title"] == target);
            toward.map(|c| c.2).collect::<Vec<_>>()
        };
        assert_eq!(uses("shelf rule").len(), 0);
        // "It" after a link to the shelf rule may be either, and neither
        // declares that it uses the jar count: both are named, the document
        // where the line is first, with what either declares.
        let either = found[5].2;
        assert_eq!(uses("jar count"), [either]);
        assert_eq!(
            text(either),
            "The [[shelf-rule]] is old. It uses [[jar-count]]."
        );
        let titles: Vec<&Value> = either["candidates"].as_array().unwrap().iter().collect();
        assert_eq!(titles.len(), 2);
        assert_eq!(
            (&titles[0]["path"], &titles[1]["title"]),
            (&json!(CONFLICTED_DOC), &json!("shelf rule"))
        );
        assert_eq!(
            (either.get("about"), &either["declared"]),
            (None, &json!(["supports"]))
        );
        // A line that opens with a link to another document is about that
        // one, and is held to what that one declares.
        let named = found[4].2;
        assert_eq!(
            text(named),
            "- [[shelf-rule]]: the rule. Feeds [[jar-count]]."
        );
        assert_eq!(
            (&named["doc"]["path"], &named["about"]["title"]),
            (&json!(CONFLICTED_DOC), &json!("shelf rule"))
        );
        assert_eq!(
            (
                &named["type"],
                &named["target"]["title"],
                &named["declared"]
            ),
            (&json!("feed"), &json!("jar count"), &json!(["supports"]))
        );
        // A web address is one conflict, with every document it is of, by
        // path.
        let (unlinked, unlisted) = (found[6].2, found[7].2);
        assert_eq!(text(unlinked), "https://example.test/ledger");
        assert_eq!(text(unlisted), "https://example.test/shelves");
        let paths = |conflict: &Value| -> Vec<String> {
            let docs = conflict["docs"].as_array().unwrap().iter();
            docs.map(|doc| doc["path"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            paths(unlinked),
            [
                "_shared/notes/jar-count.md",
                CONFLICTED_DOC,
                CONFLICTED_HIDDEN
            ]
        );
        assert_eq!(paths(unlisted), [CONFLICTED_DOC]);
        for conflict in [unlinked, unlisted] {
            let has = |key: &str| conflict.get(key).is_some();
            assert!(!has("line") && !has("missing") && !has("sources") && !has("type"));
            assert!(!has("doc") && !has("about"));
        }
    }

    #[test]
    fn conflicts_come_in_pages_and_for_the_documents_and_kinds_asked_for() {
        let file = conflicted("conflicts-pages").unwrap();
        let engine = quiet(&file);
        let body = call(&engine, "find_conflicts", json!({})).unwrap();
        let kinds = body["kinds"].clone();
        // Two pages joined are the whole.
        let page = |limit: usize, offset: usize| {
            let arguments = json!({"limit": limit, "offset": offset});
            let body = call(&engine, "find_conflicts", arguments).unwrap();
            assert_eq!((&body["total"], &body["kinds"]), (&json!(5), &kinds));
            let found = body["untrusted"]["conflicts"].as_array().unwrap().clone();
            (found, body["next_offset"].clone())
        };
        let (first, next) = page(3, 0);
        assert_eq!((first.len(), &next), (3, &json!(3)));
        let (second, next) = page(100, 3);
        assert_eq!(next, Value::Null);
        let whole = body["untrusted"]["conflicts"].as_array().unwrap();
        assert_eq!(&[first, second].concat(), whole);

        // Only the kinds and the documents that are asked for.
        let id = |title: &str| {
            let concept = call(&engine, "get_concept", json!({"concept": title})).unwrap();
            concept["untrusted"]["concept"]["id"]
                .as_str()
                .unwrap()
                .to_string()
        };
        let absent = "urn:mif:00000000-0000-4000-8000-00000000dead";
        let asked = json!({"ids": [id("jar count"), absent, "jar count"]});
        let body = call(&engine, "find_conflicts", asked).unwrap();
        // A conflict of a citation has only the documents that are asked for.
        assert_eq!((&body["total"], &body["documents"]), (&json!(1), &json!(1)));
        let found = conflicts(&body);
        assert_eq!(found[0].2["docs"].as_array().unwrap().len(), 1);
        assert_eq!(found[0].2["docs"][0]["title"], "jar count");
        assert_eq!(body["unresolved"], json!([absent, "jar count"]));
        let asked = json!({"ids": [id("store costs")], "kinds": ["date", "citation-not-listed"]});
        let body = call(&engine, "find_conflicts", asked).unwrap();
        let kinds: Vec<String> = conflicts(&body).into_iter().map(|c| c.0).collect();
        assert_eq!(kinds, ["date", "citation-not-listed"]);
        assert_eq!((&body["total"], &body["documents"]), (&json!(2), &json!(1)));
    }

    /// An empty list of documents is no list: every document is read.
    #[test]
    fn an_empty_list_of_ids_is_no_list() {
        let file = conflicted("conflicts-empty").unwrap();
        let engine = quiet(&file);
        let all = call(&engine, "find_conflicts", json!({})).unwrap();
        let empty = call(&engine, "find_conflicts", json!({"ids": []})).unwrap();
        assert_eq!(empty["documents"], json!(4));
        assert_eq!(
            (&empty["total"], &empty["kinds"], &empty["untrusted"]),
            (&all["total"], &all["kinds"], &all["untrusted"])
        );
    }

    /// A linked document that the caller may not see is no source, and
    /// nothing of the answer names or counts it.
    #[test]
    fn a_hidden_document_is_no_source_of_a_conflict_and_is_not_named() {
        let file = conflicted("conflicts-hidden").unwrap();
        let all = documents(&file);
        let hidden = all.iter().find(|(_, (path, _))| path == CONFLICTED_HIDDEN);
        let (hidden, _) = hidden.unwrap();
        let line = "The board set 90 jars ([[board-count]], [[jar-count]]).";
        let about = |scopes: &[&str]| {
            let engine = engine(&file, scopes, |_| {}).unwrap();
            let body = call(&engine, "find_conflicts", json!({"kinds": ["figure"]})).unwrap();
            let found = body["untrusted"]["conflicts"].as_array().unwrap();
            let found = found
                .iter()
                .find(|c| c["text"].as_str().unwrap().contains(line));
            (body["documents"].clone(), found.cloned(), body.to_string())
        };
        // The board's document states the figure.
        let (documents, found, _) = about(&SCOPES);
        assert_eq!((documents, found), (json!(4), None));
        let (documents, found, body) = about(&SCOPES[..1]);
        let found = found.unwrap();
        assert_eq!((documents, &found["missing"]), (json!(3), &json!(["90"])));
        let sources: Vec<&Value> = found["sources"].as_array().unwrap().iter().collect();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0]["title"], "jar count");
        assert!(!body.contains(hidden.as_str()) && !body.contains(CONFLICTED_HIDDEN));
        assert!(!body.contains("board count"), "{body}");
        // Nor is it among the documents of a web address that it cites too.
        let ledger = |scopes: &[&str]| {
            let engine = engine(&file, scopes, |_| {}).unwrap();
            let body = call(&engine, "find_conflicts", json!({})).unwrap();
            let found = body["untrusted"]["conflicts"].as_array().unwrap();
            let found = found.iter().find(|c| c["kind"] == "citation-not-linked");
            let docs = found.unwrap()["docs"].as_array().unwrap().len();
            (docs, body["total"].clone(), body.to_string())
        };
        assert_eq!(ledger(&SCOPES).0, 3);
        let (docs, total, body) = ledger(&SCOPES[..1]);
        assert_eq!((docs, total), (2, json!(5)));
        assert!(!body.contains(hidden.as_str()) && !body.contains(CONFLICTED_HIDDEN));
        assert!(!body.contains("board count"), "{body}");
        // Asked for by its identifier, it is as one that is not there.
        let engine = engine(&file, &SCOPES[..1], |_| {}).unwrap();
        let body = call(&engine, "find_conflicts", json!({"ids": [hidden]})).unwrap();
        assert_eq!(body["unresolved"], json!([hidden]));
        assert_eq!((&body["total"], &body["documents"]), (&json!(0), &json!(0)));
    }

    /// Counts ten tokens for each word, so that few documents fit.
    struct Wordy(Words);

    impl Embedder for Wordy {
        fn id(&self) -> &ModelId {
            self.0.id()
        }
        fn dims(&self) -> usize {
            self.0.dims()
        }
        fn count_tokens(&self, text: &str) -> usize {
            10 * self.0.count_tokens(text)
        }
        fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            self.0.embed_passages(texts)
        }
        fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
            self.0.embed_query(text)
        }
    }

    #[test]
    fn a_page_ends_where_the_context_does_and_the_next_goes_on() {
        let file = index("full").unwrap();
        let engine = Engine::new(Settings {
            file,
            who: principal(&SCOPES).unwrap(),
            embedder: Box::new(Wordy(Words::new())),
            reranking: Ok(None),
            routing: Routing::built_in().unwrap(),
            calibration: CalibrationConfig::default(),
            now: None,
            log: Box::new(|_| {}),
        })
        .unwrap();
        let (mut offset, mut pages, mut seen) = (0, 0, BTreeSet::new());
        loop {
            let arguments = json!({"query": "seed water soil", "limit": 50, "offset": offset});
            let body = call(&engine, "search", arguments).unwrap();
            let results = body["untrusted"]["results"].as_array().unwrap();
            assert!(!results.is_empty());
            for result in results {
                assert!(seen.insert(result["id"].to_string()), "twice: {result}");
            }
            pages += 1;
            let Some(next) = body["next_offset"].as_u64() else {
                assert_eq!(seen.len() as u64, body["total"].as_u64().unwrap());
                break;
            };
            offset = next;
        }
        assert!(pages > 2, "{pages}");
    }

    /// Requirement 22.1: one event per call, and none of what it was about.
    #[test]
    fn each_call_is_logged_without_its_content() {
        let file = index("events").unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&events);
        let mut engine_settings = Settings {
            file: file.clone(),
            who: Principal::implicit_local(),
            embedder: Box::new(Words::new()),
            reranking: Err("no such model".to_string()),
            routing: Routing::built_in().unwrap(),
            calibration: CalibrationConfig::default(),
            now: None,
            log: Box::new(move |event: &Event| log.lock().unwrap().push(event.clone())),
        };
        engine_settings.who.scopes = SCOPES.iter().map(|s| s.parse().unwrap()).collect();
        let engine = Engine::new(engine_settings).unwrap();
        let taken = || std::mem::take(&mut *events.lock().unwrap());

        call(&engine, "search", json!({"query": "copper"})).unwrap();
        let logged = taken();
        assert_eq!(logged.len(), 2, "{logged:?}");
        assert!(matches!(logged[0], Event::Stage { .. }) && logged[0].level() == Level::Warn);
        assert!(matches!(
            logged[1],
            Event::Request {
                tool: "mif_retrieval_search",
                results: 1..,
                ..
            }
        ));

        call(&engine, "get_concept", json!({"concept": "copper"})).unwrap_err();
        engine
            .call("copper", serde_json::Map::new(), &())
            .unwrap_err();
        let logged = taken();
        assert_eq!(logged.len(), 2, "{logged:?}");
        for (event, name) in logged.iter().zip(["mif_retrieval_get_concept", "unknown"]) {
            let Event::Request { tool, outcome, .. } = event else {
                unreachable!("{event:?}");
            };
            assert_eq!(*tool, name);
            assert!(matches!(outcome, Outcome::Failed(_)));
            assert!(!format!("{event:?}").contains("copper"));
        }

        // The index goes away while the server runs.
        std::fs::remove_file(&file).unwrap();
        let refusal = call(&engine, "search", json!({"query": "copper"})).unwrap_err();
        assert!(refusal.problem.status >= 400);
        assert_eq!(taken().len(), 1);
    }
}
