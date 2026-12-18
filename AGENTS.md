# AGENTS.md

Guidance for coding agents in this repository.

## What this is

`mif-retrieval`: a Rust workspace (edition 2024, MSRV 1.95) that builds one
SQLite index from MIF documents and answers queries with hybrid and graph
retrieval. Read `README.md`, then the concept spec set under
`docs/specs/graph-rag/`: `requirements.md`, `design.md` (with the owner's
decision log), and `tasks.md`. Work follows `tasks.md` from top to bottom; a
phase whose gate fails does not start the next one.

## Layout

| Path | Holds |
|---|---|
| `crates/mif-retrieval-core` | Shared types, kebab-case normalization, target resolution, the edge reader |
| `crates/mif-retrieval-models` | Search models: embedders and rerankers, which score text and generate none |
| `crates/mif-retrieval-ingest` | Documents to index rows |
| `crates/mif-retrieval-store` | The SQLite index |
| `crates/mif-retrieval-graph` | Traversal and personalized PageRank |
| `crates/mif-retrieval-pipeline` | The query pipeline |
| `crates/mif-retrieval-mcp` | The MCP server |
| `crates/mif-retrieval-eval` | The evaluation harness |
| `crates/mif-retrieval-cli` | The `mif-retrieval` binary |
| `docs/specs/` | The concept and scale spec sets |

## Rules

- **Public, and nothing published.** The repository is on GitHub and public
  since 2026-12-18 (design decision D67, which ended D32). Work goes to `main`
  through a pull request, never by a direct push. No tag, release or crate is
  published without the owner's explicit yes to that action.
- **Done means merged.** A task is ticked only when its work is on `main` of
  the repository it belongs to, and does what the task says. A gate is ticked
  only on the owner's decision.
- **Interfaces first.** A schema, trait, or tool is in `design.md` before it is
  in code. A change to a decision in the decision log needs a new recorded
  owner decision.
- **Never reimplement `mif-rs`.** Parsing, projection, ontology resolution,
  validation, passage splitting, and problem details come from the published
  `mif-*` crates. No Git or path dependencies on `mif-rs`.
- **Never commit to `main`** except by a `git merge --no-ff` of a reviewed
  branch that passed `just check`. Work in a worktree.
- **No credentials** in the repository, configuration, fixtures, or reports.
- **No real cloud calls** in tests.
- **No real content in fixtures.** Everything under `fixtures/` is invented.
- **Naming.** Write "Amazon Bedrock" in full, never "Bedrock" alone.
- **String order** is UTF-16 code units through `cmp_utf16` wherever the design
  gives a normative order, and naive date-times are UTC (D18).

## Gates

`just check` runs formatting, clippy (pedantic, nursery, cargo; `-D warnings`),
tests, the documentation build, `cargo deny`, and the fast evaluation. Run
`just hooks` once per clone so Git runs the gates too. `just --list` shows the
rest; a recipe whose task is not done yet says so and fails, except `eval-ci`,
which reports that it was skipped.

No `unwrap`, `expect`, or `panic!` in library code; no `#[allow]` there to
silence a lint; doc comments on every public item; `unsafe` forbidden.
