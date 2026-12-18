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
//! Two cases of the plugin that state a relationship state nothing here,
//! "- Scope: bounded by [[billing]]" and "| Output | flowing to [[billing]]
//! |": a label of other words than the name of the page is about something
//! else, and a clause without a subject states only the form of the type.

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
    bundle_at(list, "2026-12-17", true)
}

/// The bundle as it is at `when`. Without `titles`, no note has a title.
fn bundle_at(list: &[Note<'_>], when: &str, titles: bool) -> Bundle {
    let (mut files, mut texts, mut cited) = (Vec::new(), Vec::new(), Vec::new());
    for (n, (path, body, extra)) in list.iter().enumerate() {
        let id = id(n + 1);
        let name = path.rsplit('/').next().unwrap();
        let title = name.strip_suffix(".md").unwrap();
        let title = if titles {
            format!("title: \"{title}\"\n")
        } else {
            String::new()
        };
        let head = format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\n{title}{extra}---\n",
            id.uuid()
        );
        let file = format!("{head}{body}\n");
        let start = HEAD + extra.lines().count() + usize::from(titles);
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
        g: notes(&files, when),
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
    // The plugin reads "- Scope: bounded by [[billing]]; the rest is ours."
    // too. Here a label of other words than the name of the page says that
    // the line is about something else (the second review, finding 3), so
    // the case is among those that state nothing, below. The name of the
    // page as the label is read.
    assert_eq!(
        stated("- Orders: bounded by [[billing]]; the rest is ours."),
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
    // The plugin reads "| Output | flowing to [[billing]] | nightly |" too.
    // Here a clause without a subject states only the form of the type
    // (finding 4), and a row whose first cell has other words is about
    // something else (finding 3). The form of the type in a row whose
    // first cell is the name of the page is read.
    assert_eq!(stated("| Orders | flows to [[billing]] | nightly |"), flows);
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
        // What the plugin reads and this tool does not: see the cases above.
        "- Scope: bounded by [[billing]]; the rest is ours.",
        "| Output | flowing to [[billing]] | nightly |",
        "| Output | flows to [[billing]] | nightly |",
        "| Orders | flowing to [[billing]] | nightly |",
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

// --- what a review found, 2026-12-18 -------------------------------------------

/// The conflicts of the first note of `list` and of no other: kind, the
/// stated type, the line, and its text.
fn first_states(b: &Bundle, path: &str) -> Vec<(ConflictKind, String, Option<usize>, String)> {
    let found = b.conflicts(&[path], &[]);
    let listed = found.into_iter().map(|c| {
        assert_eq!((&c.about, c.candidates.len()), (&None, 0));
        (c.kind, c.edge_type.unwrap(), c.line, c.text)
    });
    listed.collect()
}

/// Notes that give the graph the types `extends` and `supersedes`, and a
/// pattern to state them toward.
const P01: Note<'static> = ("pats/P01.md", "# P01\n", "");
const KNOWN: Note<'static> = (
    "pats/known.md",
    "# Known\n",
    "relationships:\n  - {type: extends, target: /pats/P01.md}\n  \
     - {type: supersedes, target: /pats/P01.md}\n",
);

/// Finding 1: the title of the document is its subject whatever marks the
/// title has: a parenthesis, a colon, or a mark that ends a clause.
#[test]
fn the_title_of_the_document_is_its_subject_whatever_marks_it_has() {
    for name in [
        "Retrieval-Augmented Generation (RAG)",
        "Pattern: Retry",
        "Stop; Then _Retry_",
        "Plain Title",
    ] {
        let path = format!("pats/{name}.md");
        let line = format!("{name} extends [[P01]].");
        let b = bundle(&[(&path, &line, ""), P01, KNOWN]);
        assert_eq!(
            first_states(&b, &path),
            [(
                RelationshipNotDeclared,
                "extends".to_string(),
                Some(7),
                line
            )],
            "{name}"
        );
        // A denial after the title still denies, and one inside it does not.
        let denied = format!("{name} never extends [[P01]].");
        let b = bundle(&[(&path, &denied, ""), P01, KNOWN]);
        assert_eq!(first_states(&b, &path), [], "{name}");
    }
    let path = "pats/No Retry.md";
    let b = bundle(&[(path, "No Retry extends [[P01]].", ""), P01, KNOWN]);
    assert_eq!(first_states(&b, path).len(), 1);
}

/// Finding 2: a line that opens with a link that is no document the reader
/// may see says nothing of the page with a clause that has no subject. A
/// clause with a subject is read as ever, and a link to the page itself
/// opens a line about the page.
#[test]
fn a_line_that_opens_with_a_link_to_no_document_states_nothing_without_a_subject() {
    let states = |body: &str| {
        let b = bundle(&caps(body, "", ""));
        first_states(&b, ORDERS)
            .into_iter()
            .map(|c| c.1)
            .collect::<Vec<_>>()
    };
    for body in [
        "- [RFC 9110](https://example.test/rfc9110): Supersedes [[billing]].",
        "- [[Not Yet Written]]: Flows to [[billing]].",
        "| [Gone](gone.md) | Flows to [[billing]] |",
        "- **[[Not Yet Written]]** flows to [[billing]].",
        // A pronoun there is of that other thing too.
        "- [[Not Yet Written]]: the rest. It supersedes [[billing]].",
        "- [RFC 9110](https://example.test/rfc9110): this standard supersedes [[billing]].",
    ] {
        assert_eq!(states(body), Vec::<String>::new(), "{body}");
    }
    for body in [
        "- [[Not Yet Written]]: Orders supersedes [[billing]].",
        "- [[orders]]: Supersedes [[billing]].",
        "See [RFC 9110](https://example.test/rfc9110). Supersedes [[billing]].",
    ] {
        assert_eq!(states(body), ["supersedes"], "{body}");
    }
}

/// Finding 4: types that a sentence has in the same words are one statement,
/// which any of them bears out.
#[test]
fn types_that_read_alike_are_one_statement() {
    let alike = (
        "caps/alike.md",
        "# Alike\n",
        "relationships:\n  - {type: flow-to, target: /caps/archive.md}\n  \
         - {type: relates-to, target: /caps/archive.md}\n  \
         - {type: related-to, target: /caps/archive.md}\n",
    );
    let states = |body: &'static str, orders: &'static str| {
        let mut list = caps(body, orders, "").to_vec();
        list.push(alike);
        let b = bundle(&list);
        b.conflicts(&[ORDERS], &[])
    };
    let declares = |edge: &str| -> &'static str {
        match edge {
            "flow-to" => "relationships:\n  - {type: flow-to, target: /caps/billing.md}\n",
            "flows-to" => "relationships:\n  - {type: FlowsTo, target: /caps/billing.md}\n",
            "bounded-by" => "relationships:\n  - {type: bounded-by, target: /caps/billing.md}\n",
            _ => "",
        }
    };
    // Nothing is declared: one conflict, of the first of the names.
    let found = states("Flows to [[billing]].", "");
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].kind, found[0].edge_type.as_deref()),
        (RelationshipNotDeclared, Some("flow-to"))
    );
    // Either name bears it out.
    assert_eq!(states("Flows to [[billing]].", declares("flow-to")), []);
    assert_eq!(states("Flows to [[billing]].", declares("flows-to")), []);
    let found = states("Flows to [[billing]].", declares("bounded-by"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, RelationshipDiffers);
    // The most general type, in either of its names, is borne out by any
    // relationship, and is a conflict when there is none.
    assert_eq!(
        states("Relates to [[billing]].", declares("bounded-by")),
        []
    );
    assert_eq!(states("Relates to [[billing]].", "").len(), 1);
    // Types that read differently are still two, and state nothing.
    assert_eq!(
        states("Flows to [[billing]].\nBounded by [[billing]].", ""),
        []
    );
}

