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

In development: the working concept, whose acceptance is open again. Indexing, hybrid and graph
search, the MCP server, and the loader for releases exist and are measured;
[Run the concept](docs/tutorials/run-the-concept.md) walks through them. The owner
accepted the concept on 2026-12-18 (decision D66). An independent audit of the
task list on the same day then found tasks that are not wholly true as written,
so the acceptance gate is open until the owner decides it again. Those tasks
are unticked in the [task list](docs/specs/graph-rag/tasks.md), each with
what was found ([the audit](docs/audits/2026-12-18-task-audit.md)). The development plan is two Kiro spec sets. The first
is the working concept, the whole use case running on one machine; the second
takes it to teams and enterprises and starts only after the concept's
acceptance passes.

The repository is public on GitHub since 2026-12-18 (design decision D67,
which ended D32). No tag, release or crate is published.

| Spec set | Requirements | Design | Tasks |
| --- | --- | --- | --- |
| Working concept | [23 requirements](docs/specs/graph-rag/requirements.md) | [Design](docs/specs/graph-rag/design.md) | [Phases 0 to 4](docs/specs/graph-rag/tasks.md) |
| Team and enterprise scale | [12 requirements](docs/specs/graph-rag-scale/requirements.md) | [Design](docs/specs/graph-rag-scale/design.md) | [Phases S0 to S3](docs/specs/graph-rag-scale/tasks.md) |

## Install

Build from this checkout with Rust 1.95 or later and
[`just`](https://just.systems):

```sh
just hooks    # run the gates from Git's commit and merge hooks
just check    # every gate
cargo install --path crates/mif-retrieval-cli
```

## Usage

| Command | Does |
| --- | --- |
| `mif-retrieval index <root>` | Brings the index of a bundle up to date and reports on it; see [Settings and folders](docs/specs/graph-rag/design.md#ingest-satisfies-requirements-1-2-16-171-18) |
| `mif-retrieval search <root> <question>` | Searches that index by words and by meaning, for what holds now or `--as-of` a date, within the scopes, namespaces and types asked for |
| `mif-retrieval impact <root> <document>` | Lists what the other documents say of one, conflicts first: what a change to it touches |
| `mif-retrieval connect <root> <document> --to <document>` | Shows how two documents are connected: the paths of relationships between them, and the lines that are about both |
| `mif-retrieval changes <root> --since <date>` | Lists what was created, changed, replaced, and ended in a period |
| `mif-retrieval gaps <root>` | Lists what the documents lack: relationships declared on one side only, targets that are no document, and what documents of a type usually have |
| `mif-retrieval serve <root> --stdio` | Serves that index to an agent over the Model Context Protocol |
| `mif-retrieval entities merges <root>` | Lists the entities that may be one, for `entities accept` and `entities unmerge` to settle |
| `mif-retrieval eval generate` | Generates a corpus's gold set from its typed edges; see [`eval/README.md`](eval/README.md) |
| `mif-retrieval eval acceptance` | Serves indexes, asks them the held-out questions over the Model Context Protocol, and reports; `just acceptance` does the whole run |
| `mif-retrieval eval review` | Records verdicts on gold items and shows whether the set is accepted |

Every command that reads an index takes `--index <file>` in place of `<root>`,
for an index that was loaded from a release. `impact`, `connect`, `changes`,
and `gaps` name a document by its identifier, path, or title, write every
line whole, and take `--limit` and `--offset` for pages and `--json` for the
answer as the server gives it.
Commands are listed here as they are added.

## Relation to other MIF tools

| Repository | Relation |
| --- | --- |
| [`mif-rs`](https://github.com/modeled-information-format/mif-rs) | Supplies parsing, projection, ontology resolution, validation, passage splitting, and problem details, consumed from crates.io |
| [`mif-release`](https://github.com/modeled-information-format/mif-release) | Releases feed the index through a `retrieval-index` loader |
| [`MIF`](https://github.com/modeled-information-format/MIF) | The specification; the plan proposes five additive changes |

## License

MIT. See [LICENSE](LICENSE).
