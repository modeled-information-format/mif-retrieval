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