/// Finding 5: the Relationships section is the mirror of the frontmatter
/// down to the next heading of its level or above, and a line of code is no
/// heading.
#[test]
fn the_mirror_of_the_frontmatter_ends_at_a_heading_of_its_level() {
    let cited = "citations:\n  - url: https://example.test/a\n";
    let unlinked = (CitationNotLinked, "https://example.test/a".to_string());
    let body = "## Relationships\n### Outside\n- relates-to https://example.test/b";
    assert_eq!(mismatches(cited, body), std::slice::from_ref(&unlinked));
    let body = "## Relationships\n\n```\n# not a heading\n```\n\n- relates-to https://example.test/b\n\n\
                ## After\n\nSee https://example.test/c.";
    assert_eq!(
        mismatches(cited, body),
        [
            unlinked.clone(),
            (CitationNotListed, "https://example.test/c".to_string())
        ]
    );
    // A heading in code after the section does not open it again.
    let body =
        "## Relationships\n\n## After\n\n```\n## Relationships\n```\n\nSee https://example.test/c.";
    assert_eq!(
        mismatches(cited, body),
        [
            unlinked,
            (CitationNotListed, "https://example.test/c".to_string())
        ]
    );
}

/// Finding 6: a sentence that is written over several lines is read as one.
/// The conflict is at the line where its clause starts, with the lines of
/// the clause, whole.
#[test]
fn a_sentence_over_several_lines_is_read_as_one() {
    let read = |body: &str, ledger: &str| {
        let b = bundle(&caps(body, "", ledger));
        let found = b.conflicts(&[ORDERS], &[]);
        let listed = found.into_iter().map(|c| {
            let about = c.about.as_ref().map(|id| b.g.name(id).to_string());
            (c.line, c.text, about, c.candidates.len())
        });
        listed.collect::<Vec<_>>()
    };
    // The denial and the subject are on the line before.
    for body in [
        "This capability does not\nflow to [[billing]].",
        "[[archive]] and its variants\nflow to [[billing]].",
        "The finance team, in its\nyearly round, flows to [[billing]].",
    ] {
        assert_eq!(read(body, ""), [], "{body}");
    }
    // The type itself is over two lines.
    assert_eq!(
        read("# Orders\n\nIt flows\nto [[billing]].", ""),
        [(Some(9), "It flows to [[billing]].".to_string(), None, 0)]
    );
    // Only the lines of the clause are given, each whole.
    assert_eq!(
        read(
            "Orders are old. This\ncapability flows\nto [[billing]]. So it is.\nAnd more.",
            ""
        ),
        [(
            Some(7),
            "Orders are old. This capability flows to [[billing]]. So it is.".to_string(),
            None,
            0
        )]
    );
    // The lines of a list entry that are set in belong to it, and the
    // paragraph opens with the link of its first line.
    let entry = "- [[ledger]]: the book,\n  which is new. Flows to [[billing]].";
    assert_eq!(
        read(entry, ""),
        [(
            Some(8),
            "which is new. Flows to [[billing]].".to_string(),
            Some("caps/ledger.md".to_string()),
            0
        )]
    );
    assert_eq!(read(entry, LEDGER_FLOWS), []);
    // A pronoun looks back over the lines of its paragraph, and no further.
    let wrapped = "Orders are kept in the [[ledger]].\nIt flows to [[billing]].";
    assert_eq!(read(wrapped, "")[0].3, 2);
    assert_eq!(read(wrapped, LEDGER_FLOWS), []);
    // A line right after a list entry belongs to the entry, set in or not.
    let lazy = "- Orders are kept in the [[ledger]].\nIt flows to [[billing]].";
    assert_eq!(read(lazy, "")[0].3, 2);
    assert_eq!(read(lazy, LEDGER_FLOWS), []);
    let entry = "- [[ledger]]: the book.\nFlows to [[billing]].";
    assert_eq!(read(entry, "")[0].2.as_deref(), Some("caps/ledger.md"));
    assert_eq!(read(entry, LEDGER_FLOWS), []);
    for apart in [
        "Orders are kept in the [[ledger]].\n\nIt flows to [[billing]].",
        "- Orders are kept in the [[ledger]].\n- It flows to [[billing]].",
        "- Orders are kept in the [[ledger]].\n\nIt flows to [[billing]].",
        "- Orders are kept in the [[ledger]].\n> It flows to [[billing]].",
        "| Kept in the [[ledger]] |\n| It flows to [[billing]] |",
        "> Orders are kept in the [[ledger]].\nIt flows to [[billing]].",
    ] {
        let found = read(apart, LEDGER_FLOWS);
        assert_eq!(found.len(), 1, "{apart}");
        assert_eq!(found[0].3, 0, "{apart}");
    }
}

