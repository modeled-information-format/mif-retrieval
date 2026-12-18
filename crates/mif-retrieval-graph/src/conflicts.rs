//! Where a document's text disagrees with what it declares, cites, or links
//! (design, "Where the documents disagree with themselves"): ports of the
//! plugin's `ClaimChecker.concept`, `citationMismatches`, and
//! `statedRelationship`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use mif_retrieval_core::{Citation, DocId, Principal, Section, cmp_utf16, kebab};
use mif_retrieval_store::{Cited, Index};
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::GraphError;
use crate::claims::prose_lines;
use crate::dependents::{Linked, Links, Texts};
use crate::graph::{Graph, Page};
use crate::pattern::Pattern;
use crate::standing::Standing;
use crate::stated::{Dates, Evidence, Stating, check};

/// The most conflicts in an answer.
pub const MAX_CONFLICTS: usize = 100;

/// The most documents in one conflict of a citation.
///
/// A web address that more documents share is in several conflicts, one
/// after the other, so that an answer of [`MAX_CONFLICTS`] has an end and
/// nothing is left out.
pub const MAX_CONFLICT_DOCS: usize = 50;

/// The most general relationship type: a text that states it is borne out
/// by any relationship that is declared.
const GENERAL: &str = "relates-to";

/// The kinds that are found only when they are asked for by name, as the
/// plugin shows them only on request: most of what they find is the
/// author's own figures.
const ON_REQUEST: [ConflictKind; 3] = [
    ConflictKind::Figure,
    ConflictKind::Date,
    ConflictKind::Unverifiable,
];

/// What stands for a link in a line whose clauses are read. It is as long as
/// one byte, so that every place in the line stays where it was.
const LINK: char = '\u{1}';

/// How a document's text disagrees with the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConflictKind {
    /// A line states a figure that no document it links states.
    Figure,
    /// A line states a date that no document it links states.
    Date,
    /// Such a line, which names an outside source that the document gives a
    /// web address for: it cannot be checked here.
    Unverifiable,
    /// A web address in the citations that the text links nowhere.
    CitationNotLinked,
    /// A web address that the text links and the citations lack.
    CitationNotListed,
    /// The text states a relationship to a document, and the document that
    /// the statement is about declares none to it.
    RelationshipNotDeclared,
    /// The text states a relationship of another type than those that the
    /// document the statement is about declares to the same document.
    RelationshipDiffers,
}

/// An outside source that a line names by its tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outside {
    /// The tag, such as "S3".
    pub tag: String,
    /// The web address that the document gives for it.
    pub url: String,
}

/// A conflict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    /// How the text disagrees.
    pub kind: ConflictKind,
    /// The document where the line is; none for a citation, which has `docs`.
    pub id: Option<DocId>,
    /// For a citation: the documents that the web address is a conflict of,
    /// by path, at most [`MAX_CONFLICT_DOCS`].
    pub docs: Vec<DocId>,
    /// The line's number in the document's file, from 1; none for a citation.
    pub line: Option<usize>,
    /// The line, whole, or the web address.
    pub text: String,
    /// The figures and dates that no linked document states.
    pub missing: Vec<String>,
    /// The documents that the line links.
    pub sources: Vec<DocId>,
    /// The outside sources that the line rests on.
    pub outside: Vec<Outside>,
    /// The relationship type that the text states.
    pub edge_type: Option<String>,
    /// The document that the statement is about, when it is not the one
    /// where the line is: the document that the line opens with a link to.
    pub about: Option<DocId>,
    /// The documents that the statement may be about, when its subject is a
    /// pronoun that may mean either: the one where the line is, then the
    /// last one that the line links before the pronoun. None declares the
    /// stated type.
    pub candidates: Vec<DocId>,
    /// The types that the document the statement is about, or those it may
    /// be about, declare to the target.
    pub declared: Vec<String>,
    /// The document that the stated relationship is to.
    pub target: Option<DocId>,
}

/// Which conflicts to find.
#[derive(Debug, Clone)]
pub struct ConflictQuery {
    /// Only in these documents; in all when none.
    pub ids: Option<Vec<DocId>>,
    /// The kinds. When empty, those of citations and of relationships:
    /// `Figure`, `Date`, and `Unverifiable` are found only when named.
    pub kinds: Vec<ConflictKind>,
    /// Read documents that do not hold at the instant too.
    pub include_expired: bool,
    /// The part of the list.
    pub page: Page,
}

/// The conflicts, and how much was read to find them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflicts {
    /// How many conflicts there are, on this page and the others.
    pub total: usize,
    /// How many there are of each kind.
    pub kinds: BTreeMap<ConflictKind, usize>,
    /// How many were found of each kind that was not asked for.
    pub left_out: BTreeMap<ConflictKind, usize>,
    /// How many documents were read.
    pub documents: usize,
    /// How many of their lines link a document, and so were checked.
    pub lines: usize,
    /// The conflicts of this page: those of lines by the path of their
    /// document, then by line, then by kind; then those of citations by kind,
    /// then by web address.
    pub conflicts: Vec<Conflict>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

