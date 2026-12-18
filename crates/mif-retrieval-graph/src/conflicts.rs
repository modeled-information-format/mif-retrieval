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
use crate::claims::{ProseLine, prose_lines};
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
/// by any relationship that is declared. A type is the most general one by
/// its words: when a sentence has it as it has this one.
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
    /// For a stated relationship, the line where its sentence starts.
    pub line: Option<usize>,
    /// The line, whole, or the web address. For a stated relationship, the
    /// lines that its sentence is on, each whole, joined by a space.
    pub text: String,
    /// The figures and dates that no linked document states.
    pub missing: Vec<String>,
    /// The documents that the line links.
    pub sources: Vec<DocId>,
    /// The outside sources that the line rests on.
    pub outside: Vec<Outside>,
    /// The relationship type that the text states.
    pub edge_type: Option<String>,
    /// The other types of the graph that a sentence has in the same words
    /// as `edge_type`, and that would have borne the statement out as well.
    pub alike: Vec<String>,
    /// The document that the statement is about, when it is not the one
    /// where the line is: the document that the paragraph, or the clause,
    /// opens with a link to, the one that an entry of a list or a heading
    /// over it is a link to, or the one linked right before "which".
    pub about: Option<DocId>,
    /// The documents that the statement may be about, when its subject is a
    /// pronoun that may mean either: the one where the line is, then the
    /// last one that the paragraph links before the pronoun, or else the
    /// one that stands over the paragraph. None declares the stated type.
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
    /// Read documents that do not hold at the instant too, and count a
    /// relationship that does not hold at the instant as declared.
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

/// A web address that stands bare in a text. It ends at a pipe and at a
/// tilde too: the end of a cell of a table, and of text that is struck out.
static URL: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r#"(?i:https?)://[^\s<>\]"'`|~]+"#));
/// Where the web address of a Markdown link starts: what stands before it.
static DESTINATION: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"\]\(\s*<?(?=(?i:https?)://)"));
/// The colon that ends a label, with the emphasis that closes around it.
static LABEL_END: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r":[*_]*(?:\s|$)"));
/// A finite verb right after the target of a clause, with only closing
/// emphasis and asides between: the words before it were its subject.
static VERB: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(concat!(
        r"(?i)^[\s*_]*(?:\([^)]*\)[\s*_]*)*(?:",
        r"(?:is|are|was|were|has|have|had|do|does|did|would|should|could|might|must)(?:n['’]t)?",
        r"|be|will|shall|can|may|won['’]t|shan['’]t|can['’]t|cannot)\b"
    ))
});
static FENCE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^\s*(?:```|~~~)"));
static INLINE_CODE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"`[^`\n]*`"));
static COMMENT: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?s)%%.*?%%"));
static HEADING: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^(#{1,6})\s+(.*)$"));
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
/// Where a clause ends. A cell of a table is a clause of its own, and so is
/// what stands before a line break that the author made: two spaces or a
/// backslash at the end of a line.
static CLAUSE_END: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(
        r";|\.(?:\s|$)|\?|!|\||, (?:while|but|so|which|and the|and this)\b|\bbut\b| {2,}\n|\\\n",
    )
});
/// The start of a list entry, in a quote or not.
static LIST_ENTRY: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"^\s*(?:>\s*)*(?:[-*+]|\d+[.)])\s"));
/// The marks of a quote at the start of a line.
static QUOTE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^(?:\s{0,3}>[ \t]?)+"));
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
/// What says that something may or will be, and so is not: after "this" it
/// is no noun.
const MODAL: &str = "will|would|should|shall|may|might|could|can|must|cannot";
/// A pronoun as the subject of a clause: "it", or "this rule".
static PRONOUN: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(&format!(
        r"^(?:it|this\s+(?!(?:{MODAL})\s)[\p{{L}}\p{{N}}-]+)\s+{AUXILIARY}$"
    ))
});
static AUXILIARIES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(&format!(r"^{AUXILIARY}$")));
/// "which" as the subject of a clause, at the end of what stands before the
/// name of a relationship: "the ledger, which also".
static WHICH: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(&format!(r"(?i)\bwhich\s+{AUXILIARY}$")));
/// What may stand between a link and the "which" that means its document.
static WHICH_GAP: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^[\s,*_)]*$"));
/// What may stand before the text of a paragraph: the marks of a quote, the
/// head of a callout, the marker of a list entry, and a task box.
const ENTRY: &str =
    r"\s*(?:>\s*)*(?:\[![^\]]*\][-+]?\s*)?(?:(?:[-*+]|\d+[.)])\s+)?(?:\[[ xX]\]\s+)?";
static LEAD_ENTRY: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(&format!("^{ENTRY}")));
/// What may stand before the link that a line opens with: what may stand
/// before its text, the pipe that opens a cell of a table, and emphasis.
static OPENING: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(&format!(
        r"^{ENTRY}\|?\s*(?:(?:[-*+]|\d+[.)])\s+)?(?:\[[ xX]\]\s+)?[*_\s]*$"
    ))
});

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

/// `url` as it is shown: without what the sentence around it added, and
/// with its scheme in small letters.
fn address(url: &str) -> String {
    let url = trim_url(url);
    match url.split_once("://") {
        Some((scheme, rest)) => format!("{}://{rest}", scheme.to_lowercase()),
        None => url.to_string(),
    }
}

/// `url` as it is compared: without what the sentence around it added,
/// without the section after "#", and with its scheme and its host in small
/// letters. The path is as it is written.
fn key(url: &str) -> String {
    let url = trim_url(url);
    let url = trim_url(url.split_once('#').map_or(url, |(page, _)| page));
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let (host, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    format!("{}://{}{path}", scheme.to_lowercase(), host.to_lowercase())
}

/// The web address of a Markdown link that `text` starts with: it ends at
/// the ")" that closes the link, which is not one that a "(" in the address
/// opens, at a space, which a title follows, and at an angle bracket.
fn destination(text: &str) -> &str {
    let mut depth = 0_usize;
    let end = text.char_indices().find(|&(_, c)| match c {
        '(' => {
            depth += 1;
            false
        },
        ')' if depth > 0 => {
            depth -= 1;
            false
        },
        c => c == ')' || c == '<' || c == '>' || c.is_whitespace(),
    });
    let end = end.map_or(text.len(), |(at, _)| at);
    text.get(..end).unwrap_or(text)
}

/// A web address in a text.
struct Seen {
    /// The address as it is compared.
    key: String,
    /// The address as it is shown.
    shown: String,
}

/// The web addresses that the text of `lines` links, each once, in their
/// order. Code, fenced or inline, and comments are not the text.
fn text_urls<'t>(lines: impl IntoIterator<Item = &'t str>) -> Vec<Seen> {
    let mut fenced = false;
    let kept = lines.into_iter().filter(|line| {
        let mark = FENCE.is_match(line);
        fenced ^= mark;
        !mark && !fenced
    });
    let text = kept.collect::<Vec<_>>().join("\n");
    let text = INLINE_CODE.replace(&text, " ");
    let mut text = COMMENT.replace(&text, " ").into_owned();
    // The addresses of Markdown links first: each ends where its link says.
    let starts = DESTINATION.all(&text).filter_map(|found| found.get(0));
    let starts: Vec<usize> = starts.map(|all| all.end()).collect();
    let mut found: Vec<(usize, String)> = Vec::new();
    for at in starts {
        let url = destination(text.get(at..).unwrap_or_default()).to_string();
        text.replace_range(at..at + url.len(), &" ".repeat(url.len()));
        found.push((at, url));
    }
    let bare = URL.all(&text).filter_map(|found| found.get(0));
    found.extend(bare.map(|all| (all.start(), all.as_str().to_string())));
    found.sort_by_key(|(at, _)| *at);
    let mut urls: Vec<Seen> = Vec::new();
    for (_, url) in found {
        let key = key(&url);
        if !urls.iter().any(|known| known.key == key) {
            let shown = address(&url);
            urls.push(Seen { key, shown });
        }
    }
    urls
}