/// Finding 7: an address in the citations is read as an address in the text
/// is, and the scheme is the same in capitals.
#[test]
fn a_cited_address_is_read_as_one_in_the_text_is() {
    let zeno = "citations:\n  - url: https://example.test/wiki/Zeno's_paradoxes\n";
    let linked = "See [Zeno](https://example.test/wiki/Zeno's_paradoxes).";
    assert_eq!(mismatches(zeno, linked), []);
    // When it is a conflict, the cited address is given whole.
    assert_eq!(
        mismatches(zeno, "Nothing."),
        [(
            CitationNotLinked,
            "https://example.test/wiki/Zeno's_paradoxes".to_string()
        )]
    );
    let capitals = "citations:\n  - url: HTTPS://example.test/a\n";
    assert_eq!(mismatches(capitals, "See https://example.test/a."), []);
    assert_eq!(
        mismatches(
            CITED,
            "See HTTP://example.test/x and Https://example.test/a."
        ),
        [
            (CitationNotLinked, "https://example.test/b".to_string()),
            (CitationNotListed, "http://example.test/x".to_string()),
        ]
    );
}

/// Finding 8: a relationship that is declared and has ended is not declared,
/// unless what has expired is asked for too.
#[test]
fn a_relationship_that_has_ended_is_not_declared() {
    let ended = "relationships:\n  - type: flows-to\n    target: /caps/billing.md\n    \
                 metadata:\n      validUntil: '2026-06-01T00:00:00Z'\n";
    let found = |list: &[Note<'_>], when: &str, include_expired: bool| {
        let b = bundle_at(list, when, true);
        let query = ConflictQuery {
            ids: Some(vec![b.g.id(ORDERS).clone()]),
            kinds: Vec::new(),
            include_expired,
            page: Page {
                limit: 100,
                offset: 0,
            },
        };
        let found = b.g.graph.conflicts(&b.texts, &b.beside, &query);
        let listed = found.conflicts.into_iter();
        listed
            .map(|c| (c.kind, c.candidates.len(), c.declared))
            .collect::<Vec<_>>()
    };
    // The page declares it, and it has ended.
    let page = caps("Flows to [[billing]].", ended, "");
    assert_eq!(
        found(&page, "2026-12-17", false),
        [(RelationshipNotDeclared, 0, vec![])]
    );
    assert_eq!(found(&page, "2026-12-17", true), []);
    assert_eq!(found(&page, "2026-03-01", false), []);
    // So for the document that a line names, and for both of a pronoun.
    let named = caps("- [[ledger]]: Flows to [[billing]].", "", ended);
    assert_eq!(found(&named, "2026-12-17", false).len(), 1);
    assert_eq!(found(&named, "2026-03-01", false), []);
    let either = caps("See the [[ledger]]. It flows to [[billing]].", "", ended);
    assert_eq!(
        found(&either, "2026-12-17", false),
        [(RelationshipNotDeclared, 2, vec![])]
    );
    assert_eq!(found(&either, "2026-12-17", true), []);
    // One that has ended is no relationship for the most general type.
    let related = (
        "caps/related.md",
        "# Related\n",
        "relationships:\n  - {type: relates-to, target: /caps/archive.md}\n",
    );
    let mut general = caps("Relates to [[billing]].", ended, "").to_vec();
    general.push(related);
    assert_eq!(found(&general, "2026-12-17", false).len(), 1);
    assert_eq!(found(&general, "2026-03-01", false), []);
}

/// Finding 9: a document without a title is named by its file, as every
/// answer names it.
#[test]
fn a_document_without_a_title_is_named_by_its_file() {
    let b = bundle_at(
        &caps("Orders supersedes [[billing]].", "", ""),
        "2026-12-17",
        false,
    );
    assert_eq!(
        first_states(&b, ORDERS),
        [(
            RelationshipNotDeclared,
            "supersedes".to_string(),
            Some(6),
            "Orders supersedes [[billing]].".to_string()
        )]
    );
}

// --- two corrections and "which", 2026-12-18 ----------------------------------

/// A stated relationship of `orders.md`: its kind, the document it is about,
/// the type, the target, and what is declared.
type Which = (ConflictKind, Option<String>, String, String, Vec<String>);

fn which_at(body: &str, ledger: &str, when: &str) -> Vec<Which> {
    let related = (
        "caps/related.md",
        "# Related\n",
        "relationships:\n  - {type: relates-to, target: /caps/archive.md}\n",
    );
    let mut list = caps(body, "", ledger).to_vec();
    list.push(related);
    let b = bundle_at(&list, when, true);
    let found = b.conflicts(&[ORDERS], &[]);
    let name = |id: &DocId| b.g.name(id).to_string();
    let listed = found.into_iter().map(|c| {
        assert_eq!(c.candidates, []);
        let target = c.target.as_ref().map(name).unwrap();
        let about = c.about.as_ref().map(name);
        (c.kind, about, c.edge_type.unwrap(), target, c.declared)
    });
    listed.collect()
}

fn which(body: &str, ledger: &str) -> Vec<Which> {
    which_at(body, ledger, "2026-12-17")
}

/// Correction 2: on a line that opens with a link to no document that may be
/// seen, a pronoun is of that other thing and states nothing, unless a link
/// to a document comes before it: then it may mean that one or the page.
#[test]
fn a_pronoun_after_an_opening_link_to_no_document_states_nothing() {
    let read = |body: &str, ledger: &str| {
        let b = bundle(&caps(body, "", ledger));
        let found = b.conflicts(&[ORDERS], &[]);
        let listed = found.into_iter().map(|c| (c.about, c.candidates.len()));
        listed.collect::<Vec<_>>()
    };
    for body in [
        "- [[Not Yet Written]]: the rest. It flows to [[billing]].",
        "- [RFC 9110](https://example.test/rfc9110): old. This standard flows to [[billing]].",
        "- [[Not Yet Written]]: old.\n  It flows to [[billing]].",
    ] {
        assert_eq!(read(body, ""), [], "{body}");
    }
    let linked = "- [[Not Yet Written]]: see the [[ledger]]. It flows to [[billing]].";
    assert_eq!(read(linked, ""), [(None, 2)]);
    assert_eq!(read(linked, LEDGER_FLOWS), []);
    // The name of the page is still the page, and a line that opens with
    // text is read as ever.
    let named = "- [[Not Yet Written]]: the rest. Orders flows to [[billing]].";
    assert_eq!(read(named, LEDGER_FLOWS), [(None, 0)]);
    assert_eq!(
        read("Old. It flows to [[billing]].", LEDGER_FLOWS),
        [(None, 0)]
    );
}