/// What every document that a principal may see states beside its text: its
/// summary and its citations.
#[derive(Debug, Clone, Default)]
pub struct Beside(HashMap<DocId, (Option<String>, Vec<Citation>)>);

impl Beside {
    /// Loads what `who` may see.
    pub fn load(index: &Index, who: &Principal) -> Result<Self, GraphError> {
        Ok(Self::new(index.cited(who)?))
    }

    /// The summary and the citations of each document.
    pub fn new(cited: Vec<Cited>) -> Self {
        let cited = cited.into_iter();
        Self(
            cited
                .map(|doc| (doc.id, (doc.summary, doc.citations)))
                .collect(),
        )
    }

    fn summary(&self, id: &DocId) -> Option<&str> {
        self.0.get(id).and_then(|(summary, _)| summary.as_deref())
    }

    fn citations(&self, id: &DocId) -> &[Citation] {
        self.0.get(id).map_or(&[], |(_, citations)| citations)
    }
}

static URL: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r#"https?://[^\s<>\]"'`]+"#));
static WEB: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?i)^https?://"));
static FENCE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^\s*(?:```|~~~)"));
static INLINE_CODE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"`[^`\n]*`"));
static COMMENT: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?s)%%.*?%%"));
static HEADING: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^(#{1,6})\s+(.*)$"));
static HEADING_NAME: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^#{1,6}\s+(.*?)\s*$"));
static ISO_DATE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^\d{4}-\d{2}-\d{2}$"));
/// A source tag: capitals and digits, joined by hyphens, with a digit last
/// ("S3", "C-S1", "P-S23").
static TAG: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"\b[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*\d\b"));
/// A list entry that defines a tag: it starts with it ("3. S3. Pricing",
/// "- [S3] Pricing").
static TAG_ENTRY: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?\[?([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*\d)\]?[.:)]?\s")
});
static IN_PARENTHESES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\(([^()]*)\)"));
static NEGATION: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)\b(?:not|no|never|neither|nor|without|cannot)\b|n't\b"));
/// Where a clause ends. A cell of a table is a clause of its own.
static CLAUSE_END: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(r";|\.(?:\s|$)|\?|!|\||, (?:while|but|so|which|and the|and this)\b|\bbut\b")
});
static LABEL: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r":\s"));
static LEAD_MARKS: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"[*_>#()]|^\s*(?:[-+]|\d+[.)])\s"));
static SPACES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\s+"));
/// What may stand between the name of a relationship and the link it is
/// about.
static OBJECT_GAP: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)^[\s,:*_]*(?:(?:and|or|the|a|an|its|both)\b[\s,:*_]*)*$"));
static ASIDE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\([^)]*\)"));
static ANY_LINK: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"!?\[\[[^\]]*\]\]|!?\[[^\]]*\]\([^)]*\)"));
/// What may stand between the subject and the name of a relationship.
const AUXILIARY: &str = r"(?:(?:is|are|was|were|has|have|been|also|now|still|currently)\s+)*";
/// A pronoun as the subject of a clause: "it", or "this rule".
static PRONOUN: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(&format!(
        r"^(?:it|this\s+[\p{{L}}\p{{N}}-]+)\s+{AUXILIARY}$"
    ))
});
static AUXILIARIES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(&format!(r"^{AUXILIARY}$")));
/// What may stand before the link that a line opens with: the marker of a
/// list entry, the pipe that opens a cell of a table, and emphasis.
static OPENING: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"^\s*\|?\s*(?:(?:[-*+]|\d+[.)])\s+)?[*_\s]*$"));

/// `url` without what the sentence around it added: closing punctuation, and
/// a ")" that no "(" in it opens.
fn trim_url(mut url: &str) -> &str {
    loop {
        let cut = url.trim_end_matches(['/', '.', ',', ';', ':', '!', '?', '*', '_']);
        let unopened = cut.matches(')').count() > cut.matches('(').count();
        let next = cut.strip_suffix(')').filter(|_| unopened).unwrap_or(cut);
        if next == url {
            return url;
        }
        url = next;
    }
}

/// The web addresses that the text of `lines` links, each once, in their
/// order. Code, fenced or inline, and comments are not the text.
fn text_urls<'t>(lines: impl IntoIterator<Item = &'t str>) -> Vec<String> {
    let mut fenced = false;
    let kept = lines.into_iter().filter(|line| {
        let mark = FENCE.is_match(line);
        fenced ^= mark;
        !mark && !fenced
    });
    let text = kept.collect::<Vec<_>>().join("\n");
    let text = INLINE_CODE.replace(&text, " ");
    let text = COMMENT.replace(&text, " ");
    let mut urls: Vec<String> = Vec::new();
    for found in URL.all(&text) {
        let url = trim_url(&found[0]);
        if !urls.iter().any(|known| known == url) {
            urls.push(url.to_string());
        }
    }
    urls
}

