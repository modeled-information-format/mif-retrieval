//! The plugin's tests of lines that rest on an outside source, of citation
//! mismatches, and of the relationship a text states, in
//! `tests/claims.test.ts`, at the commit in `eval/plugin.lock`, on the
//! answers of `Graph::conflicts`.
//!
//! What differs from the plugin, here as in `docs/reference/plugin-parity.md`:
//! a line has its number in the document's file, from 1, where the plugin
//! counts the lines of the body from 0; the plugin's two lists, problems and
//! unverifiable lines, are one list with a kind; and the names of the
//! plugin's fixture are invented ones. As in the plugin, the conflicts of
//! figures and dates are found on request: the cases of them name their
//! kinds. A web address that a document's citations and text do not share is
//! one conflict with the documents it is of, where the plugin has one for
//! each document. And a line that opens with a link to another document
//! states the relationships of that document, not of the one it is in. A
//! pronoun after a link to another document may mean that document or the
//! one it is in, and states a conflict only when neither declares the type.

use mif_retrieval_core::{Citation, DocId, Section, read_document};
use mif_retrieval_graph::{
    Beside, Conflict, ConflictKind, ConflictQuery, Conflicts, MAX_CONFLICT_DOCS, Page, Texts,
};
use mif_retrieval_store::Cited;
use serde_json::Value;

use crate::support::{Named, id, notes};

use ConflictKind::{
    CitationNotLinked, CitationNotListed, Date, Figure, RelationshipDiffers,
    RelationshipNotDeclared, Unverifiable,
};

/// The kinds that are found only on request.
const ON_REQUEST: [ConflictKind; 3] = [Figure, Date, Unverifiable];

/// Every kind.
const EVERY: [ConflictKind; 7] = [
    Figure,
    Date,
    Unverifiable,
    CitationNotLinked,
    CitationNotListed,
    RelationshipNotDeclared,
    RelationshipDiffers,
];

/// Path, body, and more lines of frontmatter.
type Note<'n> = (&'n str, &'n str, &'n str);

/// The lines of the frontmatter that a note has here, without its `extra`.
const HEAD: usize = 6;

/// A bundle of notes as the plugin's tests write them: the title of each is
/// the name of its file.
struct Bundle {
    g: Named,
    texts: Texts,
    beside: Beside,
}

fn bundle(list: &[Note<'_>]) -> Bundle {
    let (mut files, mut texts, mut cited) = (Vec::new(), Vec::new(), Vec::new());
    for (n, (path, body, extra)) in list.iter().enumerate() {
        let id = id(n + 1);
        let name = path.rsplit('/').next().unwrap();
        let title = name.strip_suffix(".md").unwrap();
        let head = format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: {title}\n{extra}---\n",
            id.uuid()
        );
        let file = format!("{head}{body}\n");
        let start = HEAD + extra.lines().count() + 1;
        let section = Section {
            heading: None,
            text: format!("{body}\n"),
            start_line: start,
            end_line: start + body.lines().count(),
        };
        texts.push((id.clone(), vec![section]));
        let read = read_document(path, &file).unwrap();
        let listed = read.projection.get("citations").and_then(Value::as_array);
        let listed = listed.into_iter().flatten();
        let citations = listed.filter_map(|item| {
            Some(Citation {
                url: item.get("url")?.as_str()?.to_string(),
                title: None,
                role: None,
                citation_type: None,
                relevance: None,
            })
        });
        cited.push(Cited {
            id,
            summary: None,
            citations: citations.collect(),
        });
        files.push(((*path).to_string(), file));
    }
    Bundle {
        g: notes(&files, "2026-12-17"),
        texts: Texts::new(texts),
        beside: Beside::new(cited),
    }
}

impl Bundle {
    fn ask(&self, of: &[&str], kinds: &[ConflictKind], page: Page) -> Conflicts {
        let ids: Vec<DocId> = of.iter().map(|path| self.g.id(path).clone()).collect();
        let query = ConflictQuery {
            ids: (!of.is_empty()).then_some(ids),
            kinds: kinds.to_vec(),
            include_expired: false,
            page,
        };
        self.g.graph.conflicts(&self.texts, &self.beside, &query)
    }

    /// The conflicts of `kinds` in the documents `of`; in all when empty.
    fn conflicts(&self, of: &[&str], kinds: &[ConflictKind]) -> Vec<Conflict> {
        let page = Page {
            limit: 100,
            offset: 0,
        };
        self.ask(of, kinds, page).conflicts
    }
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

// --- lines that rest on an outside source named by tag ----------------------

/// The plugin's person and seller have invented names here, and the lines
/// are about a seed library's cold store; the figures and tags are the
/// plugin's.
const GROWER: Note<'static> = (
    "people/Ferrow, Tamsin.md",
    "# Ferrow, Tamsin\n\nSeed buyer at the Hollowmere seed desk.\n",
    "",
);
const PRICING: &str = "https://hollowmere.example.test/store/pricing";
const MAP: &str = "assessments/map.md";