/// A web address among the citations of a document.
struct Address {
    /// The address as it is compared.
    key: String,
    /// The address as one that stands bare in a text is read and compared:
    /// it ends where such an address ends.
    read: String,
    /// The address as the citation has it.
    whole: String,
}

impl Address {
    /// Whether it is the address that a text has as `key`.
    fn is(&self, key: &str) -> bool {
        self.key == key || self.read == key
    }
}

/// The web addresses among `citations`, each once. A DOI or a shelf mark is
/// none.
fn web_addresses(citations: &[Citation]) -> Vec<Address> {
    let mut cited: Vec<Address> = Vec::new();
    for citation in citations {
        let url = citation.url.trim();
        let read = URL.all(url).next();
        let read = read.and_then(|found| found.get(0).filter(|all| all.start() == 0));
        let Some(read) = read.map(|all| key(all.as_str())) else {
            continue;
        };
        let key = key(url);
        if !cited.iter().any(|known| known.key == key) {
            let whole = address(url);
            cited.push(Address { key, read, whole });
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
fn outside_sources(lines: &[(usize, &str)], cited: &[Address]) -> HashMap<String, String> {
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
        let url = urls.find(|url| cited.is_empty() || cited.iter().any(|c| c.is(&url.key)));
        if let Some(url) = url {
            defined.insert(tag.to_string(), url.shown);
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

/// The words of the name of a relationship type, in small letters, without
/// its namespace. None for a name that is not of letters.
fn words(name: &str) -> Option<Vec<String>> {
    let local = name.split_once(':').map_or(name, |(_, local)| local);
    let local = local.to_lowercase();
    let words = local.split(|c: char| c == '-' || c == '_' || c.is_whitespace());
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(ToString::to_string)
        .collect();
    let letters = words.concat().bytes().all(|b| b.is_ascii_lowercase());
    (letters && !words.is_empty()).then_some(words)
}

/// The name of a relationship type as a sentence has it: "flows-to" is
/// "flows to", "flowing to", and "flow to". None for a name that is not of
/// letters. Names with the same answer are in a sentence the same words.
fn phrase(name: &str) -> Option<String> {
    let words = words(name)?;
    let (verb, rest) = words.split_first()?;
    // The shortest start of three letters or more that an ending follows.
    let ended = (3..verb.len()).find(|&cut| ["ing", "ed", "es", "s"].contains(&&verb[cut..]));
    let stem = ended.map_or(verb.as_str(), |cut| &verb[..cut]);
    let head = stem.strip_suffix('e').map_or_else(
        || format!("{stem}(?:e|s|es|ed|ing)?"),
        |stem| format!("{stem}(?:e|es|ed|ing)"),
    );
    let mut parts = vec![head];
    parts.extend(rest.iter().cloned());
    // A name before "by" is the passive, which states the reverse.
    let passive = rest.last().map(String::as_str) == Some("by");
    let after = if passive { "" } else { r"(?!\s+by\b)" };
    Some(format!(r"(?i)\b{}\b{after}", parts.join(r"[\s-]+")))
}

/// The relationship types of the graph that a sentence has in the same
/// words: one statement, which any of them bears out.
struct Alike {
    /// Their names, in order.
    names: Vec<String>,
    /// How a sentence has them, in any form of their first word.
    pattern: Pattern,
    /// The words of each as its name has them, and nothing else: the form
    /// that states a relationship in a clause without a subject.
    own: Pattern,
    /// Whether a sentence has them as it has the most general type.
    general: bool,
}

/// The types `names` by how a sentence has them, each group by its first
/// name.
fn alike(names: impl IntoIterator<Item = String>) -> Vec<Alike> {
    let mut names: Vec<String> = names.into_iter().collect();
    names.sort_by(|a, b| cmp_utf16(a, b));
    names.dedup();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for name in names {
        let Some(source) = phrase(&name) else {
            continue;
        };
        match groups.iter_mut().find(|(known, _)| *known == source) {
            Some((_, group)) => group.push(name),
            None => groups.push((source, vec![name])),
        }
    }
    let general = phrase(GENERAL);
    let groups = groups.into_iter().map(|(source, names)| {
        let own = names.iter().filter_map(|name| words(name));
        let own: Vec<String> = own.map(|words| words.join(r"[\s-]+")).collect();
        Alike {
            names,
            pattern: Pattern::new(&source),
            own: Pattern::new(&format!("(?i)^(?:{})$", own.join("|"))),
            general: general.as_ref() == Some(&source),
        }
    });
    groups.collect()
}

/// What stands before the name of a relationship in its clause, as it is
/// compared: without marks, in small letters, with single spaces, and with
/// the space that the name follows.
fn lead(text: &str) -> String {
    let text = LEAD_ENTRY.replace(text, " ");
    let text = LEAD_MARKS.replace(&text, " ");
    SPACES.replace(&text, " ").trim_start().to_lowercase()
}

/// The name of the document as the subject of a clause, read as the text
/// before a relationship is; none for a name of marks only.
fn titled(name: &str) -> Option<Pattern> {
    let words = lead(name);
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
    /// Another document: the one that the paragraph opens with a link to.
    Named(NodeIndex),
    /// The document where the line is or this other one, the last that the
    /// paragraph links before a pronoun: the pronoun may mean either.
    Either(NodeIndex),
}

/// What a paragraph opens with.
#[derive(Debug, Clone, Copy)]
enum Opens {
    /// Text that names nothing.
    Text,
    /// A link to the document that the paragraph is in, or a label that is
    /// its name: the paragraph is about the page.
    Page,
    /// A link to another document: the paragraph is about that one.
    Doc(Linked),
    /// A link that is to no document that may be seen: a broken one, one to
    /// a hidden document, or one to somewhere outside. Or a label of other
    /// words than the name of the page. What the paragraph is about is no
    /// document that is known.
    Unknown,
}

/// What a text is about where its clause has no subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum About {
    /// The document that it is in.
    Page,
    /// Another document.
    Doc(NodeIndex),
    /// Nothing that is a document that may be seen.
    Unknown,
}

/// The subject of a clause that states a relationship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subject {
    /// "Which".
    Which,
    /// A name, a link, or a pronoun.
    Given,
    /// None: the clause starts with the relationship.
    Absent,
}

/// A line of prose that links a document.
struct Line<'t> {
    number: usize,
    text: &'t str,
    links: Vec<Linked>,
}

/// A paragraph of prose that links a document: lines that are read as one,
/// since a sentence may run over them.
struct Paragraph<'t> {
    /// Its lines, with a line end between them. The lines after the first
    /// are without the marks of a quote.
    text: String,
    /// For each line: where it starts in `text`, its number, and the line.
    lines: Vec<(usize, usize, &'t str)>,
    /// The links to other documents, each with where it is in `text`.
    links: Vec<Linked>,
    /// The links to the document itself.
    own: Vec<Linked>,
}

/// How a paragraph stands in its list: whether it is in a quote, how far
/// its first line is set in, and whether that line starts a list entry.
fn standing(first: &str) -> (bool, usize, bool) {
    let quoted = first.trim_start().starts_with('>');
    let text = QUOTE.replace(first, "");
    let space = text.chars().take_while(|c| c.is_whitespace());
    let indent = space.map(|c| if c == '\t' { 4 } else { 1 }).sum();
    (quoted, indent, LIST_ENTRY.is_match(&text))
}

impl Paragraph<'_> {
    /// The lines that the bytes `from` to `to` of the text are on: the
    /// number of the first, and all of them, each whole, joined by a space.
    fn lines(&self, from: usize, to: usize) -> (usize, String) {
        let at = |byte: usize| {
            let after = self.lines.partition_point(|&(start, ..)| start <= byte);
            after.saturating_sub(1)
        };
        let first = at(from);
        let last = at(to).max(first);
        let lines = self.lines.get(first..=last).unwrap_or_default();
        let number = lines.first().map_or(0, |&(_, number, _)| number);
        let text: Vec<&str> = lines.iter().map(|&(.., line)| line.trim()).collect();
        (number, text.join(" "))
    }
}

/// Whether the line `next` goes on with the paragraph of the lines `open`:
/// it is the next line of the file, starts no list entry, is no row of a
/// table and follows none, and is in a quote when they are. An empty line of
/// a quote ends a paragraph as an empty line does. A line right after a list
/// entry belongs to the entry, set in or not, as Markdown reads it.
fn continues(open: &[(usize, &str)], next: &ProseLine<'_>) -> bool {
    let Some(&(number, last)) = open.last() else {
        return false;
    };
    let quoted = |line: &str| line.trim_start().starts_with('>');
    // A row of a table, or nothing but the marks of a quote.
    let alone = |line: &str| {
        let line = QUOTE.replace(line, "");
        line.trim().is_empty() || line.trim_start().starts_with('|')
    };
    next.line == number + 1
        && quoted(last) == quoted(next.text)
        && !alone(last)
        && !alone(next.text)
        && !LIST_ENTRY.is_match(next.text)
}

/// The paragraphs of the lines `prose`, each with its lines.
fn paragraphs<'t>(prose: &[ProseLine<'t>]) -> Vec<Vec<(usize, &'t str)>> {
    let mut all: Vec<Vec<(usize, &'t str)>> = Vec::new();
    for line in prose {
        match all.last_mut().filter(|open| continues(open, line)) {
            Some(open) => open.push((line.line, line.text)),
            None => all.push(vec![(line.line, line.text)]),
        }
    }
    all
}

/// A paragraph, as its clauses are read.
struct Clauses<'l, 't> {
    of: &'l Paragraph<'t>,
    /// The text with every link taken out, each place where it was.
    plain: String,
    /// Where each clause ends: the first byte of what ends it, and the byte
    /// after.
    ends: Vec<(usize, usize)>,
    /// The link to another document that the paragraph opens with.
    opener: Option<Linked>,
    /// What the opening of the paragraph says that it is about.
    said: Option<About>,
    /// What it is about: what its opening says, or else what stands over
    /// it, or else the page.
    about: About,
    /// The name of the document, as the words before a type are read.
    named: String,
    /// The relationship types of the graph.
    kinds: &'l [Alike],
}

/// Where the first comma of `text` is that is not in parentheses.
fn comma(text: &str) -> Option<usize> {
    let mut depth = 0_usize;
    text.bytes().position(|byte| {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ => {},
        }
        byte == b',' && depth == 0
    })
}

