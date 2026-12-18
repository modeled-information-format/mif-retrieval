# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Nothing is released yet: there is no tag, no release, and no crate on
crates.io. Everything the repository holds is under `[Unreleased]`.

## [Unreleased]

### Added

- The workspace of nine crates: `mif-retrieval-core`, `-models`, `-ingest`,
  `-store`, `-graph`, `-pipeline`, `-mcp`, `-eval`, and `-cli`.
- The `mif-retrieval` binary: `index`, `search`, `impact`, `connect`,
  `changes`, `gaps`, `conflicts`, `serve`, `entities`, and `eval`.
- A Model Context Protocol server over standard input and output with twelve
  read-only tools, five prompts, and the documents of the index as resources.
- `mif_retrieval_find_conflicts` and the `conflicts` command: where a
  document's text disagrees with what it declares, cites, or links. Citation
  conflicts are one for each web address, a stated relationship is held to
  the document that the sentence is about (the one a paragraph opens with a
  link to; "it" after a link may mean either document, and is a conflict
  only when neither declares it), a stated `relates-to` is borne
  out by any declared relationship, and figures and dates are checked on
  request. "Which" after a link means the linked document, and its clause
  ends at the first comma. A sentence over
  several lines is read as one, a paragraph that
  opens with a link to no document states nothing without a subject, a
  relationship that has ended is not declared, and types that read the same
  in a sentence are one. An entry of a list under an entry that opens with
  a link, and the text under a heading that is a link, are about the linked
  document above them. A clause without a subject states a relationship
  only in the words of the type itself, and states nothing under a label of
  other words than the name of the document, at the opening of a paragraph
  or in its middle, or when a verb such as "are" comes right after its
  target. Web addresses are compared
  without the case of the host and the section after `#`, and the address
  of a Markdown link ends where its destination ends.
- The evaluation harness, with gold sets generated from the documents' typed
  relationships, and the fast evaluation in `just check`.
- The two spec sets under `docs/specs/`, with the owner's decision log.
- A documentation site, built from `docs/` with Astro and Starlight in `site/`
  and published to GitHub Pages by `.github/workflows/deploy.yml`.
- Reference pages for the command line and the server, written from the
  program by `just docs-reference`.
- `CONTRIBUTING.md`, `CODEOWNERS`, Dependabot configuration, and the social
  preview image.
- The Rust gates in `.github/workflows/ci.yml`: formatting, clippy, tests on
  Linux and macOS, the minimum supported Rust version, the documentation
  build, `cargo deny`, and the fast evaluation. They take the place of a job
  that only counted TODO markers, so a pull request is now compiled and tested
  before it merges.

### Fixed

- The concept design and its task list said the server has eight tools; it has
  eleven, and both now say so.