fn map() -> String {
    [
        "# Map",
        "",
        "- A cold shelf is $40 a grower a month plus $250 a season, with 18 warden hours (S3, S13). The seed desk, through [[Ferrow, Tamsin]].",
        "- A cold shelf is $40 a grower a month. The seed desk, through [[Ferrow, Tamsin]].",
        "- A cold shelf is $40 a grower a month (S1). The seed desk, through [[Ferrow, Tamsin]].",
        "- A cold shelf is $40 a grower a month (S9). The seed desk, through [[Ferrow, Tamsin]].",
        "",
        "## Live console, 2026-11-03 (C-S1)",
        "",
        "| Packets | Inventory of 3,496 items; labels by [[Ferrow, Tamsin]] |",
        "",
        "### Members",
        "",
        "- 64 members, among them [[Ferrow, Tamsin]].",
        "",
        "## Bottom line",
        "",
        "- 64 members, among them [[Ferrow, Tamsin]].",
        "",
        "## Sources",
        "",
        "1. S1. Meeting note. [[Ferrow, Tamsin]]",
        "2. S3. Pricing, Hollowmere. https://hollowmere.example.test/store/pricing",
        "3. C-S1. Admin console, read 2026-11-03. https://console.example.test/admin",
    ]
    .join("\n")
}

/// The plugin's "reports as unverifiable, not as a problem, a line whose tag
/// the concept defines with a web address". Its lines 2, 9, and 13 of the
/// body are lines 9, 16, and 20 of the file.
#[test]
fn a_line_whose_tag_has_a_web_address_is_unverifiable_and_no_problem() {
    let body = map();
    let b = bundle(&[GROWER, (MAP, &body, "")]);
    let found = b.conflicts(&[MAP], &[Unverifiable]);
    let listed = found.iter().map(|u| {
        let tags: Vec<&str> = u.outside.iter().map(|o| o.tag.as_str()).collect();
        (u.line, u.missing.clone(), tags)
    });
    assert_eq!(
        listed.collect::<Vec<_>>(),
        [
            (Some(9), strings(&["18", "250", "40"]), vec!["S3"]),
            // A heading's tag names the source for its section, and for the
            // sections under it.
            (Some(16), strings(&["3496"]), vec!["C-S1"]),
            (Some(20), strings(&["64"]), vec!["C-S1"]),
        ]
    );
    assert_eq!(found[0].outside[0].url, PRICING);
    assert_eq!(b.g.names(&found[0].sources), ["people/Ferrow, Tamsin.md"]);
    // The line is whole.
    assert_eq!(found[0].text, body.lines().nth(2).unwrap());
}

/// The plugin's "still reports a line with no tag, a tag whose entry gives no
/// address, an undefined tag, and a line past the tagged section". Its lines
/// 3, 4, 5, and 17 are lines 10, 11, 12, and 24 of the file.
#[test]
fn a_line_without_a_tag_that_has_an_address_is_still_reported() {
    let body = map();
    let b = bundle(&[GROWER, (MAP, &body, "")]);
    let found = b.conflicts(&[MAP], &[Figure, Date]);
    let listed = found.iter().map(|p| (p.kind, p.line, p.missing.clone()));
    assert_eq!(
        listed.collect::<Vec<_>>(),
        [
            (Figure, Some(10), strings(&["40"])),
            (Figure, Some(11), strings(&["40"])),
            (Figure, Some(12), strings(&["40"])),
            (Figure, Some(24), strings(&["64"])),
        ]
    );
    // An unverifiable line takes the place of its problem: together they are
    // one list, by line.
    let all = b.conflicts(&[MAP], &ON_REQUEST);
    let lines: Vec<_> = all.iter().map(|c| (c.line, c.kind)).collect();
    assert_eq!(
        lines,
        [
            (Some(9), Unverifiable),
            (Some(10), Figure),
            (Some(11), Figure),
            (Some(12), Figure),
            (Some(16), Unverifiable),
            (Some(20), Unverifiable),
            (Some(24), Figure),
        ]
    );
}

/// The plugin's "passes what the linked concepts state, and reports nothing
/// for a tagged line they bear out".
#[test]
fn a_tagged_line_that_the_linked_documents_bear_out_is_nothing() {
    let b = bundle(&[
        (
            "sources/price.md",
            "# Price\n\nA cold shelf costs $40 a grower a month.\n",
            "",
        ),
        (
            "reports/r.md",
            "A cold shelf costs $40 a grower a month (S3) ([[price]]).\n\n\
             1. S3. Pricing. https://hollowmere.example.test/store/pricing\n",
            "",
        ),
    ]);
    let found = b.ask(
        &["reports/r.md"],
        &EVERY,
        Page {
            limit: 100,
            offset: 0,
        },
    );
    assert_eq!(found.conflicts, []);
    assert_eq!((found.documents, found.lines, found.total), (1, 1, 0));
    assert!(found.left_out.is_empty());
}