/// Decision W: "which" before a type is the document linked right before it,
/// and the statement is held to what that one declares.
#[test]
fn which_before_a_type_is_the_document_linked_right_before_it() {
    let ledger = || Some("caps/ledger.md".to_string());
    let (flows, billing) = ("flows-to".to_string(), BILLING.to_string());
    let undeclared = || {
        vec![(
            RelationshipNotDeclared,
            ledger(),
            flows.clone(),
            billing.clone(),
            vec![],
        )]
    };
    let bounded = "relationships:\n  - {type: bounded-by, target: /caps/billing.md}\n";
    let body = "See the [[ledger]], which flows to [[billing]].";
    // Declared, not declared, and declared with another type.
    assert_eq!(which(body, LEDGER_FLOWS), []);
    assert_eq!(which(body, ""), undeclared());
    assert_eq!(
        which(body, bounded),
        [(
            RelationshipDiffers,
            ledger(),
            flows.clone(),
            billing.clone(),
            strings(&["bounded-by"])
        )]
    );
    // Every target of the clause is held to that document.
    let two = "See the [[ledger]], which flows to [[billing]] and [[archive]].";
    assert_eq!(
        which(two, LEDGER_FLOWS),
        [(
            RelationshipNotDeclared,
            ledger(),
            flows.clone(),
            "caps/archive.md".to_string(),
            vec![]
        )]
    );
    assert_eq!(which(two, "").len(), 2);
    // Only a comma, space, closing emphasis, or a closing parenthesis may
    // stand between the link and "which"; words such as "is" may follow it.
    for body in [
        "The **[[ledger]]** which also flows to [[billing]].",
        "A book ([[ledger]]), which is now flowing to [[billing]].",
        "See the [[ledger]], which\nflows to [[billing]].",
        "- [[archive]]: old. See the [[ledger]], which flows to [[billing]].",
    ] {
        assert_eq!(which(body, ""), undeclared(), "{body}");
        assert_eq!(which(body, LEDGER_FLOWS), [], "{body}");
    }
    // The most general type is borne out by any relationship, and one that
    // has ended is none.
    let relates = "See the [[ledger]], which relates to [[billing]].";
    assert_eq!(which(relates, LEDGER_FLOWS), []);
    assert_eq!(which(relates, "").len(), 1);
    let ended = "relationships:\n  - type: flows-to\n    target: /caps/billing.md\n    \
                 metadata:\n      validUntil: '2026-06-01T00:00:00Z'\n";
    assert_eq!(which(body, ended), undeclared());
    assert_eq!(which_at(body, ended, "2026-03-01"), []);
}

/// Decision W: without a link to a document right before it, "which" is of
/// something else: nothing is stated, of the page or of any document.
#[test]
fn which_without_a_document_right_before_it_states_nothing() {
    for body in [
        "The old book, which flows to [[billing]].",
        "The [[ledger]] book, which flows to [[billing]].",
        "See [[Not Yet Written]], which flows to [[billing]].",
        "See [the site](https://example.test/site), which flows to [[billing]].",
        "See the [[ledger]]. The book, which flows to [[billing]].",
        // A denial, and what a document is to itself.
        "See the [[ledger]], which does not flow to [[billing]].",
        "See the [[ledger]], which never flows to [[billing]].",
        "See [[billing]], which flows to [[billing]].",
        // "that" is no part of the rule.
        "See the [[ledger]] that flows to [[billing]].",
    ] {
        assert_eq!(which(body, ""), [], "{body}");
    }
    // The page itself before "which" is the page.
    let own = "See [[orders]], which flows to [[billing]].";
    assert_eq!(
        which(own, ""),
        [(
            RelationshipNotDeclared,
            None,
            "flows-to".to_string(),
            BILLING.to_string(),
            vec![]
        )]
    );
}

// --- where a clause of "which" ends, 2026-12-18 --------------------------------

/// What `orders.md` states with "which" or else: who it is about and the
/// target, in the order of the answer: by the path of the target.
fn toward(body: &str, ledger: &str) -> Vec<(Option<String>, String)> {
    let found = which(body, ledger).into_iter();
    found
        .map(|(_, about, _, target, _)| (about, target))
        .collect()
}

/// Rule W2: when the document before "which" is itself an entry of a list,
/// its clause ends at the first comma after the type, and what follows that
/// comma is the next entry of the list, not a target.
#[test]
fn a_which_clause_of_a_list_entry_ends_at_the_first_comma() {
    let ledger = || Some("caps/ledger.md".to_string());
    let (flows, billing) = ("flows-to".to_string(), BILLING.to_string());
    let bounded = "relationships:\n  - {type: bounded-by, target: /caps/billing.md}\n";
    // The sentence of the bundle: the entry after the clause is not held to
    // the ledger, whatever the ledger declares.
    let entry = "- Explanation: [[archive]], [[related]], and [[ledger]], which flows to \
                 [[billing]], and [[types]]";
    assert_eq!(
        which(entry, bounded),
        [(
            RelationshipDiffers,
            ledger(),
            flows.clone(),
            billing.clone(),
            strings(&["bounded-by"])
        )]
    );
    assert_eq!(
        which(entry, ""),
        [(
            RelationshipNotDeclared,
            ledger(),
            flows,
            billing.clone(),
            vec![]
        )]
    );
    assert_eq!(which(entry, LEDGER_FLOWS), []);
    // Each joiner of a list: a comma, "and", "or", and a comma with either.
    for joined in [
        "See [[archive]], [[ledger]], which flows to [[billing]], [[types]].",
        "See [[archive]] and [[ledger]], which flows to [[billing]], and [[types]].",
        "See [[archive]] or **[[ledger]]**, which flows to [[billing]], or [[types]].",
        "See [[archive]], or [[ledger]] which flows to [[billing]], [[types]], and [[related]].",
    ] {
        assert_eq!(
            toward(joined, ""),
            [(ledger(), billing.clone())],
            "{joined}"
        );
    }
    // Targets that "and" or "or" joins with no comma are of the clause.
    let two = "See [[related]] and [[ledger]], which flows to [[billing]] and [[archive]], and [[types]].";
    assert_eq!(
        toward(two, ""),
        [
            (ledger(), "caps/archive.md".to_string()),
            (ledger(), billing)
        ]
    );
    // A comma in parentheses ends nothing.
    let aside = "See [[related]] and [[ledger]], which flows to [[billing]] (old, slow) and [[archive]], and [[types]].";
    assert_eq!(toward(aside, "").len(), 2);
}