/// The web addresses among `citations`. A DOI or a shelf mark is none.
fn web_addresses(citations: &[Citation]) -> Vec<String> {
    let mut cited: Vec<String> = Vec::new();
    for citation in citations.iter().filter(|c| WEB.is_match(&c.url)) {
        let url = trim_url(&citation.url);
        if !cited.iter().any(|known| known == url) {
            cited.push(url.to_string());
        }
    }
    cited
}

/// The tags that `text` names in parentheses: "(S3, S13)", "(console C-S1)".
fn tags_in(text: &str) -> Vec<String> {
    let inside = IN_PARENTHESES.all(text);
    let inside = inside.filter_map(|found| found.get(1).map(|inside| inside.as_str()));
    let tags = inside.flat_map(|inside| TAG.all(inside).map(|tag| tag[0].to_string()));
    tags.collect()
}

/// The outside sources that a document defines by tag: each entry among its
/// `lines` that starts with a tag and gives a web address. When the document
/// lists citations, the address must be one of `cited`.
fn outside_sources(lines: &[(usize, &str)], cited: &[String]) -> HashMap<String, String> {
    let mut defined = HashMap::new();
    for &(_, text) in lines {
        let entry = TAG_ENTRY.all(text).next();
        let Some(tag) = entry.and_then(|entry| entry.get(1).map(|tag| tag.as_str())) else {
            continue;
        };
        if defined.contains_key(tag) {
            continue;
        }
        let mut urls = text_urls([text]).into_iter();
        let url = urls.find(|url| cited.is_empty() || cited.contains(url));
        if let Some(url) = url {
            defined.insert(tag.to_string(), url);
        }
    }
    defined
}

/// The tags that the headings over each line name: a heading names a source
/// for its section and for the sections under it.
fn heading_tags(lines: &[(usize, &str)]) -> HashMap<usize, Vec<String>> {
    let mut headed = HashMap::new();
    let mut open: Vec<(usize, Vec<String>)> = Vec::new();
    let mut fenced = false;
    for &(number, text) in lines {
        fenced ^= FENCE.is_match(text);
        let heading = HEADING.all(text).next().filter(|_| !fenced);
        if let Some(heading) = heading {
            let level = heading[1].len();
            while open.last().is_some_and(|(over, _)| *over >= level) {
                open.pop();
            }
            open.push((level, tags_in(&heading[2])));
            continue;
        }
        let tags: Vec<String> = open.iter().flat_map(|(_, tags)| tags.clone()).collect();
        if !tags.is_empty() {
            headed.insert(number, tags);
        }
    }
    headed
}

/// The name of a relationship type as a sentence has it: "flows-to" is
/// "flows to", "flowing to", and "flow to". None for a name that is not of
/// letters.
fn phrase(name: &str) -> Option<Pattern> {
    let local = name.split_once(':').map_or(name, |(_, local)| local);
    let local = local.to_lowercase();
    let words = local.split(|c: char| c == '-' || c == '_' || c.is_whitespace());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    let (verb, rest) = words.split_first()?;
    if !words.concat().bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    // The shortest start of three letters or more that an ending follows.
    let ended = (3..verb.len()).find(|&cut| ["ing", "ed", "es", "s"].contains(&&verb[cut..]));
    let stem = ended.map_or(*verb, |cut| &verb[..cut]);
    let head = stem.strip_suffix('e').map_or_else(
        || format!("{stem}(?:e|s|es|ed|ing)?"),
        |stem| format!("{stem}(?:e|es|ed|ing)"),
    );
    let mut parts = vec![head];
    parts.extend(rest.iter().map(ToString::to_string));
    // A name before "by" is the passive, which states the reverse.
    let passive = rest.last() == Some(&"by");
    let after = if passive { "" } else { r"(?!\s+by\b)" };
    let source = format!(r"(?i)\b{}\b{after}", parts.join(r"[\s-]+"));
    Some(Pattern::new(&source))
}

/// The title of the document as the subject of a clause; none without a
/// title.
fn titled(title: Option<&str>) -> Option<Pattern> {
    let words = title.unwrap_or_default().to_lowercase();
    let words: Vec<String> = words
        .split_whitespace()
        .map(fancy_regex::escape)
        .map(Into::into)
        .collect();
    let title = (!words.is_empty()).then(|| words.join(r"\s+"))?;
    Some(Pattern::new(&format!(r"^(?:{title})\s+{AUXILIARY}$")))
}