/// The plugin's "holds a tag to the concept's citations when it lists them".
#[test]
fn a_tag_is_held_to_the_citations_when_the_document_lists_them() {
    let listed = |url: &str| {
        format!(
            "citations:\n  - \"@type\": Citation\n    citationType: documentation\n    \
             citationRole: source\n    title: Pricing\n    url: {url}\n"
        )
    };
    let body = "A cold shelf is $40 a grower a month (S3), through [[Ferrow, Tamsin]].\n\n\
                1. S3. Pricing. https://hollowmere.example.test/store/pricing\n";
    let kinds = |path: &str, url: &str| {
        let extra = listed(url);
        let b = bundle(&[GROWER, (path, body, &extra)]);
        let found = b.conflicts(&[path], &EVERY);
        found
            .into_iter()
            .map(|c| (c.kind, c.missing))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds("a/kept.md", PRICING),
        [(Unverifiable, strings(&["40"]))]
    );
    // The other address is in the citations and not in the text, and the one
    // in the text is not in the citations: two conflicts more, which the
    // plugin's test counts apart.
    let other = kinds("a/other.md", "https://other.example.test/");
    let figures: Vec<_> = other.iter().filter(|(kind, _)| *kind == Figure).collect();
    assert_eq!(figures, [&(Figure, strings(&["40"]))]);
    let rest: Vec<ConflictKind> = other.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(rest, [Figure, CitationNotLinked, CitationNotListed]);
}

// --- citation mismatches ------------------------------------------------------

/// The citation conflicts of a note at `x.md`: kind and web address.
fn mismatches(extra: &str, body: &str) -> Vec<(ConflictKind, String)> {
    let b = bundle(&[("x.md", body, extra)]);
    let found = b.conflicts(&[], &[CitationNotLinked, CitationNotListed]);
    // A conflict of a citation is of its documents, here the one, and of no
    // line.
    for conflict in &found {
        assert_eq!((conflict.line, &conflict.id), (None, &None));
        assert_eq!(b.g.names(&conflict.docs), ["x.md"]);
    }
    found.into_iter().map(|c| (c.kind, c.text)).collect()
}

const CITED: &str =
    "citations:\n  - url: https://example.test/a\n  - url: https://example.test/b/\n";

/// The plugin's "reports a cited URL the text links nowhere and a linked URL
/// citations lacks".
#[test]
fn a_cited_address_that_is_not_linked_and_a_linked_one_that_is_not_cited() {
    let body = "See [A](https://example.test/a), and https://example.test/c.\n\n\
                ## Relationships\n\n- relates-to https://example.test/b\n";
    assert_eq!(
        mismatches(CITED, body),
        [
            (CitationNotLinked, "https://example.test/b".to_string()),
            (CitationNotListed, "https://example.test/c".to_string()),
        ]
    );
}

/// The plugin's "is always part of the bundle checks, as information": here,
/// it is in the answer of `find_conflicts` when no kind is asked for. The
/// plugin's messages are those of its diagnostics; the command line has its
/// own words.
#[test]
fn citation_conflicts_are_in_the_answer_by_default() {
    let b = bundle(&[(
        "x.md",
        "See https://example.test/c.",
        "citations:\n  - url: https://example.test/a\n",
    )]);
    let found = b.conflicts(&[], &[]);
    let listed: Vec<_> = found.iter().map(|c| (c.kind, c.text.as_str())).collect();
    assert_eq!(
        listed,
        [
            (CitationNotLinked, "https://example.test/a"),
            (CitationNotListed, "https://example.test/c"),
        ]
    );
}

/// The plugin's "reads a URL with a parenthesis whole, and not a URL in code,
/// a comment, or a citation that is no web address". The encyclopedia's
/// address is an invented one.
#[test]
fn an_address_with_a_parenthesis_is_whole_and_code_and_comments_are_no_text() {
    let cites = "citations:\n  - url: https://pages.example.test/wiki/Foo_(bar)\n  \
                 - url: doi:10.1000/xyz\n";
    let body = "See [Foo](https://pages.example.test/wiki/Foo_(bar)).\n\n```\ncurl https://y.test\n```\n\n\
                Run `curl https://z.test` %%https://w.test%% and doi:10.1000/xyz.\n";
    assert_eq!(mismatches(cites, body), []);
    let bare = "Bare (https://pages.example.test/wiki/Foo_(bar)), done.";
    assert_eq!(mismatches(cites, bare), []);
}

/// The plugin's "asks nothing of a concept with no citations".
#[test]
fn a_document_without_citations_is_asked_nothing() {
    assert_eq!(mismatches("", "See https://example.test/c."), []);
}

// --- the relationship a text states ------------------------------------------

const ORDERS: &str = "caps/orders.md";
const BILLING: &str = "caps/billing.md";

/// What the ledger declares in the plugin's cases: that it flows to billing.
const LEDGER_FLOWS: &str = "relationships:\n  - {type: flows-to, target: /caps/billing.md}\n";

