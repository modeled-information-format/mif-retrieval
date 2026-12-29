<p align="center">
  <img src=".github/social-preview.png" width="860"
       alt="mif-retrieval, hybrid and graph retrieval over MIF documents. The chevron-M mark and
            wordmark on a dark field, the promise Index. Search. Connect. Check., and what it
            does — hybrid search, typed graph, claim checks, MCP server — as machine-cyan and
            human-amber chips.">
</p>

# mif-retrieval

> [!IMPORTANT]
> **The code moved to [`mif-rs`](https://github.com/modeled-information-format/mif-rs).**
> `mif-retrieval` is built, documented, and released there from version 0.21.0.
> This repository gets no more changes and will be archived.

[![License](https://img.shields.io/badge/license-MIT-green)](https://github.com/modeled-information-format/mif-retrieval/blob/main/LICENSE)

Hybrid and graph retrieval over [Modeled Information Format (MIF)](https://mif-spec.dev)
documents: a program that builds one SQLite index from what the documents
declare, and answers questions from it on the command line and over the Model
Context Protocol.

## Install the released program

With Rust 1.95 or later:

```sh
cargo install --locked mif-retrieval-cli
```

This installs the program `mif-retrieval`. Or download it for Linux, macOS, or
Windows from the
[releases of `mif-rs`](https://github.com/modeled-information-format/mif-rs/releases),
where the files are named `mif-retrieval-<version>-<platform>`. Verify the file
before you run it:

```sh
gh attestation verify <file> --repo modeled-information-format/mif-rs
```

## Where things are now

| Looking for | Go to |
| --- | --- |
| Documentation | [Retrieval in the `mif-rs` documentation](https://mif-spec.dev/mif-rs/retrieval/). Every address of the old site leads to its new page, or to the start page where a page was not kept |
| Source code | The `mif-retrieval-*` crates in [`mif-rs/crates`](https://github.com/modeled-information-format/mif-rs/tree/main/crates) |
| Questions and defects | [Issues of `mif-rs`](https://github.com/modeled-information-format/mif-rs/issues) |
| Reporting a vulnerability | [Security policy of `mif-rs`](https://github.com/modeled-information-format/mif-rs/security/policy) |
| Why it moved | [ADR-027](https://mif-spec.dev/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/) |

## What stays here

The code and the pages under `docs/` as they were before the move, with their
history, and [release 0.1.0](https://github.com/modeled-information-format/mif-retrieval/releases/tag/v0.1.0).
`site/` holds only the pages that lead the old addresses to the new ones; see
[Build the redirect site](docs/how-to/build-the-docs-site.md).

## License

MIT. See [LICENSE](LICENSE).
