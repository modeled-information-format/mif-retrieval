---
diataxis_type: reference
title: Parity with the Obsidian plugin
description: What mif-retrieval's graph answers share with the Obsidian plugin's, how that is checked, and every intended difference.
---

# Parity with the Obsidian plugin

The graph tools of `mif-retrieval` are ports of those of the MIF Obsidian
plugin, at the commit in `eval/plugin.lock` (Requirement 7.5). This page lists
how that is checked and every difference that is intended. A difference that is
not listed here is a defect.

## Checks

| Check | Where | Runs in |
|---|---|---|
| The plugin's expectations of traversal, graph tools, validity, relationships, dependents, and conflicts, over the same notes | `crates/mif-retrieval-graph/tests/parity/` | `just check` |
| The plugin's golden tables for relationship types and decay curves | `crates/mif-retrieval-core/tests/data/` | `just check` |
| The answers of both servers to the same questions over the `design-patterns-for-ai` commit in `eval/gold.lock` | `eval/parity/compare.mjs` | `just eval-full` |

`compare.mjs` asks about every document: its relationships to depth 1, 2, and 3,
its neighborhood to depth 1 and 2, its shortest paths to three others, the three
set operations with one other, and what changed. It compares the sets of nodes,
relationships, and paths, the totals, the standings, and the orders that the
design makes normative, and it fails on any difference. At the pinned commits,
over 197 documents:

| Answers | Asked | The same | Cut short by the plugin |
|---|---|---|---|
| Relationships | 1,773 | 1,773 | 0 |
| Neighborhoods | 1,182 | 910 | 272 |
| Shortest paths | 1,182 | 1,182 | 0 |
| Changes | 2 | 2 | 0 |

The plugin cuts an answer at 25,000 characters, so 272 neighborhoods of up to 60
documents cannot be compared. The same neighborhoods of up to 15 documents are
among the 910.

## Differences in reading

| Subject | The plugin | mif-retrieval | Why |
|---|---|---|---|
| A date-time without a zone | Local time of the device | Coordinated Universal Time | The answer must not depend on the machine (D18) |
| Ties between changes at one time | `localeCompare` | UTF-16 code units | As above (D18) |
| Access reinforcement kept on the device | Slows decay | Not used | The index has no device (D18) |
| Small letters in titles | JavaScript's `toLowerCase` | Rust's `to_lowercase` | They differ for a few characters, such as `İ`. `compare.mjs` lists titles that hold one; the pinned corpus has none |
| A relationship written as a link in the body | Not followed | Followed, where no relationship in the frontmatter has the same target | Requirement 7; the corpora write both |
| A document that declares `superseded-by` | Not superseded by it | Superseded | The inverse is derived |
| A relationship with `validFrom` or `validUntil` of its own | Always followed | Hidden outside its window | Requirement 9 |
| A document without a valid identifier | Found by path | Left out of the index, and reported | Every row is keyed by identifier |
| A document that the reader may not see | No such notion | Read as a target that does not exist | Requirement 11 |

## Kept as they are

Two answers of the plugin may surprise, and are the same here. The counts of a
document's relationships, which `counts_only` adds up, cover every relationship
it has, whatever the filters and the instant: they show what else is there. And
`path_to` finds no way to a document that does not hold, unless
`include_expired` is given, while `find_path` finds one to either end named.

## Differences in answers

| Subject | The plugin | mif-retrieval | Why |
|---|---|---|---|
| An answer that is too long | Gives fewer nodes or rows until it fits in 25,000 characters | Gives what `limit` asks for, and pages with `offset` | An answer depends on the question alone |
| The inputs `detail` and `response_format` | Offered | Left out | Every answer is structured |
| The order of a listing | By declaration | By hop, type, direction, and target, with incoming relationships by the path of the source | It does not change when a document is edited |
| The relationship shown for each document of a set operation | The first declared | The first in the order above | As above |
| A start that does not hold | Counted among those left out once a relationship leads back to it | Not counted, as the answer shows it | The count says what is missing |
| A search that only expired documents match | Counts them | Counts them, and does not list them | The same rule for every mode |
| A dated or numbered sentence that is marked "(computed)" | Not checked | Checked | Requirement 10.3 has no exemption |

## Claim checks

`mif_retrieval_check_claims` holds a draft answer to the documents it cites. It
has the plugin's rules for what a figure and a date are and for when a document
states one, and the expectations of `tests/claims.test.ts` about them are
transcribed beside the code (`claims.rs` and `stated.rs` in
`crates/mif-retrieval-graph/src/`) and in `tests/parity/dependents.rs`.

`mif_retrieval_find_conflicts` holds a document to itself and to the documents
it links (design decision D69). It carries the three groups of that file that
are about an author's bundle and not about an answer: lines that rest on an
outside source named by tag, citations that the text and the frontmatter
disagree on, and the relationship that a text states. Every case and every
assertion of the three groups is transcribed in
`crates/mif-retrieval-graph/tests/parity/conflicts.rs`, with these differences:

| Subject | The plugin | mif-retrieval | Why |
|---|---|---|---|
| The number of a line | Counted in the body, from 0 | Counted in the document's file, from 1 | As every other answer here gives it |
| Problems and unverifiable lines | Two lists of a report | One list, with `unverifiable` as a kind | One answer in pages; an unverifiable line still takes the place of its problem |
| When figures and dates are checked | On request | On request, as in the plugin: when `kinds` names `figure`, `date`, or `unverifiable`. The answer counts in `left_out` what it did not show | Most such lines hold the author's own figures. The transcribed cases ask for those kinds |
| What a linked document states | Its body and every field of its frontmatter | Its text, title, summary, dates, and the titles of its citations | The rule of `check_claims`, which reads the index |
| A line that is marked "(computed)" | Its figures are not checked | Checked | The same rule as for an answer; Requirement 10.3 has no exemption |
| The relationship types that a text may state | Those that the ontology offers for the pair of documents | Those that the graph knows, in kebab form | The index holds the types in use, not the ontology's pairs |
| A stated relationship | Returned for one document and one target, to propose a type | Reported when it is not declared: `relationship-not-declared`, or `relationship-differs` with the declared types | The check is of a bundle that is written, not of a link being made |
| A line that opens with a link to another document | A type that starts a clause states a relationship of the document the line is in; nothing is stated when the link itself is the subject | States a relationship of the document it names, also when the link itself is the subject, and is held to what that one declares; the conflict has `about` | An entry of a list of documents says what each of them does. In the transcribed case "[[ledger]] flows to [[billing]]" the ledger declares that, so the case still expects nothing, of the page or of the ledger |
| "It" or "this rule" as the subject, after a link to another document in the paragraph | The document the line is in | That document or the last document linked before the pronoun: a conflict only when neither declares the stated type, with both in `candidates`. A real conflict is missed when the one that was not meant declares the same relationship to the same target | The words do not tell "P40 is evidence. It builds on P38" from "This pattern extends P01. It builds on P04". The rule that the pronoun means the nearest document was tried on a real bundle on 2026-12-18, gave four false reports, and was replaced. The transcribed cases with a pronoun have no link before it, mean the page, and pass unchanged |
| A line that opens with a link to no document that may be seen: a broken link, a link to somewhere outside, a link to a hidden document | A type that starts a clause states a relationship of the document the line is in | A clause without a subject states nothing, and so does a pronoun unless a link to a document comes before it; a clause whose subject is the document's name is of the document | The entry is about something that is not known here, as an entry that opens with a link to a document is about that document |
| "Which" before a type: "[[ledger]], which flows to [[billing]]" | ", which" ends a clause, so the type starts one and states a relationship of the document the line is in | A statement of the document linked right before "which", held to what that one declares, with `about`; nothing is stated when no link to a document that may be seen stands right before it | On a real bundle on 2026-12-18 all three such sentences were about the linked document and none about the page |
| The end of a clause of "which": "[[A]], [[B]], and [[X]], which supersedes [[C]], and [[D]]" | Not read | The clause ends at the first comma after the type that is not in parentheses, in a list or not; targets that "and" or "or" joins with no comma are read. In "[[X]], which supersedes [[A]], [[B]], and [[C]]" only A is read, and B and C are not checked | A comma may close the clause or part two targets, the words do not say which, and a wrong report is worse than one that is missed. The owner refused a false report as a limit on 2026-12-18 |
| A link after a comma that words follow, in any other clause: "Flows to [[a]], [[b]] holds the rest" | A target, when only joining words stand before it | No target; nor is what follows a link with a colon in the middle of a paragraph ("..., [[b]]: bounded by [[c]]") read as said of the document the paragraph opens with. A list of targets is otherwise read whole | The link may be the subject of a clause of its own |
| Quote marks, the head of a callout, or a task box before the link that a line opens with ("> - [[ledger]]: a store. Uses [[billing]].", "- [x] [[ledger]]: ...") | Words before the link, so the line is about the document it is in | Marks, as the marker of a list entry is: the line is about the document it names | A list in a quote or a list of tasks is a list |
| A list entry that is set in under an entry that opens with a link, and the text under a heading that is one link (`## [[ledger]]`) | A type that starts a clause states a relationship of the document the line is in | Without a subject of its own, a statement of the linked document above it, with `about`; nothing is stated when that link is to no document that may be seen. A paragraph that is set in under an entry is of the entry too | The owner's decision D69 of 2026-12-18: "The linked document above it" |
| A paragraph that opens with a label of other words than the name of the document ("- Scope: bounded by [[billing]]", "- **Gateway**: uses [[billing]]"), and a row of a table whose first cell has such words ("\| Output \| flowing to [[billing]] \|") | The type after the label, or in the cell, states a relationship of the document the line is in. Two cases of the plugin's test read so | A clause without a subject states nothing there, and so does a pronoun with no link before it. The name of the document as the label, and a label that is a relationship type ("**Flows to:**"), are read as before. The two cases of the plugin are transcribed among those that state nothing | The owner's decision D69 of 2026-12-18: "State nothing". The words do not tell "Scope:" from "Gateway:", which is no document |
| The form of a type in a clause without a subject | Any inflection: "Use [[billing]] to take the payment" states `uses` | Only the words of the type itself ("Uses"); with a subject, any form. The plugin's case "flowing to [[billing]]" in a cell states nothing here | The owner's decision D69 of 2026-12-18: "Only the type's own form". The bare form starts a step, and the "-ing" form a sentence about something else |
| "This will supersede [[billing]]" | "This will" is read as "this" with a noun, and the sentence states that the document supersedes | Nothing is stated, as for "It will" and "It may" | What may or will be is not so now |
| Links after a comma that commas, "and", or "or" join, with words after them: "flows to [[a]], [[b]], and [[c]] hold the rest" | Targets | No targets: the run is the subject of what follows. A run that ends the clause is a list of targets | The owner's decision D69 of 2026-12-18 |
| A label in the middle of a paragraph: "The door is old. Gateway: uses [[billing]]." | The type after the colon states a relationship of the document the line is in | Read as a label that opens a paragraph: other words state nothing without a subject, the name of the document is the page, and one link ("[[ledger]]: flows to [[billing]]") is held to the linked document | The owner accepts no known false report |
| A finite verb right after the target of a clause without a subject: "Conflicts with [[billing]] are common." | A statement of `conflicts-with` | Nothing is stated; with several targets, the verb after the last counts for all | The opening words were the subject of the verb |
| A line right after a list entry that is not set in | Read as a line of its own | Part of the entry, as Markdown reads it | A paragraph is joined before its sentences are read |
| A sentence over several lines | Read line by line: "This pattern does not" and, on the next line, "extend [[P01]]." state that it extends P01 | The lines of a paragraph are joined before the clauses are read; the conflict has the line where the clause starts and all of its lines. A line break that the author made (two spaces or a backslash at the end of a line) ends a clause. The check of figures and dates stays line by line | A subject or a denial on the line before belongs to the sentence |
| The document's title as the subject | The title as written, so one with a parenthesis, a colon and a space, or emphasis marks is never matched; a document without a title has none | The title read as the words before a type are, and looked for before a label or a clause end cuts them; the file's name when there is no title | "Retrieval-Augmented Generation (RAG) extends [[P01]]." has its document as subject. Every answer names a document without a title by its file |
| Two types that read the same in a sentence (`relates-to` and `related-to`, `uses` and `farm:uses`) | Two types stated for one target: nothing | One statement, borne out when any of them is declared; a conflict names the first and has the others in `alike` | The sentence does not tell them apart |
| A declared relationship that has ended | Not asked: the plugin proposes a type and holds it to no declaration | Not declared at the instant, unless `include_expired` | `find_gaps` reads an ended relationship the same way |
| The `Relationships` mirror of a citation check | Ends at the next heading of any level, and a `#` line of fenced code is a heading | Ends at the next heading of its level or above; a line of fenced code is no heading | A sub-heading under `Relationships` is still the mirror, as `prose_lines` has it |
| A cited web address | Trimmed only, so one with an apostrophe, a quote, a backtick, `]`, `<`, or `>` never equals the address that the text links, which ends at that mark; a scheme in capitals is cited and never linked | The same as one in the text when it equals it whole or as a bare address is read, the scheme in whatever case. A cited address is so also taken as linked when the text has, bare, an address that equals it up to such a mark | The text does link it. The transcribed case of an address with a parenthesis passes unchanged |
| A stated `relates-to` | Returned like any type | Borne out by any relationship that is declared to the target; a conflict only when none is, and never `relationship-differs`. So is any type that a sentence has in the same words: `related-to`, `farm:relates-to` | It is the most general type, and "relates to" is ordinary English |
| The address of a Markdown link, and a bare address before a pipe or a tilde | Read to the next whitespace or bracket, so `\|[site](https://example.test/a)\|` has the address with `)\|` | The address of a link ends where its destination ends; a bare one ends at a pipe and at a tilde too | The same page was reported twice, as cited and not linked and as linked and not cited |
| Two spellings of one address: `https://GitHub.com/org/repo` and `https://github.com/org/repo`, or a page and a section of it (`#part`) | Two addresses | One: the scheme and the host are compared in small letters and the section is left out. The path is compared as written, and the conflict has the address as cited | The owner's decision D69 of 2026-12-18: "Host case and section ignored" |
| Citation mismatches "always part of the bundle checks, as information" | A diagnostic of the bundle checks | In the answer of `find_conflicts` when no kind is asked for | There are no bundle checks here; `kinds` narrows the answer |
| A web address that several documents cite and do not link | One diagnostic for each document | One conflict for the address, with every document in `docs`, up to 50 in one conflict and the rest in the next | The same address repeated says one thing |
| The words of a diagnostic | "States 60, which no passage about the same thing in load-test states." | The fields of the answer; the `conflicts` command has words of its own | An agent reads fields |
| A document that the reader may not see | No such notion | No source and no target; a link to it is a link to nothing | Requirement 11 |
| A document that does not hold | Read | Read only with `include_expired`; as a linked source, always read | As `find_gaps` |
| Names in the tests | A person, a seller, an encyclopedia | Invented ones, of a seed library | Nothing real is in a fixture |