/// The plugin's three notes, and two more: the plugin's test names the types
/// that the ontology offers, and here they are the types that the graph
/// knows, so a note declares each of them to another. `ledger` is more
/// frontmatter of the ledger.
fn caps<'n>(body: &'n str, extra: &'n str, ledger: &'n str) -> [Note<'n>; 5] {
    [
        (ORDERS, body, extra),
        (BILLING, "# Billing\n", ""),
        ("caps/ledger.md", "# Ledger\n", ledger),
        ("caps/archive.md", "# Archive\n", ""),
        (
            "caps/types.md",
            "# Types\n",
            "relationships:\n  - {type: bounded-by, target: /caps/archive.md}\n  \
             - {type: flows-to, target: /caps/archive.md}\n  \
             - {type: supersedes, target: /caps/archive.md}\n",
        ),
    ]
}

/// The type that the text of `caps/orders.md`, whose title is "orders",
/// states toward `target`, and the line that states it. The note declares
/// nothing, so what it states is a relationship that is not declared.
///
/// The plugin's case "[[ledger]] flows to [[billing]]" states nothing of the
/// note, and here it is a statement about the ledger. So the ledger declares
/// that it flows to billing: any conflict toward billing would then be one
/// that was read as the note's own.
fn stated_toward(body: &str, target: &str) -> Option<(String, String)> {
    let b = bundle(&caps(body, "", LEDGER_FLOWS));
    let found = b.conflicts(&[ORDERS], &[RelationshipNotDeclared, RelationshipDiffers]);
    let mut toward = found
        .into_iter()
        .filter(|c| c.target.as_ref() == Some(b.g.id(target)));
    let conflict = toward.next()?;
    assert_eq!(conflict.kind, RelationshipNotDeclared);
    assert_eq!(conflict.about, None);
    assert!(toward.next().is_none());
    Some((conflict.edge_type.unwrap(), conflict.text))
}

fn stated(body: &str) -> Option<String> {
    stated_toward(body, BILLING).map(|(edge_type, _)| edge_type)
}

/// The plugin's "reads a type named at the start of a clause, or with the
/// document as its subject, in any inflection".
#[test]
fn a_type_is_read_at_the_start_of_a_clause_or_with_the_document_as_subject() {
    let flows = Some("flows-to".to_string());
    let bounded = Some("bounded-by".to_string());
    assert_eq!(
        stated("Flows to [[ledger]] (draft) and the [[billing]] (final)."),
        flows
    );
    let line = "Flows to [Billing](billing.md) each night.";
    assert_eq!(
        stated_toward(line, BILLING),
        Some(("flows-to".to_string(), line.to_string()))
    );
    assert_eq!(stated("**Flows to:** [[ledger]] and [[billing]]."), flows);
    assert_eq!(
        stated("- Scope: bounded by [[billing]]; the rest is ours."),
        bounded
    );
    assert_eq!(
        stated("This capability is bounded by [[billing]]."),
        bounded
    );
    assert_eq!(stated("It now flows to [[billing]]."), flows);
    assert_eq!(
        stated("Orders supersedes [[billing]]."),
        Some("supersedes".to_string())
    );
    assert_eq!(
        stated("| Output | flowing to [[billing]] | nightly |"),
        flows
    );
}

/// The plugin's "states nothing when the type is negated, passive, about
/// another subject, past the clause, or absent".
#[test]
fn nothing_is_stated_when_the_type_is_denied_passive_or_of_another_subject() {
    for body in [
        "This capability does not flow to [[billing]].",
        "Is not bounded by [[billing]].",
        "This record is superseded by [[billing]].",
        "[[ledger]] flows to [[billing]].",
        "The finance team flows to [[billing]].",
        "This week we superseded [[billing]].",
        "Flows to the warehouse; see [[billing]].",
        "| Flows to the warehouse | [[billing]] |",
        "It is bounded by the same rules as [[billing]].",
        "Related to [[billing]].",
        "Not true: supersedes [[billing]].",
        "Never mind. Supersedes [[billing]]?",
        "```\nflows to [[billing]]\n```",
        // The section mirrors the frontmatter: it is no text, and what it
        // lists is declared.
        "## Relationships\n\n- flows-to [Billing](billing.md)",
    ] {
        assert_eq!(stated(body), None, "{body}");
    }
}

/// The plugin's "states nothing when the text names two different types for
/// the same target".
#[test]
fn two_types_for_one_target_state_nothing() {
    assert_eq!(
        stated("Flows to [[billing]].\nBounded by [[billing]]."),
        None
    );
}

// --- what the plugin has no test of ------------------------------------------

