# mif-retrieval task runner. `just check` is the full local gate.
set shell := ["bash", "-euo", "pipefail", "-c"]

# List recipes
default:
    @just --list

# Full gate: format, lints, tests, documentation build, dependency checks, fast evaluation
check: fmt-check lint test doc-build deny eval-ci

test:
    cargo test --workspace --all-features

# Run one test by name
test-single NAME:
    cargo test --workspace --all-features {{NAME}}

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

doc-build:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features

deny:
    cargo deny check

# The minimum supported Rust version gate
msrv:
    cargo +1.95 check --workspace --all-features

# Run the gates from Git's commit and merge hooks
hooks:
    git config core.hooksPath .githooks

# Fast evaluation on the fixture corpus. Nothing to evaluate until task 0.5.4.
eval-ci:
    @echo "eval-ci: SKIPPED, no harness yet (concept task 0.5.4)"

# Write the fixture's cached vectors (concept task 1.5.5)
eval-cache:
    @echo "eval-cache: not implemented yet (concept task 1.5.5)" >&2; exit 1

# Full evaluation on the pinned local clones (concept task 0.5.4)
eval-full:
    @echo "eval-full: not implemented yet (concept task 0.5.4)" >&2; exit 1

# The concept acceptance run (concept task 4.4.1)
acceptance:
    @echo "acceptance: not implemented yet (concept task 4.4.1)" >&2; exit 1
