<p align="center">
  <img src=".github/social-preview.png" width="860"
       alt="mif-retrieval, hybrid and graph retrieval over MIF documents. The chevron-M mark and
            wordmark on a dark field, the promise Index. Search. Connect. Check., and what it
            does — hybrid search, typed graph, claim checks, MCP server — as machine-cyan and
            human-amber chips.">
</p>

# mif-retrieval

<!-- Badges -->
[![CI](https://github.com/modeled-information-format/mif-retrieval/actions/workflows/ci.yml/badge.svg)](https://github.com/modeled-information-format/mif-retrieval/actions/workflows/ci.yml)
[![Quality gates](https://github.com/modeled-information-format/mif-retrieval/actions/workflows/quality-gates.yml/badge.svg)](https://github.com/modeled-information-format/mif-retrieval/actions/workflows/quality-gates.yml)
[![Docs](https://github.com/modeled-information-format/mif-retrieval/actions/workflows/deploy.yml/badge.svg)](https://modeled-information-format.github.io/mif-retrieval/)
[![Rust Version](https://img.shields.io/badge/rust-1.95%2B-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT-green)](https://github.com/modeled-information-format/mif-retrieval/blob/main/LICENSE)
[![Clippy](https://img.shields.io/badge/linting-clippy-orange?logo=rust&logoColor=white)](https://github.com/rust-lang/rust-clippy)
[![cargo-deny](https://img.shields.io/badge/security-cargo--deny-blue?logo=rust&logoColor=white)](https://github.com/EmbarkStudios/cargo-deny)
[![Dependabot](https://img.shields.io/badge/dependabot-enabled-025e8c?logo=dependabot)](https://docs.github.com/en/code-security/dependabot)

Hybrid and graph retrieval over [Modeled Information Format (MIF)](https://mif-spec.dev)
documents:
one derived index, one retrieval pipeline, and one store trait, from a laptop
to an enterprise.

The Markdown documents stay the only source of truth. `mif-retrieval` builds a
SQLite index from what they declare (text, typed relationships, entities,
validity, provenance, and citations) and answers queries with hybrid lexical
and dense retrieval, an optional personalized PageRank stage over the authored
graph, reranking, and claim checks. It serves eleven typed tools over the Model
Context Protocol. Graph stages are adopted per question type only where they
beat the hybrid baseline on a gold set generated from the documents' own typed
edges.

Documentation: <https://modeled-information-format.github.io/mif-retrieval/>.
Start with [Index a folder and ask it](docs/tutorials/first-index-and-question.md).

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
which ended D32). Work reaches `main` through pull requests, and the
documentation is published to GitHub Pages from `main` (D68). From release
0.1.0 the program is published on GitHub Releases. No crate is published.

| Spec set | Requirements | Design | Tasks |
| --- | --- | --- | --- |
| Working concept | [23 requirements](docs/specs/graph-rag/requirements.md) | [Design](docs/specs/graph-rag/design.md) | [Phases 0 to 4](docs/specs/graph-rag/tasks.md) |
| Team and enterprise scale | [12 requirements](docs/specs/graph-rag-scale/requirements.md) | [Design](docs/specs/graph-rag-scale/design.md) | [Phases S0 to S3](docs/specs/graph-rag-scale/tasks.md) |

## Install

From release 0.1.0, download the program for your platform from the
[GitHub releases](https://github.com/modeled-information-format/mif-retrieval/releases).
The files are named `mif-retrieval-<version>-<platform>`, where the platform
is `linux-amd64`, `linux-arm64`, `macos-arm64`, `macos-amd64`, or
`windows-amd64` (with `.exe`). Verify the file before you run it:

```sh
gh attestation verify <file> --repo modeled-information-format/mif-retrieval
```

Or build from this checkout with Rust 1.95 or later and
[`just`](https://just.systems):

```sh
just hooks    # run the gates from Git's commit and merge hooks
just check    # every gate
cargo install --path crates/mif-retrieval-cli
```

Nothing is on crates.io, so `cargo install mif-retrieval-cli` does not work.

## Usage

[Command line](docs/reference/cli.md) has every command with every option, and
[MCP server](docs/reference/mcp-server.md) the tools that `serve` offers.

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

## Documentation

| Read | For |
| --- | --- |
| [Index a folder and ask it](docs/tutorials/first-index-and-question.md) | A first run, on the invented seed library in `fixtures/` |
| [Run the concept](docs/tutorials/run-the-concept.md) | The whole use case, from a release to answers |
| [Connect an agent](docs/how-to/connect-an-agent.md) | Serving an index over the Model Context Protocol |
| [Command line](docs/reference/cli.md) and [MCP server](docs/reference/mcp-server.md) | Every command, option, tool, and argument |
| [Architecture](docs/explanation/architecture.md) | Why it is built this way |
| [All documentation](docs/README.md) | The index, by Diátaxis kind |

## Development

```sh
just check             # every gate: fmt, clippy, tests, docs, cargo deny, fast evaluation
just test-single NAME  # one test
just docs-site         # build the documentation site and check its links
just docs-reference    # write the two generated reference pages again
```

`ci.yml`, `quality-gates.yml`, and `style-gate.yml` run on every pull request,
and `deploy.yml` publishes the documentation from `main`;
[Quality gates and workflows](docs/reference/gates.md) lists what each does.
[`AGENTS.md`](AGENTS.md) holds the rules of the repository.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md). The
organization's [Code of Conduct](https://github.com/modeled-information-format/.github/blob/main/CODE_OF_CONDUCT.md)
applies.

## Relation to other MIF tools

| Repository | Relation |
| --- | --- |
| [`mif-rs`](https://github.com/modeled-information-format/mif-rs) | Supplies parsing, projection, ontology resolution, validation, passage splitting, and problem details, consumed from crates.io |
| [`mif-release`](https://github.com/modeled-information-format/mif-release) | Releases feed the index through a `retrieval-index` loader |
| [`MIF`](https://github.com/modeled-information-format/MIF) | The specification; the plan proposes five additive changes |

More of the ecosystem is at the
[organization's site](https://modeled-information-format.github.io/) and in its
[documentation](https://modeled-information-format.github.io/docs/).

## License

MIT. See [LICENSE](LICENSE).