#[test]
fn a_stated_relationship_is_held_to_what_the_document_declares() {
    let body = "# Orders\n\nFlows to [[billing]] each night.\nBounded by [[ledger]].\n";
    let declares = |types: &[&str]| {
        let lines = types
            .iter()
            .map(|t| format!("  - {{type: {t}, target: /caps/billing.md}}\n"));
        format!("relationships:\n{}", lines.collect::<String>())
    };
    let found = |extra: &str| {
        let b = bundle(&caps(body, extra, ""));
        let found = b.conflicts(&[ORDERS], &[]);
        let listed = found.into_iter().map(|c| {
            let target = c.target.as_ref().map(|id| b.g.name(id).to_string());
            (c.kind, c.line, c.edge_type, c.declared, target, c.text)
        });
        listed.collect::<Vec<_>>()
    };
    let ledger = |line: usize| {
        (
            RelationshipNotDeclared,
            Some(line),
            Some("bounded-by".to_string()),
            Vec::new(),
            Some("caps/ledger.md".to_string()),
            "Bounded by [[ledger]].".to_string(),
        )
    };
    let billing = |kind, line: usize, declared: &[&str]| {
        (
            kind,
            Some(line),
            Some("flows-to".to_string()),
            strings(declared),
            Some(BILLING.to_string()),
            "Flows to [[billing]] each night.".to_string(),
        )
    };
    // It declares nothing to either.
    assert_eq!(
        found(""),
        [billing(RelationshipNotDeclared, 9, &[]), ledger(10)]
    );
    // It declares other types to the one: the frontmatter is three lines
    // longer.
    assert_eq!(
        found(&declares(&["bounded-by", "Supersedes"])),
        [
            billing(RelationshipDiffers, 12, &["bounded-by", "supersedes"]),
            ledger(13)
        ]
    );
    // It declares the stated type among others, in another spelling.
    assert_eq!(found(&declares(&["bounded-by", "FlowsTo"])), [ledger(13)]);
}

/// The conflicts of `body` in `caps/orders.md`, which declares nothing:
/// kind, the document each is about, the stated type, what that document
/// declares to the target, and the target.
type Held = (ConflictKind, Option<String>, String, Vec<String>, String);

fn held(body: &str, ledger: &str) -> Vec<Held> {
    let b = bundle(&caps(body, "", ledger));
    let found = b.conflicts(&[], &[]);
    let name = |id: &DocId| b.g.name(id).to_string();
    let listed = found.into_iter().map(|c| {
        // The conflict is where the sentence is written, whatever it is about.
        assert_eq!(c.id.as_ref().map(name).as_deref(), Some(ORDERS));
        assert_eq!(c.line, Some(7));
        assert_eq!(c.text, body.trim());
        (
            c.kind,
            c.about.as_ref().map(name),
            c.edge_type.unwrap(),
            c.declared,
            name(c.target.as_ref().unwrap()),
        )
    });
    listed.collect()
}

/// A line that opens with a link to another document is about that
/// document: what it states is held to what that one declares.
#[test]
fn a_line_that_opens_with_a_link_is_held_to_the_document_it_names() {
    let ledger = Some("caps/ledger.md".to_string());
    let about = |kind, stated: &str, declared: &[&str], target: &str| {
        (
            kind,
            ledger.clone(),
            stated.to_string(),
            strings(declared),
            target.to_string(),
        )
    };
    let flows = "relationships:\n  - {type: FlowsTo, target: /caps/billing.md}\n";
    let bounded = "relationships:\n  - {type: bounded-by, target: /caps/billing.md}\n";
    for body in [
        "[[ledger]] flows to [[billing]].",
        "- [Ledger](ledger.md): the book of entries. Flows to [[billing]] each night.",
        "| [[ledger]] | The book | Flows to [[billing]] |",
        "1. [[ledger]] also flows to the [[billing]].",
    ] {
        // The named document declares it: nothing.
        assert_eq!(held(body, flows), [], "{body}");
        // It declares nothing to the target.
        assert_eq!(
            held(body, ""),
            [about(RelationshipNotDeclared, "flows-to", &[], BILLING)],
            "{body}"
        );
        // It declares another type.
        assert_eq!(
            held(body, bounded),
            [about(
                RelationshipDiffers,
                "flows-to",
                &["bounded-by"],
                BILLING
            )],
            "{body}"
        );
    }
    // The title of the page still means the page, which declares nothing.
    assert_eq!(
        held(
            "- [[ledger]]: the book. Orders supersedes [[billing]].",
            flows
        ),
        [(
            RelationshipNotDeclared,
            None,
            "supersedes".to_string(),
            Vec::new(),
            BILLING.to_string()
        )]
    );
    // What the named document is to itself states nothing, and what another
    // subject does is not stated of it.
    for body in [
        "- [[ledger]]: the book. Flows to [[ledger]].",
        "- [[ledger]]: the book. The finance team flows to [[billing]].",
        "- [[ledger]] does not flow to [[billing]].",
        "See [[ledger]] flows to [[billing]].",
    ] {
        assert_eq!(held(body, ""), [], "{body}");
    }
    // Two types for one named document and one target state nothing.
    assert_eq!(
        held(
            "- [[ledger]]: Flows to [[billing]]. Bounded by [[billing]].",
            ""
        ),
        []
    );
    // The page and the named document are held apart: one line of each.
    let b = bundle(&caps(
        "Flows to [[billing]].\n- [[ledger]]: Bounded by [[billing]].",
        "",
        "",
    ));
    let found = b.conflicts(&[], &[]);
    let listed: Vec<_> = found
        .iter()
        .map(|c| (c.line, c.about.is_some(), c.edge_type.as_deref()))
        .collect();
    assert_eq!(
        listed,
        [
            (Some(7), false, Some("flows-to")),
            (Some(8), true, Some("bounded-by"))
        ]
    );
}

