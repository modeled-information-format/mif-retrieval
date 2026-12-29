# AGENTS.md

Guidance for coding agents in this repository.

**The code moved to [`mif-rs`](https://github.com/modeled-information-format/mif-rs).**
Make every change to retrieval there. Here only the redirect site in `site/`
may still change, until this repository is archived.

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
| `docs/` | The documentation before the move, by Diátaxis kind |
| `site/` | The redirect pages that lead the old site's addresses to `mif-rs`, served on GitHub Pages |

## Rules

- **Public, and no release without the owner's yes.** The repository is on GitHub and public
  since 2026-12-18 (design decision D67, which ended D32). Work goes to `main`
  through a pull request, never by a direct push. The documentation site is
  published from `main` to GitHub Pages (D68). No tag, release or crate is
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
- **Never commit to `main`.** Work on a branch in a worktree, pass
  `just check`, and open a pull request; a reviewed pull request is the only
  way in (design decision D68).
- **No credentials** in the repository, configuration, fixtures, or reports.
- **No real cloud calls** in tests.
- **No real content in fixtures.** Everything under `fixtures/` is invented.
- **Naming.** Write "Amazon Bedrock" in full, never "Bedrock" alone.
- **String order** is UTF-16 code units through `cmp_utf16` wherever the design
  gives a normative order (D18).
- **Date-times.** One without a time zone is read as UTC in an argument of a
  command or a tool. In a MIF field of a document it makes the document
  invalid, and `index` skips and reports it (D18). A date alone is valid in both.

## Gates

`just check` runs formatting, clippy (pedantic, nursery, cargo; `-D warnings`),
tests, the documentation build, `cargo deny`, and the fast evaluation. Run
`just hooks` once per clone so Git runs the gates too. `just --list` shows the
rest; a recipe whose task is not done yet says so and fails, except `eval-ci`,
which reports that it was skipped.

`just check` and CI load no search model, so they cannot find that one now
computes other vectors, counts other tokens, or splits documents otherwise. Run
`just test-models` by hand whenever the version of a `mif-*` crate or of candle
changes, and before the pull request.

`just docs-site` builds the redirect pages and checks that each old address has
one and that every target answers. After a
change to a command, an option, or a tool of the server, run
`just docs-reference` and commit the two reference pages it writes; do not
edit them by hand. A page under `docs/` starts with `title` and `description`
front matter and links to other pages by file (`../reference/cli.md`).

No `unwrap`, `expect`, or `panic!` in library code; no `#[allow]` there to
silence a lint; doc comments on every public item; `unsafe` forbidden.
