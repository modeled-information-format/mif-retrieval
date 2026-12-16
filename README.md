# mif-retrieval

Hybrid and graph retrieval over Modeled Information Format (MIF) documents:
one derived index, one retrieval pipeline, and one store trait, from a laptop
to an enterprise.

The Markdown documents stay the only source of truth. `mif-retrieval` builds a
SQLite index from what they declare (text, typed relationships, entities,
validity, provenance, and citations) and answers queries with hybrid lexical
and dense retrieval, an optional personalized PageRank stage over the authored
graph, reranking, and claim checks. It serves eight typed tools over the Model
Context Protocol. Graph stages are adopted per question type only where they
beat the hybrid baseline on a gold set generated from the documents' own typed
edges.

## Status

Planning. No code yet. The development plan is a Kiro spec set:

| Document | Holds |
| --- | --- |
| [Requirements](docs/specs/graph-rag/requirements.md) | 25 numbered requirements with EARS acceptance criteria |
| [Design](docs/specs/graph-rag/design.md) | The decision log, crates, schema, algorithms, tiers, evaluation, and upstream changes |
| [Tasks](docs/specs/graph-rag/tasks.md) | Phases 0 to 6, each ending in a gate |

## Relation to other MIF tools

| Repository | Relation |
| --- | --- |
| [`mif-rs`](https://github.com/modeled-information-format/mif-rs) | Supplies parsing, projection, ontology resolution, validation, passage splitting, and problem details, consumed from crates.io |
| [`mif-release`](https://github.com/modeled-information-format/mif-release) | Releases feed the enterprise index through a `retrieval-index` loader |
| [`MIF`](https://github.com/modeled-information-format/MIF) | The specification; the plan proposes five additive changes |

## License

MIT. See [LICENSE](LICENSE).