/// What a pronoun's statement was held to, in `caps/orders.md`: kind, the
/// documents that it may be about, the stated type, and what they declare.
type Either = (ConflictKind, Vec<String>, String, Vec<String>);

/// The conflicts of `body` toward billing, where `orders` and `ledger` are
/// what the page and the ledger declare.
fn either(body: &str, orders: &str, ledger: &str) -> Vec<Either> {
    let related = (
        "caps/related.md",
        "# Related\n",
        "relationships:\n  - {type: relates-to, target: /caps/archive.md}\n",
    );
    let mut list = caps(body, orders, ledger).to_vec();
    list.push(related);
    let b = bundle(&list);
    let found = b.conflicts(&[], &[]);
    let listed = found.into_iter().map(|c| {
        // The tool does not know which was meant: it names no one.
        assert_eq!(c.about, None);
        assert_eq!(c.id.as_ref().map(|id| b.g.name(id)), Some(ORDERS));
        assert_eq!(c.target.as_ref().map(|id| b.g.name(id)), Some(BILLING));
        let candidates = b.g.names(&c.candidates);
        let candidates = candidates.into_iter().map(ToString::to_string);
        (
            c.kind,
            candidates.collect(),
            c.edge_type.unwrap(),
            c.declared,
        )
    });
    listed.collect()
}

/// A pronoun after a link to another document may mean the page or that
/// document, the last one linked before it. Its statement is a conflict only
/// when neither declares it. The rule that it means the nearest document was
/// tried on a real bundle, and gave false reports where it meant the page.
#[test]
fn a_pronoun_that_may_mean_either_is_a_conflict_only_when_neither_declares_it() {
    let declares =
        |edge: &str| format!("relationships:\n  - {{type: {edge}, target: /caps/billing.md}}\n");
    let (flows, bounded, supersedes) = (
        declares("flows-to"),
        declares("bounded-by"),
        declares("supersedes"),
    );
    let both = strings(&[ORDERS, "caps/ledger.md"]);
    for body in [
        "[[archive]] holds the old books. The [[ledger]] is the new one, so it flows to [[billing]].",
        "Orders are kept in the [[ledger]]. It now flows to [[billing]].",
        "See the [[archive]] and the [[ledger]]; this book is flowing to [[billing]].",
        "- **[[ledger]]** is the book. It now flows to [[billing]].",
    ] {
        // Only the page declares it, only the named document, or both.
        assert_eq!(either(body, &flows, ""), [], "{body}");
        assert_eq!(either(body, "", &flows), [], "{body}");
        assert_eq!(either(body, &flows, &flows), [], "{body}");
        assert_eq!(either(body, &flows, &bounded), [], "{body}");
        // Neither declares anything: the conflict has both, the page first.
        let flows_to = "flows-to".to_string();
        assert_eq!(
            either(body, "", ""),
            [(
                RelationshipNotDeclared,
                both.clone(),
                flows_to.clone(),
                vec![]
            )],
            "{body}"
        );
        // One declares another type, or each does: all of them are given.
        assert_eq!(
            either(body, "", &bounded),
            [(
                RelationshipDiffers,
                both.clone(),
                flows_to.clone(),
                strings(&["bounded-by"])
            )],
            "{body}"
        );
        assert_eq!(
            either(body, &supersedes, &bounded),
            [(
                RelationshipDiffers,
                both.clone(),
                flows_to,
                strings(&["bounded-by", "supersedes"])
            )],
            "{body}"
        );
    }
    // The most general type is borne out by anything that either declares.
    let relates = "Orders are kept in the [[ledger]]. It relates to [[billing]].";
    assert_eq!(either(relates, &bounded, ""), []);
    assert_eq!(either(relates, "", &bounded), []);
    assert_eq!(
        either(relates, "", ""),
        [(
            RelationshipNotDeclared,
            both,
            "relates-to".to_string(),
            vec![]
        )]
    );
    // No link comes before the pronoun, or only one to the target: it is the
    // page, as in the plugin, whatever the ledger declares.
    for body in [
        "It now flows to [[billing]], as the [[ledger]] does.",
        "This capability flows to [[billing]].",
        "See [[billing]]. It flows to [[billing]].",
    ] {
        assert_eq!(
            either(body, "", &flows),
            [(
                RelationshipNotDeclared,
                vec![],
                "flows-to".to_string(),
                vec![]
            )],
            "{body}"
        );
        assert_eq!(either(body, &flows, ""), [], "{body}");
    }
}