/// Whose relationship a clause states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum By {
    /// The document where the line is.
    Page,
    /// Another document: the one that the line opens with a link to.
    Named(NodeIndex),
    /// The document where the line is or this other one, the last that the
    /// line links before a pronoun: the pronoun may mean either.
    Either(NodeIndex),
}

/// A line of prose that links a document.
struct Line<'t> {
    number: usize,
    text: &'t str,
    links: Vec<Linked>,
}

/// Such a line, as its clauses are read.
struct Clauses<'l, 't> {
    of: &'l Line<'t>,
    /// The line with every link taken out, each place where it was.
    plain: String,
    /// Where each clause ends: the first byte of what ends it, and the byte
    /// after.
    ends: Vec<(usize, usize)>,
    /// The link that the line opens with: the line is about that document.
    opener: Option<Linked>,
}

/// Puts [`LINK`] in place of each byte of `plain` from `at` to `end`.
fn blank(plain: &mut String, at: usize, end: usize) {
    if at <= end && plain.is_char_boundary(at) && plain.is_char_boundary(end) {
        plain.replace_range(at..end, &LINK.to_string().repeat(end - at));
    }
}

impl<'l, 't> Clauses<'l, 't> {
    fn new(of: &'l Line<'t>) -> Self {
        let mut plain = of.text.to_string();
        // Punctuation in a link is of the link, not of the sentence.
        for link in &of.links {
            blank(&mut plain, link.at, link.end);
        }
        let others = ANY_LINK.all(&plain).filter_map(|found| found.get(0));
        let others: Vec<(usize, usize)> = others.map(|all| (all.start(), all.end())).collect();
        for (at, end) in others {
            blank(&mut plain, at, end);
        }
        let ends = CLAUSE_END.all(&plain).filter_map(|found| found.get(0));
        let ends = ends.map(|all| (all.start(), all.end())).collect();
        let first = of.links.iter().min_by_key(|link| link.at).copied();
        let opener = first.filter(|link| {
            let before = of.text.get(..link.at);
            before.is_some_and(|before| OPENING.is_match(before))
        });
        Self {
            of,
            plain,
            ends,
            opener,
        }
    }

    /// Whose relationship toward the document at `target` the line states
    /// with the type that `name` matches, when it states one: the name starts
    /// a clause, or follows only its subject, is not denied or asked, and a
    /// link to the target follows in the clause with only other links and
    /// joining words between.
    ///
    /// The subject is the document where the line is: its title, as `titled`
    /// has it, or no subject at all. A pronoun ("it", "this rule") is the
    /// page or the last document that the line links before it, which of
    /// them cannot be told, and the page when it links none before. In a line that opens with a link to another
    /// document, a name without a subject is of that document, also where
    /// the link itself is all that stands before the name.
    fn states(&self, name: &Pattern, titled: Option<&Pattern>, target: NodeIndex) -> Option<By> {
        let plain = self.plain.as_str();
        let part = |from: usize, to: usize| plain.get(from..to).unwrap_or_default();
        let found = name.all(plain).filter_map(|found| found.get(0));
        let mut found = found.map(|all| (all.start(), all.end()));
        found.find_map(|(start, end)| {
            let before = self.ends.iter().filter(|e| e.1 <= start);
            let before = before.map(|e| e.1).max().unwrap_or(0);
            // A label ("Flows to: ...") names the relationship for what
            // follows it; any other colon starts a new clause.
            let labels = LABEL.all(part(0, start)).filter_map(|label| label.get(0));
            let from = labels.map(|label| label.end()).fold(before, usize::max);
            let after = self.ends.iter().filter(|e| e.0 >= end);
            let to = after.map(|e| e.0).min().unwrap_or(plain.len());
            // A denial before a colon still governs what follows it, and a
            // question states nothing.
            let asked = plain.as_bytes().get(to) == Some(&b'?');
            if asked || NEGATION.is_match(part(before, start)) {
                return None;
            }
            let by = self.subject(part(from, start), from, start, titled)?;
            let links = self.of.links.iter();
            let mut objects = links.filter(|l| l.node == target && l.at >= end && l.at < to);
            let stated = objects.any(|link| {
                let gap = part(end, link.at).replace(LINK, " ");
                OBJECT_GAP.is_match(&ASIDE.replace(&gap, " "))
            });
            stated.then_some(by)
        })
    }