/// What the label `label` says that the text after it is about, in a
/// document whose name is read as `named`. A label that is the name of the
/// document says the page. One without a letter, a digit, or a link, and
/// one that starts with a relationship type, says nothing. Any other is
/// about something that is no document.
fn says(label: &str, named: &str, kinds: &[Alike]) -> Opens {
    let words = lead(&label.replace(LINK, " "));
    let words = words.trim();
    if !words.is_empty() && words == named {
        return Opens::Page;
    }
    let worded = words.chars().any(char::is_alphanumeric) || label.contains(LINK);
    let relation = kinds.iter().any(|kind| {
        let found = kind.pattern.all(words).next();
        let found = found.and_then(|found| found.get(0));
        found.is_some_and(|all| AUXILIARIES.is_match(words.get(..all.start()).unwrap_or(words)))
    });
    if worded && !relation {
        Opens::Unknown
    } else {
        Opens::Text
    }
}

/// What a paragraph that opens with no link opens with, by its label. The
/// label is what stands before the first colon of its first clause, where
/// whitespace or the end follows the colon, or the first cell of a row of a
/// table that has a cell after it. `plain` is the text with its links taken
/// out, and `ends` is where its clauses end. What stands before any colon
/// of the first clause may be the name of the page.
fn labelled(plain: &str, ends: &[(usize, usize)], named: &str, kinds: &[Alike]) -> Opens {
    let start = LEAD_ENTRY.all(plain).next().and_then(|found| found.get(0));
    let start = start.map_or(0, |all| all.end());
    let rest = plain.get(start..).unwrap_or_default();
    let row = rest.trim_start().strip_prefix('|');
    // The first cell, when a cell follows the pipe that closes it.
    let cell = row.map(|row| {
        let cell = row.split_once('|');
        let cell = cell.filter(|(_, after)| !after.replace('|', " ").trim().is_empty());
        cell.map(|(cell, _)| cell).into_iter().collect()
    });
    // Or what stands before each colon of the first clause.
    let labels: Vec<&str> = cell.unwrap_or_else(|| {
        let first = ends.iter().map(|end| end.0).min().unwrap_or(plain.len());
        let colons = LABEL_END.all(rest).filter_map(|found| found.get(0));
        let colons = colons.map(|all| all.start());
        let colons = colons.filter(|at| start + at < first);
        colons.filter_map(|at| rest.get(..at)).collect()
    });
    let mut said = labels.iter().map(|label| says(label, named, kinds));
    let first = said.next().unwrap_or(Opens::Text);
    if matches!(first, Opens::Page) || said.any(|said| matches!(said, Opens::Page)) {
        return Opens::Page;
    }
    first
}