/// The most general type is borne out by any declared relationship.
#[test]
fn a_stated_relates_to_is_borne_out_by_any_relationship() {
    let types = |ledger: &'static str, orders: &'static str, body: &'static str| {
        let related = (
            "caps/related.md",
            "# Related\n",
            "relationships:\n  - {type: relates-to, target: /caps/archive.md}\n",
        );
        let mut list = caps(body, orders, ledger).to_vec();
        list.push(related);
        let b = bundle(&list);
        let found = b.conflicts(&[ORDERS], &[]);
        let listed = found.into_iter().map(|c| {
            let about = c.about.as_ref().map(|id| b.g.name(id).to_string());
            (c.kind, about, c.edge_type.unwrap(), c.declared)
        });
        listed.collect::<Vec<_>>()
    };
    let bounded = "relationships:\n  - {type: bounded-by, target: /caps/billing.md}\n";
    let page = "Relates to [[billing]].";
    let named = "- [[ledger]]: the book. Relates to [[billing]].";
    // Another type is declared: nothing, and never a type that differs.
    assert_eq!(types("", bounded, page), []);
    assert_eq!(types(bounded, "", named), []);
    // None is declared.
    assert_eq!(
        types(bounded, "", page),
        [(
            RelationshipNotDeclared,
            None,
            "relates-to".to_string(),
            vec![]
        )]
    );
    assert_eq!(
        types("", bounded, named),
        [(
            RelationshipNotDeclared,
            Some("caps/ledger.md".to_string()),
            "relates-to".to_string(),
            vec![]
        )]
    );
    // Every other type must be the one that is declared.
    assert_eq!(
        types("", bounded, "Flows to [[billing]]."),
        [(
            RelationshipDiffers,
            None,
            "flows-to".to_string(),
            strings(&["bounded-by"])
        )]
    );
}

/// Figures and dates are found only when they are asked for, and the answer
/// says how many were not shown.
#[test]
fn figures_and_dates_are_found_on_request_and_counted_when_left_out() {
    let body = map();
    let x = (
        "x.md",
        "See https://example.test/c.",
        "citations:\n  - url: https://example.test/a\n",
    );
    let b = bundle(&[GROWER, (MAP, &body, ""), x]);
    let page = Page {
        limit: 100,
        offset: 0,
    };
    let found = b.ask(&[], &[], page);
    let kinds: Vec<ConflictKind> = found.conflicts.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [CitationNotLinked, CitationNotListed]);
    assert_eq!(found.total, 2);
    assert_eq!(found.kinds.keys().copied().collect::<Vec<_>>(), kinds);
    assert_eq!(
        found.left_out.into_iter().collect::<Vec<_>>(),
        [(Figure, 4), (Unverifiable, 3)]
    );
    // What is asked for by name is found, and the rest is counted.
    let found = b.ask(&[], &[Figure], page);
    assert_eq!((found.total, found.kinds[&Figure]), (4, 4));
    assert_eq!(
        found.left_out.into_iter().collect::<Vec<_>>(),
        [
            (Unverifiable, 3),
            (CitationNotLinked, 1),
            (CitationNotListed, 1)
        ]
    );
    let found = b.ask(&[], &EVERY, page);
    assert_eq!(found.total, 9);
    assert!(found.left_out.is_empty());
}

/// A web address is one conflict with every document it is of.
#[test]
fn citation_conflicts_are_one_for_each_address_with_their_documents() {
    let cites = |urls: &[&str]| {
        let lines = urls.iter().map(|url| format!("  - url: {url}\n"));
        format!("citations:\n{}", lines.collect::<String>())
    };
    let (a, z) = ("https://example.test/a", "https://example.test/z");
    let both = cites(&[z, a]);
    let one = cites(&[a]);
    let b = bundle(&[
        ("n/third.md", "See https://example.test/c.", &both),
        ("n/first.md", "Nothing.", &both),
        (
            "m/second.md",
            "See https://example.test/c and $40 a month through [[first]].",
            &one,
        ),
        ("n/none.md", "See https://example.test/c.", ""),
    ]);
    let page = Page {
        limit: 100,
        offset: 0,
    };
    let found = b.ask(&[], &EVERY, page);
    let listed = found.conflicts.iter().map(|c| {
        let of = c.id.as_ref().map(|id| b.g.name(id));
        (c.kind, c.text.as_str(), of, c.line, b.g.names(&c.docs))
    });
    assert_eq!(
        listed.collect::<Vec<_>>(),
        [
            // A conflict of a line comes first.
            (
                Figure,
                "See https://example.test/c and $40 a month through [[first]].",
                Some("m/second.md"),
                Some(9),
                vec![]
            ),
            // Then by kind, by address, and the documents by path.
            (
                CitationNotLinked,
                a,
                None,
                None,
                vec!["m/second.md", "n/first.md", "n/third.md"]
            ),
            (
                CitationNotLinked,
                z,
                None,
                None,
                vec!["n/first.md", "n/third.md"]
            ),
            (
                CitationNotListed,
                "https://example.test/c",
                None,
                None,
                vec!["m/second.md", "n/third.md"]
            ),
        ]
    );
    // The numbers are of the conflicts, not of the documents.
    assert_eq!((found.total, found.kinds[&CitationNotLinked]), (4, 2));
    // Only the documents that are named are in a conflict.
    let named = b.ask(&["n/third.md", "n/none.md"], &[], page);
    let listed: Vec<_> = named
        .conflicts
        .iter()
        .map(|c| (c.text.as_str(), b.g.names(&c.docs)))
        .collect();
    assert_eq!(
        listed,
        [
            (a, vec!["n/third.md"]),
            (z, vec!["n/third.md"]),
            ("https://example.test/c", vec!["n/third.md"]),
        ]
    );
}

