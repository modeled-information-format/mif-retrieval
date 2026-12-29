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

# Compare each search model with its published Python code's results, and the committed vectors
# with what the model computes now. The first run downloads the models that models.toml selects
test-models:
    cargo test --release -p mif-retrieval-models -p mif-retrieval-eval -- --ignored

# Run the gates from Git's commit and merge hooks
hooks:
    git config core.hooksPath .githooks

# Fast evaluation: the fixture corpus with cached vectors, so no model is needed
eval-ci:
    cargo run -q -p mif-retrieval-cli -- eval run --name fixture --corpus fixtures/corpus \
        --vectors eval/cache/all-MiniLM-L6-v2-1110a243fdf4.bin --rerank 20 --gates fast > /dev/null
    @echo "eval-ci: no arm fell below its baseline, and the fast gates hold"

# Write the fixture's cached vectors
eval-cache:
    cargo run -q --release -p mif-retrieval-cli -- eval run --name fixture \
        --corpus fixtures/corpus --no-baseline --rerank 20 \
        --write-vectors eval/cache/all-MiniLM-L6-v2-1110a243fdf4.bin > /dev/null

# Score the outside question sets (reported, never gated). The first run downloads their
# documents and embeds them, which takes about 15 minutes; later runs reuse both.
eval-sanity:
    python3 -I eval/sanity/fetch.py
    cargo build -q --release -p mif-retrieval-cli
    for name in multihop-rag frames; do \
        target/release/mif-retrieval eval run --name "$name" --eval-dir eval/sanity \
            --corpus "eval/sanity/corpus/$name" --no-baseline \
            --reuse-vectors "eval/sanity/corpus/$name.bin" \
            --report "eval/reports/sanity-$name.json"; \
    done

# Full evaluation: the proving vault and the pinned local clones, with latency. Needs
# MIF_RETRIEVAL_GOLD_CORPUS and MIF_RETRIEVAL_PLUGIN_REPO.
eval-full: test-models eval-sanity
    : "${MIF_RETRIEVAL_GOLD_CORPUS:?set it to a design-patterns-for-ai clone}"
    : "${MIF_RETRIEVAL_PLUGIN_REPO:?set it to an obsidian-plugin clone}"
    cargo build -q --release -p mif-retrieval-cli
    target/release/mif-retrieval eval run --name proving --corpus fixtures/proving/corpus \
        --time 20 --gates full --plugin-repo "$MIF_RETRIEVAL_PLUGIN_REPO" \
        --report eval/reports/proving.json
    target/release/mif-retrieval eval run --name design-patterns-for-ai \
        --corpus "$MIF_RETRIEVAL_GOLD_CORPUS" --time 20 --gates full \
        --plugin-repo "$MIF_RETRIEVAL_PLUGIN_REPO" \
        --report eval/reports/design-patterns-for-ai.json
    node eval/parity/compare.mjs target/release/mif-retrieval \
        "$MIF_RETRIEVAL_PLUGIN_REPO" "$MIF_RETRIEVAL_GOLD_CORPUS"

# The whole use case: a release, its index, a served index asked over MCP, and every gate.
# Needs clones of mif-release, design-patterns-for-ai and the plugin: see the script.
acceptance:
    eval/acceptance/run.sh

# Try the graph view in headless Chrome, in light and dark, with the keyboard
view-trial out="target/view-trial":
    cargo build -q --release -p mif-retrieval-cli
    cd eval/view-trial && npm ci --silent
    program="$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd)/mif-retrieval" && \
        index="$(mktemp -d)/fixture.db" && \
        "$program" index fixtures/corpus --index "$index" --log-level off > /dev/null && \
        node eval/view-trial/trial.mjs "$program" "$index" {{out}}

# Write docs/reference/cli.md and docs/reference/mcp-server.md from the program itself
docs-reference:
    cargo build -q -p mif-retrieval-cli
    index="$(mktemp -d)/fixture.db" && \
        target/debug/mif-retrieval index fixtures/corpus --index "$index" --log-level off > /dev/null && \
        node site/scripts/gen-reference.mjs target/debug/mif-retrieval "$index"

# Build the documentation site into site/dist and check every link in it
docs-site:
    cd site && npm ci && npm run build && npm run check-links