/// Puts [`LINK`] in place of each byte of `plain` from `at` to `end`.
fn blank(plain: &mut String, at: usize, end: usize) {
    if at <= end && plain.is_char_boundary(at) && plain.is_char_boundary(end) {
        plain.replace_range(at..end, &LINK.to_string().repeat(end - at));
    }
}

impl<'l, 't> Clauses<'l, 't> {
    /// The paragraph `of` of the document that every answer names `name`,
    /// in a graph of the relationship types `types`.
    fn new(of: &'l Paragraph<'t>, name: &str, kinds: &'l [Alike]) -> Self {
        let mut plain = of.text.clone();
        // Punctuation in a link is of the link, not of the sentence.
        for link in of.links.iter().chain(&of.own) {
            blank(&mut plain, link.at, link.end);
        }
        let others = ANY_LINK.all(&plain).filter_map(|found| found.get(0));
        let others: Vec<(usize, usize)> = others.map(|all| (all.start(), all.end())).collect();
        for (at, end) in others {
            blank(&mut plain, at, end);
        }
        let ends = CLAUSE_END.all(&plain).filter_map(|found| found.get(0));
        let ends: Vec<(usize, usize)> = ends.map(|all| (all.start(), all.end())).collect();
        let named = lead(name).trim().to_string();
        let opens = match Self::opens(of) {
            Opens::Text => labelled(&plain, &ends, &named, kinds),
            opens => opens,
        };
        let (opener, said) = match opens {
            Opens::Text => (None, None),
            Opens::Page => (None, Some(About::Page)),
            Opens::Doc(link) => (Some(link), Some(About::Doc(link.node))),
            Opens::Unknown => (None, Some(About::Unknown)),
        };
        Self {
            of,
            plain,
            ends,
            opener,
            said,
            about: said.unwrap_or(About::Page),
            named,
            kinds,
        }
    }

    /// What the paragraph opens with: its first link, when only the marks
    /// of a quote, the marker of a list entry, a task box, the pipe of a
    /// table, or emphasis stands before it. An embedded file is no link.
    fn opens(of: &Paragraph<'_>) -> Opens {
        let links = ANY_LINK.all(&of.text).filter_map(|found| found.get(0));
        let first = links
            .filter(|all| !all.as_str().starts_with('!'))
            .map(|all| all.start());
        let first = first.min().filter(|&at| {
            let before = of.text.get(..at);
            before.is_some_and(|before| OPENING.is_match(before))
        });
        let Some(first) = first else {
            return Opens::Text;
        };
        let is_at = |link: &&Linked| link.at == first;
        if let Some(link) = of.links.iter().find(is_at) {
            return Opens::Doc(*link);
        }
        if of.own.iter().any(|link| link.at == first) {
            return Opens::Page;
        }
        Opens::Unknown
    }

    /// Whose relationship toward the document at `target` the paragraph
    /// states with the type that `name` matches, when it states one, and the
    /// bytes of the text that its clause is: the name starts a clause, or
    /// follows only its subject, is not denied or asked, and a link to the
    /// target follows in the clause with only other links and joining words
    /// between.
    ///
    /// The subject is the document where the line is: its name, as `titled`
    /// has it, or no subject at all. A pronoun ("it", "this rule") is the
    /// page or the last document that the paragraph links before it, which
    /// of them cannot be told, and the page when it links none before. In a
    /// paragraph that is about another document, a name without a subject
    /// is of that document, also where the link that the paragraph opens
    /// with is all that stands before the name. In one that is about no
    /// document that may be seen, a name without a subject states nothing,
    /// and so does a pronoun with no link to a document before it. "Which"
    /// is the document linked right before it.
    ///
    /// Without a subject, the name states a relationship only in the words
    /// of the type itself: "Uses" for `uses`, and not "Use" or "Using",
    /// which start a step or a sentence about something else.
    fn states(
        &self,
        kind: &Alike,
        titled: Option<&Pattern>,
        target: NodeIndex,
    ) -> Option<(By, usize, usize)> {
        let plain = self.plain.as_str();
        let part = |from: usize, to: usize| plain.get(from..to).unwrap_or_default();
        let found = kind.pattern.all(plain).filter_map(|found| found.get(0));
        let mut found = found.map(|all| (all.start(), all.end()));
        found.find_map(|(start, end)| {
            let after = self.ends.iter().filter(|e| e.0 >= end);
            let to = after.map(|e| e.0).min().unwrap_or(plain.len());
            // A question states nothing.
            if plain.as_bytes().get(to) == Some(&b'?') {
                return None;
            }
            let (by, first, subject) = self.whose(start, titled)?;
            if subject == Subject::Absent && !kind.own.is_match(part(start, end)) {
                return None;
            }
            // The clause of "which" ends at the first comma. The comma may
            // close the clause or part two targets, and the words do not
            // say which; a wrong report is worse than one that is missed.
            let to = if subject == Subject::Which {
                comma(part(end, to)).map_or(to, |at| end + at)
            } else {
                to
            };
            if subject == Subject::Absent && self.verb_follows(end, to) {
                return None;
            }
            let links = self.of.links.iter();
            let mut objects = links.filter(|l| l.node == target && l.at >= end && l.at < to);
            let stated = objects.any(|link| {
                let gap = part(end, link.at).replace(LINK, " ");
                OBJECT_GAP.is_match(&ASIDE.replace(&gap, " ")) && !self.doubtful(end, link, to)
            });
            let space = part(first, start).len() - part(first, start).trim_start().len();
            stated.then_some((by, first + space, to))
        })
    }