/// An address that more documents share than one conflict holds is in
/// several, one after the other, and every document is in one of them.
#[test]
fn an_address_of_many_documents_is_in_conflicts_that_together_have_them_all() {
    let extra = "citations:\n  - url: https://example.test/a\n";
    let paths: Vec<String> = (0..MAX_CONFLICT_DOCS * 2 + 5)
        .map(|n| format!("n/doc-{n:03}.md"))
        .collect();
    let list: Vec<Note<'_>> = paths
        .iter()
        .map(|path| (path.as_str(), "Text.", extra))
        .collect();
    let b = bundle(&list);
    let first = b.ask(
        &[],
        &[],
        Page {
            limit: 2,
            offset: 0,
        },
    );
    assert_eq!((first.total, first.next_offset), (3, Some(2)));
    let second = b.ask(
        &[],
        &[],
        Page {
            limit: 2,
            offset: 2,
        },
    );
    assert_eq!(second.next_offset, None);
    let all = [first.conflicts, second.conflicts].concat();
    let sizes: Vec<usize> = all.iter().map(|c| c.docs.len()).collect();
    assert_eq!(sizes, [MAX_CONFLICT_DOCS, MAX_CONFLICT_DOCS, 5]);
    let docs: Vec<DocId> = all.into_iter().flat_map(|c| c.docs).collect();
    assert_eq!(b.g.names(&docs), paths);
}

#[test]
fn two_pages_joined_are_the_whole_and_the_numbers_are_of_all() {
    let body = map();
    let b = bundle(&[GROWER, (MAP, &body, "")]);
    let whole = b.ask(
        &[],
        &ON_REQUEST,
        Page {
            limit: 100,
            offset: 0,
        },
    );
    assert_eq!((whole.total, whole.next_offset), (7, None));
    // The grower's note and the map; eight lines of the map link the note.
    assert_eq!((whole.documents, whole.lines), (2, 8));
    let first = b.ask(
        &[],
        &ON_REQUEST,
        Page {
            limit: 3,
            offset: 0,
        },
    );
    assert_eq!((first.total, first.next_offset), (7, Some(3)));
    let second = b.ask(
        &[],
        &ON_REQUEST,
        Page {
            limit: 100,
            offset: 3,
        },
    );
    assert_eq!(second.next_offset, None);
    assert_eq!(first.kinds, whole.kinds);
    assert_eq!((whole.kinds[&Unverifiable], whole.kinds[&Figure]), (3, 4));
    assert_eq!(
        [first.conflicts, second.conflicts].concat(),
        whole.conflicts
    );
}

#[test]
fn only_the_documents_that_are_named_are_read() {
    let body = map();
    let b = bundle(&[
        GROWER,
        (MAP, &body, ""),
        (
            "x.md",
            "See https://example.test/c.",
            "citations:\n  - url: https://example.test/a\n",
        ),
    ]);
    let all = b.ask(
        &[],
        &EVERY,
        Page {
            limit: 100,
            offset: 0,
        },
    );
    assert_eq!((all.documents, all.total), (3, 9));
    // The conflicts of the map's lines come before those of the citations
    // of `x.md`.
    let paths = all.conflicts.iter().map(|c| match &c.id {
        Some(id) => vec![b.g.name(id)],
        None => b.g.names(&c.docs),
    });
    let paths: Vec<Vec<&str>> = paths.collect();
    assert_eq!(paths[6..], [[MAP], ["x.md"], ["x.md"]]);
    let one = b.ask(
        &["x.md"],
        &[],
        Page {
            limit: 100,
            offset: 0,
        },
    );
    assert_eq!((one.documents, one.lines, one.total), (1, 0, 2));
    let two = b.ask(
        &["x.md", GROWER.0],
        &[Figure],
        Page {
            limit: 100,
            offset: 0,
        },
    );
    assert_eq!((two.documents, two.total), (2, 0));
}

#[test]
fn a_document_that_does_not_hold_is_read_only_when_asked_for() {
    let old = (
        "x-old.md",
        "See https://example.test/c.",
        "citations:\n  - url: https://example.test/a\n",
    );
    let new = (
        "x.md",
        "# X\n",
        "relationships:\n  - {type: supersedes, target: /x-old.md}\n",
    );
    let b = bundle(&[old, new]);
    assert_eq!(b.conflicts(&[], &[]), []);
    assert_eq!(b.conflicts(&["x-old.md"], &[]), []);
    let query = ConflictQuery {
        ids: None,
        kinds: Vec::new(),
        include_expired: true,
        page: Page {
            limit: 100,
            offset: 0,
        },
    };
    let found = b.g.graph.conflicts(&b.texts, &b.beside, &query);
    assert_eq!((found.documents, found.total), (2, 2));
}