    /// Whose relationship a name states that follows `lead` in its clause,
    /// which is the bytes `from` to `start` of the line.
    fn subject(
        &self,
        lead: &str,
        from: usize,
        start: usize,
        titled: Option<&Pattern>,
    ) -> Option<By> {
        let read = |text: &str| {
            let text = LEAD_MARKS.replace(text, " ");
            SPACES.replace(&text, " ").trim_start().to_lowercase()
        };
        let words = read(lead);
        if titled.is_some_and(|titled| titled.is_match(&words)) {
            return Some(By::Page);
        }
        if PRONOUN.is_match(&words) {
            // It may mean the nearest document that the line links before
            // it. A link to a document that may not be seen is none of the
            // links.
            let before = self.of.links.iter().filter(|link| link.end <= start);
            let nearest = before.max_by_key(|link| link.end);
            return Some(nearest.map_or(By::Page, |link| By::Either(link.node)));
        }
        if AUXILIARIES.is_match(&words) {
            return Some(self.opener.map_or(By::Page, |link| By::Named(link.node)));
        }
        let opener = self.opener?;
        // The link is all of the lead: "[[ledger]] flows to".
        let plain = self.plain.as_str();
        let ahead = plain.get(from..opener.at).filter(|_| opener.end <= start)?;
        let behind = plain.get(opener.end..start)?;
        let only = read(ahead).is_empty() && AUXILIARIES.is_match(&read(behind));
        only.then_some(By::Named(opener.node))
    }
}

/// For whose relationship each statement is, and each target: the types
/// that are stated, each with its first line.
type Stated<'l, 't> = BTreeMap<(By, NodeIndex), Vec<(&'l String, &'l Line<'t>)>>;

/// A conflict with what it is ordered by.
struct Found {
    conflict: Conflict,
    node: NodeIndex,
    /// The other document that it is about, or may be about.
    other: Option<NodeIndex>,
    target: Option<NodeIndex>,
}

/// What was read in one document.
struct Read {
    /// How many of its lines link a document.
    lines: usize,
    /// The conflicts of its lines.
    found: Vec<Found>,
    /// The web addresses that its citations and its text do not share.
    addresses: Vec<(ConflictKind, String)>,
}

/// Reads documents for their conflicts.
struct Reader<'a> {
    graph: &'a Graph,
    links: Links<'a>,
    sections: HashMap<NodeIndex, &'a [Section]>,
    beside: &'a Beside,
    /// What each linked document states, made when first asked for.
    evidence: HashMap<NodeIndex, Evidence>,
    /// The relationship types that the graph knows, each with how a sentence
    /// has it.
    types: Vec<(String, Pattern)>,
}

impl<'a> Reader<'a> {
    fn new(graph: &'a Graph, texts: &'a Texts, beside: &'a Beside) -> Self {
        let sections = texts.docs().iter();
        let sections =
            sections.filter_map(|(id, sections)| Some((graph.node(id).ok()?, sections.as_slice())));
        let types: BTreeSet<String> = graph.types().into_iter().map(kebab).collect();
        let types = types.into_iter();
        Self {
            graph,
            links: Links::new(graph),
            sections: sections.collect(),
            beside,
            evidence: HashMap::new(),
            types: types
                .filter_map(|name| Some((phrase(&name)?, name)))
                .map(|(pattern, name)| (name, pattern))
                .collect(),
        }
    }

    /// What the document at `node` states, to hold a line that links it to.
    fn stating(&mut self, node: NodeIndex) {
        let Some(doc) = self.graph.at_node(node) else {
            return;
        };
        let (sections, beside) = (&self.sections, self.beside);
        self.evidence.entry(node).or_insert_with(|| {
            Evidence::of(&Stating {
                source: &doc.source,
                title: doc.title.as_deref(),
                summary: beside.summary(&doc.id),
                dates: Dates {
                    created: doc.created,
                    modified: doc.modified,
                    valid_from: doc.valid_from,
                    valid_until: doc.valid_until,
                    recorded_at: doc.recorded_at,
                },
                citations: beside.citations(&doc.id),
                sections: sections.get(&node).copied().unwrap_or_default(),
            })
        });
    }

    /// The conflicts in the document at `node`, of every kind.
    fn read(&mut self, node: NodeIndex) -> Read {
        let Some(doc) = self.graph.at_node(node) else {
            return Read {
                lines: 0,
                found: Vec::new(),
                addresses: Vec::new(),
            };
        };
        let sections = self.sections.get(&node).copied().unwrap_or_default();
        let numbered = sections.iter();
        let numbered = numbered.flat_map(|s| (s.start_line..).zip(s.text.split('\n')));
        let numbered: Vec<(usize, &str)> = numbered.collect();
        let prose = prose_lines(numbered.iter().copied()).into_iter();
        let linking = prose.filter(|line| line.text.contains('['));
        let linking = linking.map(|line| Line {
            number: line.line,
            text: line.text,
            links: self.links.links(line.text, node),
        });
        let linking: Vec<Line<'_>> = linking.filter(|line| !line.links.is_empty()).collect();
        let cited = web_addresses(self.beside.citations(&doc.id));
        let mut found = self.unstated(&doc.id, &numbered, &linking, &cited);
        found.extend(self.undeclared(node, &linking));
        let node_of = |id: &Option<DocId>| id.as_ref().and_then(|id| self.graph.node(id).ok());
        let found = found.into_iter().map(|conflict| Found {
            other: node_of(&conflict.about).or_else(|| {
                let named = conflict.candidates.get(1);
                named.and_then(|id| self.graph.node(id).ok())
            }),
            target: node_of(&conflict.target),
            conflict,
            node,
        });
        Read {
            lines: linking.len(),
            found: found.collect(),
            addresses: mismatched(&numbered, &cited),
        }
    }