/// Rule W2: over several lines, the conflict has the lines of the clause
/// and no line of the next entry.
#[test]
fn a_which_clause_of_a_list_entry_has_its_own_lines() {
    let body = "- Explanation: [[archive]],\n  [[related]],\n  and [[ledger]], which flows to\n  \
                [[billing]], and\n  [[types]]";
    let b = bundle(&caps(body, "", ""));
    let found = b.conflicts(&[ORDERS], &[]);
    let found: Vec<_> = found.into_iter().map(|c| (c.line, c.text)).collect();
    assert_eq!(
        found,
        [(
            Some(9),
            "and [[ledger]], which flows to [[billing]], and".to_string()
        )]
    );
}

/// Rule W3: the clause of "which" ends at the first comma after the type
/// whether its document is an entry of a list or not. A comma may close the
/// clause or part two targets, the words do not say which, and a wrong
/// report is worse than one that is missed: only what stands before the
/// comma is read.
#[test]
fn a_which_clause_ends_at_the_first_comma_in_a_list_or_not() {
    let first = [(Some("caps/ledger.md".to_string()), BILLING.to_string())];
    for body in [
        "See the [[ledger]], which flows to [[billing]], [[archive]], and [[types]].",
        "- [[related]]: old. The [[ledger]], which flows to [[billing]], [[archive]], and [[types]].",
        "See [[related]] with the [[ledger]], which flows to [[billing]], [[archive]], and [[types]].",
        "See [[related]]. And [[ledger]], which flows to [[billing]], [[archive]], and [[types]].",
        // The document may open a list whose next entries follow its clause.
        "[[ledger]], which flows to [[billing]], [[archive]], and [[types]] are kept.",
        // It may be in a list with something that is no link.
        "The old book, and [[ledger]], which flows to [[billing]], and [[types]].",
        "The old book or the [[ledger]], which flows to [[billing]], [[types]].",
    ] {
        assert_eq!(toward(body, ""), first, "{body}");
        assert_eq!(toward(body, LEDGER_FLOWS), [], "{body}");
    }
}

/// With no link after the type, nothing is stated: the words after it are
/// the object, and what follows is another entry.
#[test]
fn a_which_clause_with_no_link_after_the_type_states_nothing() {
    for body in [
        "- Decisions: [[archive]], and [[ledger]], which flows to the old book, removed in May\n\
         - Explanation: [[billing]], and [[types]]",
        "- Decisions: [[archive]], and [[ledger]], which flows to\n  the old book, removed in \
         May\n- Explanation: [[billing]]",
        "See [[archive]], and [[ledger]], which flows to the old book, [[billing]].",
        "See the [[ledger]], which flows to the old book, kept with [[billing]].",
    ] {
        assert_eq!(which(body, ""), [], "{body}");
    }
}

/// Other clauses in a list of links: a clause in parentheses does not reach
/// past them, and the targets of an entry's own clause are a list of
/// targets.
#[test]
fn a_clause_does_not_take_the_next_entry_of_a_list_around_it() {
    let ledger = || Some("caps/ledger.md".to_string());
    for body in [
        "See [[archive]], [[ledger]] (flows to [[billing]]), and [[types]].",
        "See [[archive]], [[ledger]] (which flows to [[billing]]), and [[types]].",
        "See the old one (flows to [[billing]]), and [[types]].",
    ] {
        assert_eq!(which(body, ""), [], "{body}");
    }
    // A clause in parentheses that starts a sentence is of the page, and
    // ends with them.
    let page = "Old. (Flows to [[billing]]), and [[types]].";
    assert_eq!(toward(page, ""), [(None, BILLING.to_string())]);
    // An entry that says what its document does has a list of targets.
    let entry = "- [[ledger]]: flows to [[billing]], and [[archive]], [[types]]";
    assert_eq!(
        toward(entry, ""),
        [
            (ledger(), "caps/archive.md".to_string()),
            (ledger(), BILLING.to_string()),
            (ledger(), "caps/types.md".to_string())
        ]
    );
}

/// Outside "which", a list of targets is read whole. A link after a comma
/// that words follow may be the subject of a clause of its own, so it is no
/// target, and what a link with a colon after it says is not held to the
/// document that the paragraph opens with.
#[test]
fn a_link_after_a_comma_that_words_follow_is_no_target() {
    let ledger = || Some("caps/ledger.md".to_string());
    for (body, about) in [
        (
            "- [[ledger]]: flows to [[billing]], [[archive]]: bounded by [[types]]",
            ledger(),
        ),
        (
            "- [[ledger]] flows to [[billing]], [[archive]] is bounded by [[types]].",
            ledger(),
        ),
        (
            "- [[ledger]]: flows to [[billing]], [[archive]] holds the rest.",
            ledger(),
        ),
        (
            "Flows to [[billing]], [[archive]] holds what is bounded by [[types]].",
            None,
        ),
        (
            "Flows to [[billing]], and [[archive]] stays, [[types]] too.",
            None,
        ),
    ] {
        assert_eq!(toward(body, ""), [(about, BILLING.to_string())], "{body}");
    }
    // With "is" right after the last link of a clause without a subject,
    // the whole clause may be a sentence about something else, and nothing
    // is read (the three shapes closed after the second review, C).
    for body in [
        "Flows to [[billing]], [[archive]] is bounded by [[types]].",
        "Flows to [[billing]], and [[archive]] is kept, [[types]] too.",
    ] {
        assert_eq!(toward(body, ""), [], "{body}");
    }
    // A list of targets is still read whole, with asides and joiners.
    for body in [
        "Flows to [[billing]], [[archive]], and [[types]].",
        "Flows to [[billing]], [[archive]] (old, slow), or **[[types]]**.",
        "Flows to [[billing]] (new), the [[archive]] and [[types]]; then more words.",
        "(Flows to [[billing]], [[archive]], [[types]])",
    ] {
        assert_eq!(toward(body, "").len(), 3, "{body}");
    }
    // Words after a target before any comma change nothing.
    assert_eq!(
        toward("Flows to [[billing]] in the east, as said.", "").len(),
        1
    );
}