    /// Whether a finite verb comes right after the targets of a clause
    /// without a subject, whose name ends at the byte `end` and which ends
    /// at `to`: "Conflicts with [[billing]] are common" is a sentence about
    /// conflicts, and its opening words are the subject of "are". The
    /// targets are the links after the name with only joining words between
    /// them, and the verb after the last of them counts for all.
    fn verb_follows(&self, end: usize, to: usize) -> bool {
        let plain = self.plain.as_str();
        let part = |from: usize, to: usize| plain.get(from..to).unwrap_or_default();
        let after = self.of.links.iter();
        let mut after: Vec<&Linked> = after.filter(|l| l.at >= end && l.at < to).collect();
        after.sort_by_key(|next| next.at);
        let mut last = None;
        for link in after {
            let gap = part(last.unwrap_or(end), link.at).replace(LINK, " ");
            if !OBJECT_GAP.is_match(&ASIDE.replace(&gap, " ")) {
                break;
            }
            last = Some(link.end);
        }
        last.is_some_and(|last| VERB.is_match(part(last, to)))
    }

    /// Whether `link`, in the clause of a name that ends at the byte `end`,
    /// may be the subject of a clause of its own and not a target: it comes
    /// after a comma, and words follow it before the next comma, the next
    /// link, or the end of the clause at `to`. "Flows to [[a]], [[b]] holds
    /// the rest" says nothing of b. Links that commas, "and", or "or" join
    /// are one run, and the words are looked for after the run: "flows to
    /// [[a]], [[b]], and [[c]] hold the rest" says nothing of b and c. A run
    /// that ends the clause, or that a comma follows, is a list of targets.
    fn doubtful(&self, end: usize, link: &Linked, to: usize) -> bool {
        let plain = self.plain.as_str();
        let part = |from: usize, to: usize| plain.get(from..to).unwrap_or_default();
        if comma(part(end, link.at)).is_none() {
            return false;
        }
        // Whether only joining words are in `gap`.
        let joins = |gap: &str| {
            let gap = gap.replace(LINK, " ");
            let gap = ASIDE.replace(&gap, " ");
            OBJECT_GAP.is_match(gap.trim_end_matches([')', ' ']))
        };
        let after = self.of.links.iter();
        let mut after: Vec<&Linked> = after.filter(|l| l.at >= link.end && l.at < to).collect();
        after.sort_by_key(|next| next.at);
        let (mut last, mut next) = (link.end, to);
        for other in after {
            if !joins(part(last, other.at)) {
                next = other.at;
                break;
            }
            last = other.end;
        }
        let rest = part(last, next);
        let rest = comma(rest).map_or(rest, |at| rest.get(..at).unwrap_or_default());
        !joins(rest)
    }

    /// What the clause that starts at the byte `before` is about where its
    /// name, at the byte `start`, has no subject: what its label says, or
    /// else what the paragraph is about. The label is what stands before
    /// the last colon of the clause before the name, from the start of the
    /// clause or from the colon before. The label that the paragraph opens
    /// with has been read: it is what the paragraph is about.
    ///
    /// A label that is one link is about the linked document, and about no
    /// document when the link is to none that may be seen. One that is the
    /// name of the page is about the page. One of other words, with a link
    /// or not, is about something that is no document.
    fn under(&self, before: usize, start: usize) -> About {
        let plain = self.plain.as_str();
        let part = |from: usize, to: usize| plain.get(from..to).unwrap_or_default();
        let colons = LABEL_END
            .all(part(before, start))
            .filter_map(|found| found.get(0));
        let colons: Vec<(usize, usize)> = colons
            .map(|all| (before + all.start(), before + all.end()))
            .collect();
        let Some((&(colon, _), earlier)) = colons.split_last() else {
            return self.about;
        };
        let from = earlier.last().map_or(before, |label| label.1);
        if earlier.is_empty() && lead(part(0, before)).trim().is_empty() {
            return self.about;
        }
        // The name of the page may have a colon in it.
        let mut starts = earlier.iter().map(|label| label.1).chain([before]);
        if starts.any(|at| lead(&part(at, colon).replace(LINK, " ")).trim() == self.named) {
            return About::Page;
        }
        let label = part(from, colon);
        let link = label.trim_matches(|c: char| c == '*' || c == '_' || c.is_whitespace());
        if !link.is_empty() && link.chars().all(|c| c == LINK) {
            let whole = |known: &&Linked| {
                known.at >= from && known.end <= colon && known.end - known.at == link.len()
            };
            if let Some(known) = self.of.links.iter().find(whole) {
                return About::Doc(known.node);
            }
            let own = self.of.own.iter().any(|known| whole(&known));
            return if own { About::Page } else { About::Unknown };
        }
        // Words with a link among them name something else, whatever the
        // words are: "flows to [[a]], [[b]]: bounded by [[c]]" is said of b.
        if label.contains(LINK) {
            return About::Unknown;
        }
        match says(label, &self.named, self.kinds) {
            Opens::Page => About::Page,
            Opens::Text => self.about,
            Opens::Doc(_) | Opens::Unknown => About::Unknown,
        }
    }

    /// Whose relationship a name states that is at the byte `start` of the
    /// paragraph, where its clause starts, and what its subject is; none
    /// when it is denied, or of something that is no document.
    fn whose(&self, start: usize, titled: Option<&Pattern>) -> Option<(By, usize, Subject)> {
        let plain = self.plain.as_str();
        let part = |from: usize, to: usize| plain.get(from..to).unwrap_or_default();
        if let Some(which) = WHICH.all(part(0, start)).next() {
            let at = which.get(0)?.start();
            return Some((self.which(at)?, at, Subject::Which));
        }
        let clause = |at: usize| {
            let before = self.ends.iter().filter(|e| e.1 <= at);
            before.map(|e| e.1).max().unwrap_or(0)
        };
        let before = clause(start);
        // A label ("Flows to: ...") names the relationship for what follows
        // it; any other colon starts a new clause.
        let labels = LABEL_END
            .all(part(0, start))
            .filter_map(|label| label.get(0));
        let labels: Vec<usize> = labels.map(|label| label.end()).collect();
        let from = labels.iter().copied().fold(before, usize::max);

        // The name of the document may have in it what ends a clause or a
        // label, so it is looked for from every place where one ends.
        let places = self.ends.iter().map(|e| e.1).chain(labels.iter().copied());
        let mut places = places.chain([0]).filter(|&at| at <= start);
        let named =
            titled.and_then(|titled| places.find(|&at| titled.is_match(&lead(part(at, start)))));
        // A denial before a colon still governs what follows it. A word of
        // the name denies nothing.
        let denied = named.map_or_else(|| part(before, start), |at| part(clause(at), at));
        if NEGATION.is_match(denied) {
            return None;
        }
        if let Some(at) = named {
            return Some((By::Page, at, Subject::Given));
        }
        let about = self.under(before, start);
        let (by, subject) = self.subject(part(from, start), from, start, about)?;
        Some((by, before, subject))
    }

