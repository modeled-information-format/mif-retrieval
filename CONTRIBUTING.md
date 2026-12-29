# Contributing

**Retrieval moved to [`mif-rs`](https://github.com/modeled-information-format/mif-rs).**
Contribute there. This repository takes no more changes and will be archived.

Thank you for your interest in `mif-retrieval`.

The project is in development and follows a written plan: the spec sets under
[`docs/specs/`](docs/specs/), which hold the requirements, the design with the
owner's decision log, and the ordered task list. Read
[`AGENTS.md`](AGENTS.md) first; its rules bind people as well as coding agents.
Before a change that is not in the task list, open an issue, so that it can be
decided before it is built.

## Prerequisites

- [Rust](https://rustup.rs/) 1.95 or later, installed with `rustup`
- [`just`](https://just.systems), the task runner
- [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), for the dependency checks
- Node 24, only for the redirect pages in `site/`

## Getting started

1. Fork the repository and clone your fork:

   ```sh
   git clone https://github.com/YOUR_USERNAME/mif-retrieval.git
   cd mif-retrieval
   ```

2. Let Git run the gates from its hooks:

   ```sh
   just hooks
   ```

3. Create a branch:

   ```sh
   git switch -c feat/your-change
   ```

4. Make the change, and run every gate:

   ```sh
   just check
   ```

`just check` runs formatting, clippy (`pedantic`, `nursery`, and `cargo`, with
`-D warnings`), the tests, the documentation build, `cargo deny`, and the fast
evaluation. `just --list` shows the other recipes; `just test-single NAME`
runs one test.

## What a change must hold to

- **Interfaces first.** A schema, trait, or tool is in
  [`design.md`](docs/specs/graph-rag/design.md) before it is in code. A change
  to a decision in its decision log needs a new recorded decision of the owner.
- **`mif-rs` is not reimplemented.** Parsing, projection, ontology resolution,
  validation, passage splitting, and problem details come from the published
  `mif-*` crates.
- **Library code** has no `unwrap`, `expect`, or `panic!`, no `#[allow]` to
  silence a lint, no `unsafe`, and a doc comment on every public item.
- **Tests** make no real cloud call, and everything under `fixtures/` is
  invented.
- **No credentials** in the repository, in configuration, in fixtures, or in
  reports.

## Documentation

The pages under `docs/` follow [Diátaxis](https://diataxis.fr/) and are kept as
they were before the move. The current ones are at
<https://mif-spec.dev/mif-rs/retrieval/>.
[Build the redirect site](docs/how-to/build-the-docs-site.md) says how the old
addresses lead there. After a change to a command, an option, or a tool, run
`just docs-reference` and commit the two pages it writes.

## Commits

This project uses [Conventional Commits](https://www.conventionalcommits.org/):
`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, and `ci:`. Add what a
user would notice to `[Unreleased]` in [`CHANGELOG.md`](CHANGELOG.md).

## Pull requests

Work reaches `main` through a pull request, never by a direct push.

1. Rebase on the latest `main`.
2. `just check` passes.
3. The pull request says what changed and why, and names the task or issue.
4. The workflows pass: `CI`, `quality-gates`, and, for a change to `docs/` or
   `site/`, the build of the redirect pages with its check.

## Reporting a vulnerability

Do not open an issue. See [`SECURITY.md`](SECURITY.md).

## Conduct, support, and license

The organization's
[Code of Conduct](https://github.com/modeled-information-format/.github/blob/main/CODE_OF_CONDUCT.md)
and [support guide](https://github.com/modeled-information-format/.github/blob/main/SUPPORT.md)
apply here. Contributions are licensed under the [MIT License](LICENSE).