// --- the second review, 2026-12-18 ---------------------------------------------

/// The ledger, which the cases here are about.
const LEDGER: &str = "caps/ledger.md";

/// Finding 1: the marks of a quote, the head of a callout, and a task box
/// before the link that a paragraph opens with are no text.
#[test]
fn quote_marks_and_a_task_box_before_an_opening_link_are_no_text() {
    for body in [
        "> - [[ledger]]: a store. Flows to [[billing]].",
        "- [x] [[ledger]]: done. Flows to [[billing]].",
        "> > - [ ] [[ledger]] flows to [[billing]].",
        "> [!note] [[ledger]]: a store. Flows to [[billing]].",
        "> 1. [X] **[[ledger]]** also flows to [[billing]].",
    ] {
        assert_eq!(
            toward(body, ""),
            [(Some(LEDGER.to_string()), BILLING.to_string())],
            "{body}"
        );
        assert_eq!(toward(body, LEDGER_FLOWS), [], "{body}");
    }
    // The same marks before a clause without a subject, and before the
    // title, are no words either.
    for body in [
        "> - Flows to [[billing]].",
        "- [ ] Flows to [[billing]].",
        "> [!tip] Orders flows to [[billing]].",
    ] {
        assert_eq!(toward(body, ""), [(None, BILLING.to_string())], "{body}");
    }
}

/// Finding 2: an entry of a list that is set in under another, and the text
/// under a heading that is a link, are about the document linked above them.
#[test]
fn a_sub_entry_and_the_text_under_a_linked_heading_are_about_the_document_above() {
    let about = |about: Option<String>, target: &str| (about, target.to_string());
    let types = || Some("caps/types.md".to_string());
    for (body, expected) in [
        (
            "- [[ledger]]: the store.\n  - Flows to [[billing]].",
            vec![about(Some(LEDGER.to_string()), BILLING)],
        ),
        // Through an entry between them that says nothing of its own.
        (
            "- [[ledger]]: the store.\n  - What it does\n    - Flows to [[billing]].",
            vec![about(Some(LEDGER.to_string()), BILLING)],
        ),
        // A paragraph that is set in under the entry is of the entry.
        (
            "- [[ledger]]: the store.\n\n  Flows to [[billing]].",
            vec![about(Some(LEDGER.to_string()), BILLING)],
        ),
        (
            "## [[ledger]]\n\nFlows to [[billing]].\n\n### Notes\n\n- Bounded by [[archive]].\n\n\
             ## Other\n\nSupersedes [[types]].",
            vec![
                about(Some(LEDGER.to_string()), BILLING),
                about(Some(LEDGER.to_string()), "caps/archive.md"),
                about(None, "caps/types.md"),
            ],
        ),
        (
            "# **[Ledger](ledger.md)** #\n\n| Flows to [[billing]] |",
            vec![about(Some(LEDGER.to_string()), BILLING)],
        ),
        // The link above is to no document that may be seen: nothing.
        ("- [[nowhere]]: a store.\n  - Flows to [[billing]].", vec![]),
        ("## [[nowhere]]\n\nFlows to [[billing]].", vec![]),
        (
            "- [site](https://example.test/a): a store.\n  - Flows to [[billing]].",
            vec![],
        ),
        // Its own opening link and its own subject are kept.
        (
            "- [[ledger]]: the store.\n  - [[types]]: flows to [[billing]].",
            vec![about(types(), BILLING)],
        ),
        (
            "## [[ledger]]\n\n- [[types]] flows to [[billing]].\n- Orders flows to [[archive]].",
            vec![about(types(), BILLING), about(None, "caps/archive.md")],
        ),
        (
            "- [[ledger]]: the store.\n  - [[orders]]: flows to [[billing]].",
            vec![about(None, BILLING)],
        ),
        // The next entry of the list, and what follows the list, are not
        // under the entry; a heading that is more than a link names nothing.
        (
            "- [[ledger]]: the store.\n- Flows to [[billing]].",
            vec![about(None, BILLING)],
        ),
        (
            "- [[ledger]]: the store.\n\nFlows to [[billing]].",
            vec![about(None, BILLING)],
        ),
        (
            "## About [[ledger]]\n\nFlows to [[billing]].",
            vec![about(None, BILLING)],
        ),
        (
            "## [[ledger]]\n\n## [[orders]]\n\nFlows to [[billing]].",
            vec![about(None, BILLING)],
        ),
    ] {
        assert_eq!(toward(body, ""), expected, "{body}");
    }
    // A pronoun under the entry may mean its document or the page.
    let b = bundle(&caps(
        "- [[ledger]]: the store.\n  - It flows to [[billing]].",
        "",
        "",
    ));
    let found = b.conflicts(&[ORDERS], &[]);
    assert_eq!(found.len(), 1);
    assert_eq!(b.g.names(&found[0].candidates), [ORDERS, "caps/ledger.md"]);
    let held = "- [[ledger]]: the store.\n  - It flows to [[billing]].";
    assert_eq!(
        bundle(&caps(held, "", LEDGER_FLOWS)).conflicts(&[ORDERS], &[]),
        []
    );
}

/// Finding 3: a paragraph that opens with a label of other words than the
/// name of the page, and a row of a table whose first cell has such words,
/// are about something that is no document.
#[test]
fn a_paragraph_under_a_label_of_other_words_states_nothing_without_a_subject() {
    for body in [
        "- **Gateway**: flows to [[billing]] for payments.",
        "Gateway: flows to [[billing]].",
        "**Gateway:** the door. Flows to [[billing]].",
        "| Gateway | Flows to [[billing]] |",
        "| See [[ledger]] | Flows to [[billing]] |",
        "- Gateway: the door. It flows to [[billing]].",
        "- Gateway:\n  - Flows to [[billing]].",
        "> - [ ] _Gateway_: flows to [[billing]].",
    ] {
        assert_eq!(toward(body, ""), [], "{body}");
    }
    // The name of the page as the label is the page, and so is a label that
    // names the relationship, an empty first cell, and a colon that comes
    // after the first clause.
    for body in [
        "Orders: flows to [[billing]].",
        "- **Orders**: the desk. Flows to [[billing]].",
        "| Orders | Flows to [[billing]] |",
        "**Flows to:** [[billing]].",
        "| Flows to [[billing]] | nightly |",
        "|  | Flows to [[billing]] |",
        "Flows to [[billing]]. Note: nightly.",
        "- Gateway: the door. Orders flows to [[billing]].",
    ] {
        assert_eq!(toward(body, ""), [(None, BILLING.to_string())], "{body}");
    }
}