    /// Whose relationship a clause states whose subject is the "which" at
    /// the byte `at`: the document that is linked right before it, with only
    /// a comma, whitespace, closing emphasis, or a closing parenthesis
    /// between. Without such a link, "which" is something that is no
    /// document, and nothing is stated.
    fn which(&self, at: usize) -> Option<By> {
        let right_before = |links: &[Linked]| {
            let before = links.iter().filter(|link| link.end <= at);
            let nearest = before.max_by_key(|link| link.end).copied();
            nearest.filter(|link| {
                let between = self.plain.get(link.end..at);
                between.is_some_and(|between| WHICH_GAP.is_match(between))
            })
        };
        if let Some(link) = right_before(&self.of.links) {
            return Some(By::Named(link.node));
        }
        right_before(&self.of.own).map(|_| By::Page)
    }

    /// Whose relationship a name states that follows `text` in its clause,
    /// which is the bytes `from` to `start` of the paragraph and not the name
    /// of the document, and what its subject is. Without a subject, the
    /// clause is about `about`.
    fn subject(
        &self,
        text: &str,
        from: usize,
        start: usize,
        about: About,
    ) -> Option<(By, Subject)> {
        let words = lead(text);
        if PRONOUN.is_match(&words) {
            // It may mean the nearest document that the paragraph links
            // before it. A link to a document that may not be seen is none
            // of the links.
            let before = self.of.links.iter().filter(|link| link.end <= start);
            let by = match (before.max_by_key(|link| link.end), about) {
                (Some(link), _) => By::Either(link.node),
                // The paragraph is about something that is no document, and
                // so is the pronoun.
                (None, About::Unknown) => return None,
                // It may mean the document that stands over the paragraph.
                (None, About::Doc(over)) => By::Either(over),
                (None, About::Page) => By::Page,
            };
            return Some((by, Subject::Given));
        }
        if AUXILIARIES.is_match(&words) {
            let by = match about {
                About::Page => By::Page,
                About::Doc(named) => By::Named(named),
                About::Unknown => return None,
            };
            return Some((by, Subject::Absent));
        }
        // The link is all of the lead: "[[ledger]] flows to".
        let opener = self.opener?;
        let plain = self.plain.as_str();
        let ahead = plain.get(from..opener.at).filter(|_| opener.end <= start)?;
        let behind = plain.get(opener.end..start)?;
        let only = lead(ahead).is_empty() && AUXILIARIES.is_match(&lead(behind));
        only.then_some((By::Named(opener.node), Subject::Given))
    }
}

/// For whose relationship each statement is, and each target: the types
/// that are stated, each as its place among those of the reader, with the
/// first line of its sentence and the lines of the sentence.
type Stated = BTreeMap<(By, NodeIndex), Vec<(usize, (usize, String))>>;

/// A heading: its line, its level, and what it says that the text under it
/// is about.
type Heading = (usize, usize, Option<About>);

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
    /// Each as it is compared, and as it is shown.
    addresses: Vec<(ConflictKind, String, String)>,
}

/// Reads documents for their conflicts.
struct Reader<'a> {
    graph: &'a Graph,
    links: Links<'a>,
    sections: HashMap<NodeIndex, &'a [Section]>,
    beside: &'a Beside,
    /// What each linked document states, made when first asked for.
    evidence: HashMap<NodeIndex, Evidence>,
    /// The relationship types that the graph knows, those together that a
    /// sentence has in the same words.
    types: Vec<Alike>,
    /// Whether a relationship that does not hold at the instant is declared.
    include_expired: bool,
}

