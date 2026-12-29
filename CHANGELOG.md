# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

No crate was published from this repository. The crates on crates.io come from
`mif-rs`.

## [Unreleased]

### Changed

- The code and the documentation are now part of
  [`mif-rs`](https://github.com/modeled-information-format/mif-rs). This
  repository will be archived. The site holds only redirect pages: each old
  address leads to its page under <https://mif-spec.dev/mif-rs/retrieval/>, or
  to that start page where a page was not kept.
- The `mif-*` crates move from 0.18.1 to 0.20.0, and `rusqlite` from 0.43 to
  0.44, together: `mif-store` 0.20.0 uses 0.44, and only one version of SQLite
  can be linked. The evaluation gives the same scores.
- `mif-schema` now checks the format of every date-time and address field of
  the MIF schema. A document with a value in another format is not valid, so
  `index` skips and reports it, where it used to index it:
  - A date-time needs seconds and a time zone. `soon`, `2026-07-02T10:30:00`,
    and `2026-07-02T10:30Z` are refused; `2026-07-02T10:30:00Z` and a date
    alone (`2026-07-02`) are valid. Add the offset to such a value, for
    example `Z`. The MIF specification asks for it, and design decision D18
    now follows it for documents. An argument of a command or a tool without a
    time zone is still read as UTC.
  - An address must be absolute, with letters outside ASCII percent-encoded.
    `/sub/page.md` and `https://example.org/café` are refused. Cite another
    document by its `urn:mif:<uuid>`.

  What an index already holds of such a document stays in it until the
  document is mended or removed.
- Loading a release (`Indexer::load`, `Indexer::try_load`) is all or nothing,
  so one such document now makes the whole release be refused, also a release
  that loaded before.
- The evaluation's cached vectors are tied to what they are made from: the
  model and its commit, the documents, how those are split, and the questions.
  They no longer name a `mif-embed` version, so a release of `mif-embed` that
  changes none of these no longer makes them out of date. Each cache file also
  holds what the model said about a few fixed texts: `--reuse-vectors` and
  `just test-models` compare it with what the model says now, and compare the
  kept passages with how the documents are split now. A cache file kept with
  `eval run --reuse-vectors` is computed again once. Whenever that option
  computes the vectors again although the file exists, it says why.
- The repository follows the organization's style standard: the documentation
  site takes the canonical `mif-brand.css` with a lock file beside it, and is
  built with Astro 7.5.3 and Starlight 0.43.4; `.editorconfig`,
  `.markdownlint.json`, and the `style-gate` workflow are added; and the
  documentation says "bundle" where it said "vault" of a set of MIF documents
  that is not an Obsidian vault. The decision log is unchanged.
- `jsonschema` 0.66.1 to 0.67.0 and `fancy-regex` 0.21.0 to 0.22.0. No code
  changed for either.
- The `mif-*` crates move from 0.17.0 to 0.18.1. A document saved with Windows
  (`\r\n`) line endings, or with a byte order mark, is now indexed: with 0.17
  it was skipped as having no frontmatter, which a Windows checkout with
  `core.autocrlf=true` gave for every document. The next `mif-retrieval index`
  run on such a bundle adds them. A document's content hash is of its text
  without the byte order mark and with `\n` line endings, so a checkout that
  differs only in those is not embedded again; the hash of every document that
  was indexable before is unchanged.
- `fancy-regex` moves from 0.20.2 to 0.21.0, the version `jsonschema` 0.66 uses.
- The `mif-*` crates move from 0.15.0 to 0.17.0. Downloaded models are now
  kept in `$XDG_CACHE_HOME/mif/models` (by default `~/.cache/mif/models`) on
  every platform, the folder `mif-embed` 0.17 uses. On macOS, models already
  in `~/Library/Caches/mif/models` are downloaded once more.

## [0.1.0] - 2026-12-19

### Added

- Releases carry the `mif-retrieval` program for Linux x86_64 and arm64, macOS
  arm64 and x86_64, and Windows x86_64 beside the source archive, each
  attested.
- The workspace of nine crates: `mif-retrieval-core`, `-models`, `-ingest`,
  `-store`, `-graph`, `-pipeline`, `-mcp`, `-eval`, and `-cli`.
- The `mif-retrieval` binary: `index`, `search`, `impact`, `connect`,
  `changes`, `gaps`, `serve`, `entities`, and `eval`.
- A Model Context Protocol server over standard input and output with eleven
  read-only tools, five prompts, and the documents of the index as resources.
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
- Library ports of three of the plugin's claim checks in `mif-retrieval-graph`:
  lines that rest on an outside source named by tag, citation mismatches, and
  the relationship that a text states, with the plugin's tests of them. No
  tool or command changed.

### Fixed

- The concept design and its task list said the server has eight tools; it has
  eleven, and both now say so.