/// Finding 4: a clause without a subject states a relationship only in the
/// words of the type itself. With a subject, every form is read.
#[test]
fn a_clause_without_a_subject_states_only_the_form_of_the_type() {
    for body in [
        "1. Flow to [[billing]] to take the payment.",
        "Flowing to [[billing]] took a year.",
        "Flowed to [[billing]].",
        "Supersede [[billing]] when ready.",
        "Is superseding [[billing]].",
        "- [[ledger]]: the book. Flow to [[billing]] to pay.",
        "**Flowing to:** [[billing]].",
    ] {
        assert_eq!(toward(body, ""), [], "{body}");
    }
    for body in [
        "Flows to [[billing]].",
        "Also flows-to the [[billing]].",
        "Orders superseded [[billing]].",
        "It is flowing to [[billing]].",
        "This desk flow to [[billing]].",
    ] {
        assert_eq!(toward(body, ""), [(None, BILLING.to_string())], "{body}");
    }
    for body in [
        "[[ledger]] flowed to [[billing]].",
        "See [[ledger]], which superseded [[billing]].",
        "- [[ledger]]: the book. Flows to [[billing]].",
    ] {
        assert_eq!(
            toward(body, ""),
            [(Some(LEDGER.to_string()), BILLING.to_string())],
            "{body}"
        );
    }
}

/// Finding 5: links after a comma that "and" or "or" join are one run, and
/// words after the run make all of it the subject of what follows.
#[test]
fn a_run_of_links_after_a_comma_that_words_follow_is_no_target() {
    for body in [
        "- [[ledger]]: flows to [[billing]], [[archive]] and [[types]] hold the rest.",
        "- [[ledger]]: flows to [[billing]], [[archive]] or the [[types]] hold the rest.",
        "- [[ledger]]: flows to [[billing]], and [[archive]] and [[types]] (both old) stay.",
    ] {
        assert_eq!(
            toward(body, ""),
            [(Some(LEDGER.to_string()), BILLING.to_string())],
            "{body}"
        );
    }
    // A verb such as "are" right after the last link makes the whole clause
    // a sentence about something else (shape C, below): nothing is read.
    let kept =
        "- [[ledger]]: flows to [[billing]], and [[archive]] and [[types]] (both old) are kept.";
    assert_eq!(toward(kept, ""), []);
    for body in [
        "- [[ledger]]: flows to [[billing]], [[archive]] and [[types]].",
        "- [[ledger]]: flows to [[billing]], [[archive]] or [[types]], as said before.",
    ] {
        assert_eq!(toward(body, "").len(), 3, "{body}");
    }
}

/// Finding 6: the address of a Markdown link ends where its destination
/// does, and a bare address ends at a pipe and at a tilde.
#[test]
fn the_address_of_a_link_ends_where_its_destination_ends() {
    let cited = "citations:\n  - url: https://example.test/a\n";
    for body in [
        "|[site](https://example.test/a)|",
        "| x |[site](https://example.test/a)|[[y]]|",
        "[a](https://example.test/a){:target=\"_blank\"}",
        "[a](https://example.test/a)\\\nnext line",
        "[a](https://example.test/a)-and on",
        "[a](https://example.test/a \"The title\")",
        "[a](<https://example.test/a>)",
        "~~https://example.test/a~~",
        "|https://example.test/a|",
    ] {
        assert_eq!(mismatches(cited, body), [], "{body}");
    }
    assert_eq!(
        mismatches(
            CITED,
            "[a](https://example.test/a)/[b](https://example.test/b)"
        ),
        []
    );
}

/// Finding 7: two addresses are the same when they differ in the case of
/// the scheme and the host and in the section after "#". The path is
/// compared as it is, and the conflict has the address as it is cited.
#[test]
fn addresses_are_compared_without_host_case_and_section() {
    let cites = |url: &str| format!("citations:\n  - url: {url}\n");
    for (cited, linked) in [
        ("https://GitHub.com/org/repo", "https://github.com/org/repo"),
        ("https://github.com/org/repo", "HTTPS://GITHUB.COM/org/repo"),
        (
            "https://example.test/page",
            "https://example.test/page#part",
        ),
        (
            "\"https://example.test/page#part\"",
            "https://example.test/page",
        ),
        (
            "\"https://example.test/page/#a\"",
            "[p](https://Example.test/page#b)",
        ),
    ] {
        let body = format!("See {linked} here.");
        assert_eq!(mismatches(&cites(cited), &body), [], "{cited} {linked}");
    }
    assert_eq!(
        mismatches(
            &cites("https://example.test/Page"),
            "See https://example.test/page."
        ),
        [
            (CitationNotLinked, "https://example.test/Page".to_string()),
            (CitationNotListed, "https://example.test/page".to_string()),
        ]
    );
    assert_eq!(
        mismatches(&cites("\"https://GitHub.com/org/repo#top\""), "Nothing."),
        [(
            CitationNotLinked,
            "https://GitHub.com/org/repo#top".to_string()
        )]
    );
    // One address in two spellings is cited once.
    let twice = "citations:\n  - url: https://GitHub.com/org/repo\n  \
                 - url: \"https://github.com/org/repo#top\"\n";
    assert_eq!(
        mismatches(twice, "Nothing."),
        [(CitationNotLinked, "https://GitHub.com/org/repo".to_string())]
    );
}