impl<'a> Reader<'a> {
    fn new(graph: &'a Graph, texts: &'a Texts, beside: &'a Beside, include_expired: bool) -> Self {
        let sections = texts.docs().iter();
        let sections =
            sections.filter_map(|(id, sections)| Some((graph.node(id).ok()?, sections.as_slice())));
        Self {
            graph,
            links: Links::new(graph),
            sections: sections.collect(),
            beside,
            evidence: HashMap::new(),
            types: alike(graph.types().into_iter().map(kebab)),
            include_expired,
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

    /// The paragraph of `lines` of the document at `node`.
    fn paragraph<'t>(&self, node: NodeIndex, lines: &[(usize, &'t str)]) -> Paragraph<'t> {
        let mut text = String::new();
        let mut starts = Vec::new();
        for &(number, line) in lines {
            if starts.is_empty() {
                text.push_str(line);
                starts.push((0, number, line));
                continue;
            }
            text.push('\n');
            starts.push((text.len(), number, line));
            text.push_str(&QUOTE.replace(line, ""));
        }
        let all = if text.contains('[') {
            self.links.every(&text, node)
        } else {
            Vec::new()
        };
        let all = all.into_iter();
        let (own, others): (Vec<Linked>, Vec<Linked>) = all.partition(|link| link.node == node);
        Paragraph {
            text,
            lines: starts,
            links: others,
            own,
        }
    }

    /// The headings among the numbered lines of the document at `node`:
    /// the line, the level, and what a heading says that the text under it
    /// is about, when all of it is one link. A line of fenced code is no
    /// heading.
    fn headings(&self, node: NodeIndex, numbered: &[(usize, &str)]) -> Vec<Heading> {
        let mut fenced = false;
        let mut found = Vec::new();
        for &(line, text) in numbered {
            fenced ^= FENCE.is_match(text);
            let Some(heading) = HEADING.all(text).next().filter(|_| !fenced) else {
                continue;
            };
            let words = heading[2].trim().trim_end_matches('#');
            let words = words.trim_matches(|c: char| c == '*' || c == '_' || c.is_whitespace());
            let link = ANY_LINK.all(words).next().and_then(|found| found.get(0));
            let link = link.filter(|all| all.as_str() == words && !words.starts_with('!'));
            let said = link.map(|_| match self.links.every(words, node).first() {
                Some(link) if link.node == node => About::Page,
                Some(link) => About::Doc(link.node),
                None => About::Unknown,
            });
            found.push((line, heading[1].len(), said));
        }
        found
    }

    /// Says what each paragraph of `clauses` is about that its opening does
    /// not say: what the nearest entry of a list says that it is set in
    /// under, or else what the nearest heading over it says, whose section
    /// it is in. An entry or a heading that says nothing is passed over.
    fn stand_over(clauses: &mut [Clauses<'_, '_>], headings: &[Heading]) {
        let mut headings = headings.iter().peekable();
        let mut over: Vec<(usize, Option<About>)> = Vec::new();
        let mut entries: Vec<(bool, usize, Option<About>)> = Vec::new();
        for paragraph in clauses {
            let Some(&(_, number, first)) = paragraph.of.lines.first() else {
                continue;
            };
            while let Some(&(_, level, said)) = headings.next_if(|heading| heading.0 < number) {
                // A heading ends the sections of its level and under it,
                // and every list.
                over.retain(|open| open.0 < level);
                over.push((level, said));
                entries.clear();
            }
            // A line that is set in no further than an entry is not under
            // the entry, and a quote has its own lists.
            let (quoted, indent, entry) = standing(first);
            entries.retain(|open| open.0 == quoted && open.1 < indent);
            if paragraph.said.is_none() {
                let listed = entries.iter().rev().find_map(|open| open.2);
                let headed = || over.iter().rev().find_map(|open| open.1);
                paragraph.about = listed.or_else(headed).unwrap_or(About::Page);
            }
            if entry {
                entries.push((quoted, indent, paragraph.said));
            }
        }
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
        let prose = prose_lines(numbered.iter().copied());
        let joined = paragraphs(&prose).into_iter();
        let joined: Vec<Paragraph<'_>> = joined.map(|lines| self.paragraph(node, &lines)).collect();
        let linking = prose.iter().filter(|line| line.text.contains('['));
        let linking = linking.map(|line| Line {
            number: line.line,
            text: line.text,
            links: self.links.links(line.text, node),
        });
        let linking: Vec<Line<'_>> = linking.filter(|line| !line.links.is_empty()).collect();
        let cited = web_addresses(self.beside.citations(&doc.id));
        let mut found = self.unstated(&doc.id, &numbered, &linking, &cited);
        found.extend(self.undeclared(node, &numbered, &joined));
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
        cited: &[Address],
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
                alike: Vec::new(),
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
    fn undeclared(
        &self,
        node: NodeIndex,
        numbered: &[(usize, &str)],
        joined: &[Paragraph<'_>],
    ) -> Vec<Conflict> {
        let Some(doc) = self.graph.at_node(node).filter(|_| !self.types.is_empty()) else {
            return Vec::new();
        };
        // The name that every answer has for the document: its title, or
        // the name of its file.
        let titled = titled(doc.name());
        let clauses = joined.iter();
        let mut clauses: Vec<Clauses<'_, '_>> = clauses
            .map(|of| Clauses::new(of, doc.name(), &self.types))
            .collect();
        Self::stand_over(&mut clauses, &self.headings(node, numbered));
        // For each document a statement is about, and each target, the first
        // sentence that states each type.
        let mut stated: Stated = BTreeMap::new();
        for paragraph in &clauses {
            let mut seen = HashSet::new();
            let targets = paragraph.of.links.iter().map(|link| link.node);
            let targets = targets.filter(|&to| seen.insert(to));
            let named = targets.flat_map(|to| (0..self.types.len()).map(move |alike| (to, alike)));
            let read = named.filter_map(|(target, alike)| {
                let kind = self.types.get(alike)?;
                let (by, from, to) = paragraph.states(kind, titled.as_ref(), target)?;
                let by = match by {
                    // What a document is to itself states nothing.
                    By::Named(named) if named == target => return None,
                    // The target is not what the pronoun may mean.
                    By::Either(named) if named == target => By::Page,
                    by => by,
                };
                Some(((by, target), alike, paragraph.of.lines(from, to)))
            });
            for (of, alike, lines) in read {
                let types = stated.entry(of).or_default();
                let known = types.iter().any(|(known, _)| *known == alike);
                types.extend((!known).then_some((alike, lines)));
            }
        }
        let found = stated.into_iter().filter_map(|((by, target), mut types)| {
            // Two types for one target state nothing. Types that a sentence
            // has in the same words are one.
            let (alike, (line, text)) = types.pop().filter(|_| types.is_empty())?;
            let kind = self.types.get(alike)?;
            let group = &kind.names;
            // The documents that the statement may be about. It is borne
            // out when one of them declares the type, so what they declare
            // is taken together.
            let (about, candidates) = match by {
                By::Page => (None, vec![node]),
                By::Named(named) => (Some(named), vec![named]),
                By::Either(named) => (None, vec![node, named]),
            };
            let declared = candidates.iter().flat_map(|&from| {
                let types = self.graph.declared_at(from, target, self.include_expired);
                types.into_iter().map(|declared| kebab(&declared))
            });
            let declared: BTreeSet<String> = declared.collect();
            // The most general type is borne out by any relationship.
            let general = kind.general && !declared.is_empty();
            if general || group.iter().any(|name| declared.contains(name)) {
                return None;
            }
            let kind = if declared.is_empty() {
                ConflictKind::RelationshipNotDeclared
            } else {
                ConflictKind::RelationshipDiffers
            };
            let id_of = |node| self.graph.at_node(node).map(|doc| doc.id.clone());
            let (first, rest) = group.split_first()?;
            Some(Conflict {
                kind,
                id: Some(doc.id.clone()),
                docs: Vec::new(),
                line: Some(line),
                text,
                missing: Vec::new(),
                sources: Vec::new(),
                outside: Vec::new(),
                edge_type: Some(first.clone()),
                alike: rest.to_vec(),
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
///
/// Each has the address as it is compared, and then as it is shown: as the
/// citation has it, or as the text does.
fn mismatched(
    numbered: &[(usize, &str)],
    cited: &[Address],
) -> Vec<(ConflictKind, String, String)> {
    if cited.is_empty() {
        return Vec::new();
    }
    // The Relationships section mirrors the frontmatter, down to the next
    // heading of its level or above; the rest, a Citations section too, is
    // the text. A line of fenced code is no heading.
    let (mut fenced, mut mirror) = (false, 0);
    let text = numbered.iter().map(|&(_, text)| text).filter(|text| {
        if FENCE.is_match(text) {
            fenced = !fenced;
            return mirror == 0;
        }
        if let Some(heading) = HEADING.all(text).next().filter(|_| !fenced) {
            let level = heading[1].len();
            if heading[2].trim() == "Relationships" {
                mirror = level;
            } else if level <= mirror {
                mirror = 0;
            }
        }
        mirror == 0
    });
    let linked = text_urls(text);
    let unlinked = cited
        .iter()
        .filter(|url| !linked.iter().any(|seen| url.is(&seen.key)));
    let unlinked = unlinked.map(|url| {
        let kind = ConflictKind::CitationNotLinked;
        (kind, url.key.clone(), url.whole.clone())
    });
    let unlisted = linked
        .iter()
        .filter(|url| !cited.iter().any(|c| c.is(&url.key)));
    let unlisted = unlisted.map(|url| {
        let kind = ConflictKind::CitationNotListed;
        (kind, url.key.clone(), url.shown.clone())
    });
    unlinked.chain(unlisted).collect()
}

impl Graph {
    /// The conflicts that `query` asks for. Those of lines come first, by the
    /// path of their document, then by line, then by kind. Those of
    /// citations follow, one for each kind and web address with the documents
    /// it is a conflict of, by kind, then by address.
    pub fn conflicts(&self, texts: &Texts, beside: &Beside, query: &ConflictQuery) -> Conflicts {
        let mut reader = Reader::new(self, texts, beside, query.include_expired);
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
        // By kind and by the address as it is compared: the address as the
        // first document has it, and the documents.
        let mut shared: HashMap<(ConflictKind, String), (String, Vec<NodeIndex>)> = HashMap::new();
        for &node in &nodes {
            let read = reader.read(node);
            lines += read.lines;
            found.extend(read.found);
            for (kind, key, shown) in read.addresses {
                let of = shared.entry((kind, key)).or_insert((shown, Vec::new()));
                of.1.push(node);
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
        let shared = shared.into_iter();
        let mut shared: Vec<((ConflictKind, String), Vec<NodeIndex>)> = shared
            .map(|((kind, _), (shown, nodes))| ((kind, shown), nodes))
            .collect();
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
                alike: Vec::new(),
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
            &DESTINATION,
            &LABEL_END,
            &VERB,
            &LEAD_ENTRY,
            &FENCE,
            &INLINE_CODE,
            &COMMENT,
            &HEADING,
            &LIST_ENTRY,
            &QUOTE,
            &ISO_DATE,
            &TAG,
            &TAG_ENTRY,
            &IN_PARENTHESES,
            &NEGATION,
            &CLAUSE_END,
            &LEAD_MARKS,
            &SPACES,
            &OBJECT_GAP,
            &ASIDE,
            &ANY_LINK,
            &PRONOUN,
            &AUXILIARIES,
            &WHICH,
            &WHICH_GAP,
            &OPENING,
        ];
        assert!(all.iter().all(|pattern| pattern.is_readable()));
        for name in [
            "Dry (Scrape) Cleaning+",
            "Pattern: Retry",
            "a|b [c] \\d",
            "C++ ^$ {2}.",
        ] {
            assert!(titled(name).is_some_and(|p| p.is_readable()), "{name}");
        }
        assert!(titled("").is_none() && titled("  ").is_none() && titled("(*)").is_none());
        for name in ["flows-to", "bounded-by", "farm:breeds_with", "uses"] {
            let read = phrase(name).map(|source| Pattern::new(&source));
            assert!(read.is_some_and(|p| p.is_readable()), "{name}");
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
        let reads = |name: &str, text: &str| {
            let read = phrase(name).map(|source| Pattern::new(&source));
            read.is_some_and(|p| p.is_match(text))
        };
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
    fn the_own_form_of_a_type_is_its_words_and_no_other_form() {
        let names = [
            "uses",
            "conflicts-with",
            "farm:part_of",
            "flow-to",
            "flows-to",
        ];
        let groups = alike(names.iter().map(ToString::to_string));
        let own = |text: &str| groups.iter().any(|group| group.own.is_match(text));
        for text in [
            "Uses",
            "conflicts with",
            "Conflicts-with",
            "part of",
            "flow to",
            "Flows  to",
        ] {
            assert!(own(text), "{text}");
        }
        for text in [
            "Use",
            "Using",
            "Used",
            "Conflict with",
            "Parts of",
            "Flowing to",
            "uses a",
        ] {
            assert!(!own(text), "{text}");
        }
        assert!(groups.iter().all(|group| !group.general));
        let general = [
            "farm:relates-to",
            "RelatedTo",
            "relating_to",
            "relates-to-all",
        ];
        let groups = alike(general.iter().map(|name| kebab(name)));
        let which: Vec<bool> = groups.iter().map(|group| group.general).collect();
        assert_eq!(which, [true, false]);
    }

    #[test]
    fn an_address_is_compared_without_host_case_and_section() {
        for (written, compared) in [
            (
                "HTTPS://GitHub.COM/Org/Repo#Top",
                "https://github.com/Org/Repo",
            ),
            ("https://example.test/a/#b", "https://example.test/a"),
            ("https://Example.test?Q=A#b", "https://example.test?Q=A"),
            (
                "https://example.test/a_(b)#c).",
                "https://example.test/a_(b)",
            ),
        ] {
            assert_eq!(key(written), compared);
        }
        for (text, address) in [
            ("https://example.test/a)|", "https://example.test/a"),
            (
                "https://example.test/a_(b)) and",
                "https://example.test/a_(b)",
            ),
            ("https://example.test/a \"T\")", "https://example.test/a"),
            ("https://example.test/a>)", "https://example.test/a"),
            ("https://example.test/a", "https://example.test/a"),
        ] {
            assert_eq!(destination(text), address);
        }
    }

    #[test]
    fn types_that_a_sentence_has_in_the_same_words_are_together() {
        let names = [
            "uses",
            "relates-to",
            "farm:uses",
            "x-2",
            "related-to",
            "flows-to",
        ];
        let groups = alike(names.iter().map(ToString::to_string));
        let groups: Vec<Vec<&str>> = groups
            .iter()
            .map(|group| group.names.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(
            groups,
            [
                vec!["farm:uses", "uses"],
                vec!["flows-to"],
                vec!["related-to", "relates-to"]
            ]
        );
    }

    #[test]
    fn a_paragraph_is_lines_that_follow_each_other_in_one_block() {
        let joined = |text: &str| {
            let lines = prose_lines((1..).zip(text.split('\n')));
            let all = paragraphs(&lines).into_iter();
            all.map(|lines| lines.len()).collect::<Vec<_>>()
        };
        assert_eq!(joined("a\nb\n\nc"), [2, 1]);
        // A line right after a list entry belongs to it, set in or not.
        assert_eq!(joined("a\n- b\n  c\nd\n- e\n\n  f"), [1, 3, 1, 1]);
        assert_eq!(joined("> a\n> b\nc\n| d |\n| e |\nf"), [2, 1, 1, 1, 1]);
        assert_eq!(joined("> - a\n>   b\n> c\n1. d\n\te"), [3, 2]);
        assert_eq!(joined("> a\n>\n> b\n> c\n> \n>d"), [1, 1, 2, 1, 1]);
        assert_eq!(joined("a\n# B\nc\n```\nd\n```\ne"), [1, 1, 1]);
    }

    #[test]
    fn a_line_opens_with_a_link_after_marks_only() {
        for before in ["", "- ", "  * **", "3. _", "| ", "| - "] {
            assert!(OPENING.is_match(before), "{before:?}");
        }
        for before in ["- [x] ", "> ", "> > 1. [ ] **", "> [!note]- ", ">- "] {
            assert!(OPENING.is_match(before), "{before:?}");
        }
        for before in ["See ", "- [y] ", "> a ", "| a | ", "- [x]"] {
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
        let listed = web_addresses(&[Citation {
            url: "HTTPS://example.test/console".to_string(),
            title: None,
            role: None,
            citation_type: None,
            relevance: None,
        }]);
        let defined = outside_sources(&lines, &listed);
        assert_eq!(defined.keys().collect::<Vec<_>>(), ["P-S23"]);
    }
}