    /// The lines that state a figure or a date that no document they link
    /// states.
    fn unstated(
        &mut self,
        id: &DocId,
        numbered: &[(usize, &str)],
        linking: &[Line<'_>],
        cited: &[String],
    ) -> Vec<Conflict> {
        let mut defined: Option<HashMap<String, String>> = None;
        let mut headed: Option<HashMap<usize, Vec<String>>> = None;
        let mut found = Vec::new();
        for line in linking {
            let mut seen = HashSet::new();
            let sources = line.links.iter().map(|link| link.node);
            let sources: Vec<NodeIndex> = sources.filter(|&node| seen.insert(node)).collect();
            for &source in &sources {
                self.stating(source);
            }
            let evidence = sources.iter().filter_map(|node| self.evidence.get(node));
            let evidence: Vec<&Evidence> = evidence.collect();
            // The same rule as for a sentence of a draft answer.
            let missing = check(line.text, &evidence).missing;
            let (mut dates, mut figures): (Vec<String>, Vec<String>) =
                missing.into_iter().partition(|m| ISO_DATE.is_match(m));
            if dates.is_empty() && figures.is_empty() {
                continue;
            }
            dates.sort_by(|a, b| cmp_utf16(a, b));
            figures.sort_by(|a, b| cmp_utf16(a, b));
            let defined = defined.get_or_insert_with(|| outside_sources(numbered, cited));
            let headed = headed.get_or_insert_with(|| heading_tags(numbered));
            let mut tags = tags_in(line.text);
            tags.extend(headed.get(&line.number).into_iter().flatten().cloned());
            let mut named = HashSet::new();
            let tags = tags.into_iter().filter(|tag| named.insert(tag.clone()));
            let outside = tags.filter_map(|tag| {
                let url = defined.get(&tag)?.clone();
                Some(Outside { tag, url })
            });
            let outside: Vec<Outside> = outside.collect();
            let conflict = |kind, missing: Vec<String>, outside| Conflict {
                kind,
                id: Some(id.clone()),
                docs: Vec::new(),
                line: Some(line.number),
                text: line.text.trim().to_string(),
                missing,
                sources: self.graph.ids(sources.iter().copied()),
                outside,
                edge_type: None,
                about: None,
                candidates: Vec::new(),
                declared: Vec::new(),
                target: None,
            };
            if !outside.is_empty() {
                let missing = [figures, dates].concat();
                found.push(conflict(ConflictKind::Unverifiable, missing, outside));
                continue;
            }
            if !figures.is_empty() {
                found.push(conflict(ConflictKind::Figure, figures, Vec::new()));
            }
            if !dates.is_empty() {
                found.push(conflict(ConflictKind::Date, dates, Vec::new()));
            }
        }
        found
    }

    /// The relationships that the text of the document at `node` states and
    /// no document that the statement may be about declares.
    fn undeclared(&self, node: NodeIndex, linking: &[Line<'_>]) -> Vec<Conflict> {
        let Some(doc) = self.graph.at_node(node).filter(|_| !self.types.is_empty()) else {
            return Vec::new();
        };
        let titled = titled(doc.title.as_deref());
        let clauses: Vec<Clauses<'_, '_>> = linking.iter().map(Clauses::new).collect();
        // For each document a statement is about, and each target, the first
        // line that states each type.
        let mut stated: Stated<'_, '_> = BTreeMap::new();
        for line in &clauses {
            let mut seen = HashSet::new();
            let targets = line.of.links.iter().map(|link| link.node);
            let targets = targets.filter(|&to| seen.insert(to));
            let named = targets.flat_map(|to| self.types.iter().map(move |named| (to, named)));
            let read = named.filter_map(|(target, (name, pattern))| {
                let by = match line.states(pattern, titled.as_ref(), target)? {
                    // What a document is to itself states nothing.
                    By::Named(named) if named == target => return None,
                    // The target is not what the pronoun may mean.
                    By::Either(named) if named == target => By::Page,
                    by => by,
                };
                Some(((by, target), name))
            });
            for (of, name) in read {
                let types = stated.entry(of).or_default();
                let known = types.iter().any(|(known, _)| *known == name);
                types.extend((!known).then_some((name, line.of)));
            }
        }
        let found = stated.into_iter().filter_map(|((by, target), types)| {
            // Two types for one target state nothing.
            let [(name, line)] = types[..] else {
                return None;
            };
            // The documents that the statement may be about. It is borne
            // out when one of them declares the type, so what they declare
            // is taken together.
            let (about, candidates) = match by {
                By::Page => (None, vec![node]),
                By::Named(named) => (Some(named), vec![named]),
                By::Either(named) => (None, vec![node, named]),
            };
            let declared = candidates.iter();
            let declared = declared.flat_map(|&from| self.graph.declared(from, target));
            let declared: BTreeSet<String> = declared.map(|t| kebab(&t)).collect();
            // The most general type is borne out by any relationship.
            let general = name == GENERAL && !declared.is_empty();
            if general || declared.contains(name) {
                return None;
            }
            let kind = if declared.is_empty() {
                ConflictKind::RelationshipNotDeclared
            } else {
                ConflictKind::RelationshipDiffers
            };
            let id_of = |node| self.graph.at_node(node).map(|doc| doc.id.clone());
            Some(Conflict {
                kind,
                id: Some(doc.id.clone()),
                docs: Vec::new(),
                line: Some(line.number),
                text: line.text.trim().to_string(),
                missing: Vec::new(),
                sources: Vec::new(),
                outside: Vec::new(),
                edge_type: Some(name.clone()),
                about: about.and_then(id_of),
                candidates: match by {
                    By::Either(_) => self.graph.ids(candidates),
                    _ => Vec::new(),
                },
                declared: declared.into_iter().collect(),
                target: id_of(target),
            })
        });
        found.collect()
    }
}

/// Where the web addresses that a document cites and those that its text
/// links differ, each with its kind. A document that cites none is asked
/// nothing.
fn mismatched(numbered: &[(usize, &str)], cited: &[String]) -> Vec<(ConflictKind, String)> {
    if cited.is_empty() {
        return Vec::new();
    }
    // The Relationships section mirrors the frontmatter; the rest, a
    // Citations section too, is the text.
    let mut mirror = false;
    let text = numbered.iter().map(|&(_, text)| text).filter(|text| {
        if let Some(heading) = HEADING_NAME.all(text).next() {
            mirror = &heading[1] == "Relationships";
        }
        !mirror
    });
    let linked = text_urls(text);
    let unlinked = cited.iter().filter(|url| !linked.contains(url));
    let unlinked = unlinked.map(|url| (ConflictKind::CitationNotLinked, url.clone()));
    let unlisted = linked.iter().filter(|url| !cited.contains(url));
    let unlisted = unlisted.map(|url| (ConflictKind::CitationNotListed, url.clone()));
    unlinked.chain(unlisted).collect()
}

impl Graph {
    /// The conflicts that `query` asks for. Those of lines come first, by the
    /// path of their document, then by line, then by kind. Those of
    /// citations follow, one for each kind and web address with the documents
    /// it is a conflict of, by kind, then by address.
    pub fn conflicts(&self, texts: &Texts, beside: &Beside, query: &ConflictQuery) -> Conflicts {
        let mut reader = Reader::new(self, texts, beside);
        let holds =
            |node: NodeIndex| query.include_expired || self.stands(node) == Standing::Current;
        let asked: Option<HashSet<&DocId>> = query.ids.as_ref().map(|ids| ids.iter().collect());
        let docs = self.docs();
        let docs = docs.filter(|doc| asked.as_ref().is_none_or(|ids| ids.contains(&doc.id)));
        let nodes = docs.filter_map(|doc| self.node(&doc.id).ok());
        let mut nodes: Vec<NodeIndex> = nodes.filter(|&node| holds(node)).collect();
        // Nodes are in the order of paths.
        nodes.sort();
        let (mut lines, mut found) = (0, Vec::new());
        let mut shared: HashMap<(ConflictKind, String), Vec<NodeIndex>> = HashMap::new();
        for &node in &nodes {
            let read = reader.read(node);
            lines += read.lines;
            found.extend(read.found);
            for address in read.addresses {
                shared.entry(address).or_default().push(node);
            }
        }
        found.sort_by(|a, b| {
            a.node
                .cmp(&b.node)
                .then_with(|| a.conflict.line.cmp(&b.conflict.line))
                .then_with(|| a.conflict.kind.cmp(&b.conflict.kind))
                .then_with(|| a.other.cmp(&b.other))
                .then_with(|| a.target.cmp(&b.target))
                .then_with(|| cmp_utf16(&a.conflict.text, &b.conflict.text))
        });
        let mut shared: Vec<((ConflictKind, String), Vec<NodeIndex>)> =
            shared.into_iter().collect();
        shared.sort_by(|(a, _), (b, _)| a.0.cmp(&b.0).then_with(|| cmp_utf16(&a.1, &b.1)));
        let mut all: Vec<Conflict> = found.into_iter().map(|found| found.conflict).collect();
        for ((kind, address), nodes) in shared {
            // The documents were read in the order of their paths.
            all.extend(nodes.chunks(MAX_CONFLICT_DOCS).map(|part| Conflict {
                kind,
                id: None,
                docs: self.ids(part.iter().copied()),
                line: None,
                text: address.clone(),
                missing: Vec::new(),
                sources: Vec::new(),
                outside: Vec::new(),
                edge_type: None,
                about: None,
                candidates: Vec::new(),
                declared: Vec::new(),
                target: None,
            }));
        }
        let wanted = |kind: ConflictKind| {
            if query.kinds.is_empty() {
                !ON_REQUEST.contains(&kind)
            } else {
                query.kinds.contains(&kind)
            }
        };
        let (mut kinds, mut left_out) = (BTreeMap::new(), BTreeMap::new());
        for conflict in &all {
            let counts = if wanted(conflict.kind) {
                &mut kinds
            } else {
                &mut left_out
            };
            *counts.entry(conflict.kind).or_insert(0) += 1;
        }
        all.retain(|conflict| wanted(conflict.kind));
        let total = all.len();
        let (conflicts, next_offset) = query.page.of(all, MAX_CONFLICTS);
        Conflicts {
            total,
            kinds,
            left_out,
            documents: nodes.len(),
            lines,
            conflicts,
            next_offset,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_can_be_read() {
        let all = [
            &URL,
            &WEB,
            &FENCE,
            &INLINE_CODE,
            &COMMENT,
            &HEADING,
            &HEADING_NAME,
            &ISO_DATE,
            &TAG,
            &TAG_ENTRY,
            &IN_PARENTHESES,
            &NEGATION,
            &CLAUSE_END,
            &LABEL,
            &LEAD_MARKS,
            &SPACES,
            &OBJECT_GAP,
            &ASIDE,
            &ANY_LINK,
            &PRONOUN,
            &AUXILIARIES,
            &OPENING,
        ];
        assert!(all.iter().all(|pattern| pattern.is_readable()));
        assert!(titled(Some("Dry (Scrape) Cleaning+")).is_some_and(|p| p.is_readable()));
        assert!(titled(None).is_none() && titled(Some("  ")).is_none());
        for name in ["flows-to", "bounded-by", "farm:breeds_with", "uses"] {
            assert!(phrase(name).is_some_and(|p| p.is_readable()), "{name}");
        }
        assert!(phrase("x-2").is_none() && phrase("farm:").is_none());
    }

    #[test]
    fn a_web_address_is_without_what_the_sentence_added() {
        for (written, address) in [
            ("https://example.test/b/", "https://example.test/b"),
            ("https://example.test/c.", "https://example.test/c"),
            ("https://example.test/a_(b)),", "https://example.test/a_(b)"),
            ("https://example.test/a_(b)", "https://example.test/a_(b)"),
            ("https://example.test/a).", "https://example.test/a"),
        ] {
            assert_eq!(trim_url(written), address);
        }
    }

    #[test]
    fn a_type_is_read_in_any_inflection_and_not_in_the_passive() {
        let reads = |name: &str, text: &str| phrase(name).is_some_and(|p| p.is_match(text));
        for text in ["flows to", "Flowing to", "flow to", "flowed-to"] {
            assert!(reads("flows-to", text), "{text}");
        }
        for text in ["supersedes", "superseded", "superseding", "Supersede"] {
            assert!(reads("supersedes", text), "{text}");
        }
        assert!(!reads("supersedes", "superseded by") && !reads("flows-to", "overflows to"));
        assert!(reads("bounded-by", "bound by") && reads("farm:BoundedBy", "boundedby"));
    }

    #[test]
    fn a_line_opens_with_a_link_after_marks_only() {
        for before in ["", "- ", "  * **", "3. _", "| ", "| - "] {
            assert!(OPENING.is_match(before), "{before:?}");
        }
        for before in ["See ", "- [x] ", "> a ", "| a | "] {
            assert!(!OPENING.is_match(before), "{before:?}");
        }
    }

    #[test]
    fn tags_are_named_in_parentheses_and_defined_by_entries_with_an_address() {
        assert_eq!(
            tags_in("(S3, S13) and (console C-S1) S9"),
            ["S3", "S13", "C-S1"]
        );
        let lines = [
            (1, "1. S1. A note. [[grower]]"),
            (2, "- [S3] Prices. https://example.test/prices."),
            (3, "S3. Again. https://example.test/other"),
            (
                4,
                "P-S23: Console `https://example.test/code` https://example.test/console",
            ),
        ];
        let defined = outside_sources(&lines, &[]);
        assert_eq!(defined.len(), 2);
        assert_eq!(defined["S3"], "https://example.test/prices");
        assert_eq!(defined["P-S23"], "https://example.test/console");
        let listed = ["https://example.test/console".to_string()];
        let defined = outside_sources(&lines, &listed);
        assert_eq!(defined.keys().collect::<Vec<_>>(), ["P-S23"]);
    }
}