/// Finding 8: a type is the most general one by its words: "relates to" in
/// any form, with a namespace or without.
#[test]
fn the_general_type_is_known_by_its_words() {
    let states = |general: &str, orders: &'static str, body: &'static str| {
        let extra =
            format!("relationships:\n  - {{type: \"{general}\", target: /caps/archive.md}}\n");
        let mut list = caps(body, orders, "").to_vec();
        list.push(("caps/general.md", "# General\n", &extra));
        let b = bundle(&list);
        b.conflicts(&[ORDERS], &[]).len()
    };
    let bounded = "relationships:\n  - {type: bounded-by, target: /caps/billing.md}\n";
    // Without a subject, each in its own form; with one, in any.
    for (general, own) in [
        ("related-to", "Related to [[billing]]."),
        ("farm:relates-to", "Relates to [[billing]]."),
        ("RelatedTo", "Is related to [[billing]]."),
        ("relates-to", "Relates to [[billing]]."),
        ("farm:relating_to", "Relating to [[billing]]."),
    ] {
        for body in [own, "Orders is related to [[billing]]."] {
            assert_eq!(states(general, bounded, body), 0, "{general} {body}");
            assert_eq!(states(general, "", body), 1, "{general} {body}");
        }
    }
}

/// Finding 9: "this will" is no "this" with a noun: a sentence of what may
/// or will be states nothing.
#[test]
fn a_modal_after_this_or_it_states_nothing() {
    for body in [
        "This will supersede [[billing]] when ratified.",
        "This would flow to [[billing]].",
        "This should flow to [[billing]].",
        "This shall flow to [[billing]].",
        "This may flow to [[billing]].",
        "This might flow to [[billing]].",
        "This could flow to [[billing]].",
        "This can flow to [[billing]].",
        "This must flow to [[billing]].",
        "This cannot flow to [[billing]].",
        "This won't flow to [[billing]].",
        "This will not flow to [[billing]].",
        "This pattern will supersede [[billing]].",
        "It will supersede [[billing]].",
        "It should flow to [[billing]].",
        "It may now flow to [[billing]].",
        "Orders will supersede [[billing]].",
        "[[ledger]] will flow to [[billing]].",
    ] {
        assert_eq!(which(body, ""), [], "{body}");
    }
    assert_eq!(
        stated("This canister flows to [[billing]]."),
        Some("flows-to".to_string())
    );
    assert_eq!(stated("This will flows to [[billing]]."), None);
}

// --- three shapes closed after the second review, 2026-12-18 ---------------------

/// Shape A: a clause that opens with a label states what the label says,
/// wherever in the paragraph it stands. A label of other words than the
/// name of the page is about something that is no document.
#[test]
fn a_label_in_the_middle_of_a_paragraph_is_read_as_one_that_opens_it() {
    for body in [
        "The door is old. Gateway: flows to [[billing]].",
        "The door is old. **Gateway:** flows to [[billing]].",
        "The door is old. Gateway: it flows to [[billing]].",
        "- [[ledger]]: the store, Gateway: flows to [[billing]].",
        "| Orders | Gateway: flows to [[billing]] |",
        "The door is old. [[nowhere]]: flows to [[billing]].",
        "The door is old. See [[ledger]]: flows to [[billing]].",
    ] {
        assert_eq!(toward(body, ""), [], "{body}");
    }
    // A label that is a link to a document is held to that document.
    for body in [
        "The door is old. [[ledger]]: flows to [[billing]].",
        "The door is old. **[Ledger](ledger.md)**: also flows to [[billing]].",
        "| Orders | [[ledger]]: flows to [[billing]] |",
    ] {
        assert_eq!(
            toward(body, ""),
            [(Some(LEDGER.to_string()), BILLING.to_string())],
            "{body}"
        );
        assert_eq!(toward(body, LEDGER_FLOWS), [], "{body}");
    }
    // The name of the page as the label, a link to the page, and a subject
    // after the label are the page.
    for body in [
        "The door is old. Orders: flows to [[billing]].",
        "The door is old. **Orders:** flows to [[billing]].",
        "**Orders:** flows to [[billing]].",
        "The door is old. [[orders]]: flows to [[billing]].",
        "The door is old. Gateway: Orders flows to [[billing]].",
    ] {
        assert_eq!(toward(body, ""), [(None, BILLING.to_string())], "{body}");
    }
}

/// Shape B: links after a comma that commas, "and", or "or" join are one
/// run, and words after the run make none of it a target.
#[test]
fn a_run_of_links_that_commas_join_and_words_follow_is_no_target() {
    for body in [
        "- [[ledger]]: flows to [[billing]], [[archive]], [[types]] hold the rest.",
        "- [[ledger]]: flows to [[billing]], [[archive]], and [[types]] hold the rest.",
        "- [[ledger]]: flows to [[billing]], [[archive]] (old), or [[types]] hold the rest.",
    ] {
        assert_eq!(
            toward(body, ""),
            [(Some(LEDGER.to_string()), BILLING.to_string())],
            "{body}"
        );
    }
    // A run that ends the clause is a list of targets.
    for body in [
        "- [[ledger]]: flows to [[billing]], [[archive]], and [[types]].",
        "- [[ledger]]: flows to [[billing]], [[archive]], [[types]]; the rest is old.",
        "- [[ledger]]: flows to [[billing]], [[archive]], or [[types]], as said before.",
    ] {
        assert_eq!(toward(body, "").len(), 3, "{body}");
    }
}

/// Shape C: when a finite verb comes right after the target of a clause
/// without a subject, the words of the type were the subject of that verb.
#[test]
fn a_verb_right_after_the_target_of_a_clause_without_a_subject_states_nothing() {
    for body in [
        "Flows to [[billing]] are common.",
        "Flows to **[[billing]]** is fine.",
        "Flows to [[billing]] and [[archive]] aren't rare.",
        "Flows to [[billing]], [[archive]] were old.",
        "Flows to [[billing]] (the new one) can't be seen.",
        "Flows to [[billing]] cannot be seen.",
        "Flows to [[billing]] will be kept.",
        "- [[ledger]]: the book. Flows to [[billing]] have grown.",
    ] {
        assert_eq!(toward(body, ""), [], "{body}");
    }
    for body in [
        "Flows to [[billing]] for payments.",
        "Flows to [[billing]], which is old.",
        "Flows to [[billing]] (it is old).",
        "Flows to [[billing]] and is kept.",
        "Flows to [[billing]] issues aside.",
        // With a subject the rule is not asked.
        "Orders flows to [[billing]] is what they say.",
    ] {
        assert_eq!(toward(body, ""), [(None, BILLING.to_string())], "{body}");
    }
}
