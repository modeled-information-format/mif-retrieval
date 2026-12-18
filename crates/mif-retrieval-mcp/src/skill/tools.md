# One call of each tool

The documents in these calls are invented. A document is named by its
identifier (`urn:mif:...`), its path, or its title where the argument is
`concept`, `path_to`, or `similar_to`, and by its identifier everywhere else.

## mif_retrieval_search

Which rule on watering held in June 2025, and what it replaced:

```json
{"query": "watering rule", "as_of": "2025-06-15", "limit": 5}
```

What is like a document you have: `{"similar_to": "rules/watering.md"}`.

## mif_retrieval_get_concept

```json
{"concept": "rules/watering.md", "include": ["citations"]}
```

The next page of a long one, with what the answer before it gave:
`{"concept": "rules/watering.md", "offset": 19874, "revision": "5f0c6a1be2d94c77"}`.

## mif_retrieval_read_concepts

The documents behind an answer, whole, and how each is related to the rule:

```json
{"concepts": ["log/june.md", "plots/north.md"], "about": "rules/watering.md"}
```

## mif_retrieval_list_relationships

What cites the rule, up to two steps away:

```json
{"concept": "rules/watering.md", "direction": "incoming", "depth": 2}
```

What two documents share: `{"concept": ["a.md", "b.md"], "combine": "intersect"}`.

## mif_retrieval_expand_neighborhood

```json
{"id": "urn:mif:00000000-0000-4000-8000-000000000001", "depth": 1}
```

## mif_retrieval_find_path

```json
{"from": "urn:mif:00000000-0000-4000-8000-000000000001", "to": "urn:mif:00000000-0000-4000-8000-000000000002"}
```

## mif_retrieval_list_dependents

Lines elsewhere that repeat a figure about to change:

```json
{"concept": "rules/watering.md", "old_lines": ["Water 12 litres a day."]}
```

## mif_retrieval_check_claims

```json
{"answer": "The rule allows 12 litres a day.", "cited": ["urn:mif:00000000-0000-4000-8000-000000000001"]}
```

## mif_retrieval_list_changes

```json
{"since": "2025-01-01", "until": "2025-03-31"}
```

## mif_retrieval_trace_impact

What other documents say of a rule, conflicts first:

```json
{"concept": "rules/watering.md"}
```

Read the lines in their order. A `conflict` cites or names the document and
speaks of trouble. A `possible-conflict` does not link it and only shares its
terms: read it before you rest on it. `states` lines are what its dependents
say of it. Go on at `next_offset`.

## mif_retrieval_find_gaps

Rules without the relationship that nearly every rule has:

```json
{"kinds": ["missing-usual"], "entity_type": "rule"}
```

The answer has the rules it learned from the documents (`inverses`, `usual`)
with their numbers, and then the gaps. A `one-sided` or `broken-target` gap
is what the documents say. A `missing-usual` gap is a lead: say how many of
how many have the relationship, and that this one may differ for a reason.

## mif_retrieval_find_conflicts

Where the text of the documents disagrees with what they declare, cite, or
link:

```json
{}
```

`ids` reads only the documents named, by identifier; an empty list is the
same as none, and every document is read. Without `kinds` the
answer has the conflicts of citations and of relationships. A line with a
figure or a date that no document it links states is found only when `kinds`
names it, since most such lines hold the author's own figures:

```json
{"kinds": ["figure", "date", "unverifiable"], "ids": ["urn:mif:00000000-0000-4000-8000-000000000001"]}
```

`left_out` says how many conflicts of the kinds that were not asked for there
are. Say so when you report, and ask for them when the question is about
figures or dates.

Each conflict is a lead to read. A `citation-not-linked` web address (`text`)
is in the citations of each of `docs` and nowhere in its text; a
`citation-not-listed` one is in the text of each of `docs` and not in its
citations. An address of more than 50 documents is in several conflicts, one
after the other. Two addresses are the same when they differ only in the
case of the scheme and the host or in the section after `#`; the path is
compared as written, and `text` has the address as it is cited. A cited
address also counts as linked when the text has it bare up to an
apostrophe, a quote, a bracket, a pipe, or a tilde, where a bare address
ends. A `relationship-not-declared` line,
given whole, states
`type` toward `target`, to which the document it is about declares nothing;
for `relationship-differs` that document declares only `declared`. A
sentence over several lines of a paragraph is read as one: `line` is where
it starts, and `text` has all of its lines. Types that read the same in a
sentence, such as `relates-to` and `related-to`, are one statement: `type`
is the first of them, `alike` has the others, and none of them is declared.
A relationship that has ended at `as_of` is not declared, unless
`include_expired` is set. The line
is about `about` when it has one, and else about `doc`, where the line is.
`about` is the document that the paragraph opens with a link to (or a
clause in it: "[[ledger]]: flows to [[billing]]"), the one
that an entry of a list or a heading that is a link (`## [[ledger]]`) over
the paragraph names, or the one linked right before "which" ("[[ledger]],
which flows to [[billing]]"). The
clause of "which" ends at its first comma, since a comma may close the
clause or part two targets and a wrong report is worse than a missed one:
in "[[X]], which supersedes [[A]], [[B]], and [[C]]" only A is checked, so
read B and C yourself. In any other clause a list of targets is read whole,
but a link after a comma that words follow ("cured by [[a]], and [[b]] done
properly") is not checked. Some sentences are not checked at all, since a
wrong report is worse than a missed one. A clause without a subject states
a relationship only in the words of the type itself: "Uses [[billing]]" is
read, "Use [[billing]]" and "Using [[billing]]" are not. A paragraph that
opens with a label of other words than the name of the document ("Scope:
bounded by [[billing]]", "**Gateway:** uses [[billing]]"), a clause in the
middle of a paragraph that opens with such a label, and a row of a table
whose first cell has such words, state nothing without a subject. A clause
without a subject also states nothing when "is", "are", "has", "will", or
another such verb comes right after its target ("Conflicts with [[billing]]
are common"). After a comma, links with words after them are not checked
("cured by [[a]], [[b]], and [[c]] done properly" checks a only). And
a sentence of what may or will be ("This will supersede [[billing]]") states
nothing. Read such lines yourself when the question is about them. A
paragraph
that opens with a broken link, a link to somewhere outside, or a link to a
document you may not see states nothing with a clause that has no subject or
a pronoun as its subject, so a list of outside sources is not held against
the page. When the subject
is "it" or "this rule" after a link to another document, the sentence may be
about either, and the conflict has `candidates`, both of them, of which
neither declares the type: read the sentence to see which is meant. Such a
sentence is no conflict when either declares the type, so a real conflict is
missed when the one that was not meant declares the same relationship to the
same target. A stated "relates to" is a conflict only when no relationship
at all is declared to the target, whatever the type is named (`relates-to`,
`related-to`, `farm:relates-to`). A `figure` or a `date` is in a
line that links documents (`sources`), none of which states it (`missing`).
An `unverifiable` line names an outside source by a tag (`outside`, with its
web address): it is not wrong, and it cannot be checked here, so hold it to
that page. Go on at `next_offset`.

