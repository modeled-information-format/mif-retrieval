---
id: 36da40cf-5c61-44f1-8575-b34245cdc910
type: procedural
created: '2026-12-16T18:50:46Z'
modified: '2026-12-16T20:30:00Z'
namespace: spec/kiro/tasks/graph-rag
title: 'Tasks: Graph Retrieval for MIF'
tags:
  - kiro
  - tasks
  - graph-rag
  - retrieval
  - mif-retrieval
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-12-16T00:00:00Z'
  ttl: P3M
  recordedAt: '2026-12-16T18:50:46Z'
provenance:
  '@type': Provenance
  sourceType: agent_inferred
  trustLevel: moderate_confidence
  wasAttributedTo:
    '@id': urn:mif:role:maintainer
    '@type': prov:Agent
relationships:
  - type: derived-from
    target: /docs/specs/graph-rag/design.md
  - type: derived-from
    target: /docs/specs/graph-rag/requirements.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF
  entity_type: task-plan
---

# Tasks: Graph Retrieval for MIF

Execute top to bottom. Each phase ends in a gate task; a phase whose gate fails
does not start the next one, and the failure is reported to the owner with the
gate report. Every task runs on a branch in a worktree under
`worktrees/mif-retrieval-<purpose>/`, passes `just check`, and lands through a
pull request reviewed with `/code-review:code-review`. Design items are named
as they appear in [design.md](design.md); requirement numbers are from
[requirements.md](requirements.md). Tasks marked **(owner)** need the owner.

## Phase 0: Repository, harness, and baseline

- [ ] 0.1 Finish instantiating the repository
  - [ ] 0.1.1 Create `modeled-information-format/mif-retrieval` on GitHub, push `main` and this
        plan's branch, and apply the organization's branch protection and hardening **(owner
        approves the create and push)**
  - [ ] 0.1.2 Add install and usage sections to `README.md` as the binary gains commands; check
        that `SECURITY.md`, `.vex/openvex.json`, `docs/reference/gates.md`, and every workflow name
        `mif-retrieval` and not the template; mark instantiation finished in `docs/instance.md`
  - [ ] 0.1.3 Run the `attested-delivery-onboard` workflow for a Rust workspace and wire `rust.yml`
        like `mif-release`'s (fmt, clippy, test matrix, MSRV 1.95, docs, `cargo deny`), with every
        action pinned to a full SHA
  - [ ] 0.1.4 Add `AGENTS.md` (with `CLAUDE.md` importing it) carrying `mif-release`'s rules:
        interfaces first, never reimplement `mif-rs`, no credentials, no real cloud calls in tests,
        "Amazon Bedrock" in full, never commit to `main`
  - _Requirements: 25.1, 25.3; Design: Decision log D1, D17, Workspace_

- [ ] 0.2 Create the workspace skeleton
  - [ ] 0.2.1 Root `Cargo.toml` with the ten crates of the Workspace table, workspace lints copied
        from `mif-release`, `mif-*` dependencies at `0.15.0` from crates.io
  - [ ] 0.2.2 `deny.toml` with `mif-rs`'s license allow list and crates.io as the only source;
        `clippy.toml`, `rustfmt.toml` from `mif-release`
  - [ ] 0.2.3 `justfile` with `check`, `test`, `test-single NAME`, `lint`, `fmt-check`, `doc-build`,
        `deny`, `msrv`, `eval-ci`, `eval-nightly`; `check` runs `eval-ci` after the tests
  - [ ] 0.2.4 `mif-retrieval-core`: `DocId`, `Scope`, `Principal`, `Instant` (naive inputs read as
        UTC), `Edge`, `EdgeOrigin`, problem types through `mif-problem`
  - [ ] 0.2.5 In `mif-retrieval-core`, a minimal edge reader over MIF frontmatter
        (`relationships[]`, `entities[]`, citations, lineage) and the port of the plugin's
        `resolveTarget`, with tests, so the phase 0 generator can walk typed paths
  - _Requirements: 25.1, 25.2, 25.4, 6.4, 1.2, 1.4; Design: Core types, Target resolution, Decision
    log D18_

- [ ] 0.3 Build the fixture corpus
  - [ ] 0.3.1 Write about 60 invented MIF documents under `fixtures/corpus/` across three scopes,
        covering every core relationship type, entity references, citations to other documents,
        lineage, body links, validity windows, every decay model, supersession chains,
        `conflicts-with` pairs, and dangling targets
  - [ ] 0.3.2 Add injection canaries in visible text, HTML comments, Obsidian comments, zero-width
        runs, and tag characters, and personal-data samples (invented)
  - [ ] 0.3.3 Validate every fixture with `mif-schema` in a test
  - _Requirements: 13.1, 14.1, 16.1, 16.2; Design: Testing strategy_

- [ ] 0.4 Build the gold-set generator
  - [ ] 0.4.1 `eval/allow-list.toml` of edge types per corpus; typed-path enumeration of length 1
        to 3 with the task 0.2.5 edge reader
  - [ ] 0.4.2 The six templates (single fact, bridge, comparison, aggregation, temporal, negative),
        their question-type and primary-metric mapping from the design's template table, and the
        `GoldItem` writer with gold entity links
  - [ ] 0.4.3 An FTS5 BM25 table in `mif-retrieval-eval` over `mif_embed` passages; drop bridge,
        comparison, and aggregation questions its top 1 answers, and multi-hop templates that
        collapse to one hop; split 70/30 by edge type
  - [ ] 0.4.4 Generate `eval/gold/fixture.jsonl` and `eval/gold/design-patterns-for-ai-<sha>.jsonl`
        from the pinned commit read through `MIF_RETRIEVAL_GOLD_CORPUS`
  - [ ] 0.4.5 `eval review` command and a stratified sample of at least 150 items from the
        `design-patterns-for-ai` set **(owner reviews)**
  - _Requirements: 13.1, 13.2, 13.3, 13.6; Design: Evaluation harness, Gold set, Decision log D13_

- [ ] 0.5 Build the harness and record the baseline
  - [ ] 0.5.1 Arms runner with a 2,000-token context budget counted with the fixed MiniLM
        tokenizer; arm 1 on the eval crate's FTS5 table; arms 2 and 3 on today's `mif-store`
        `Semantic` and `Hybrid` modes through its public `query` API with MiniLM
  - [ ] 0.5.2 Deterministic metrics as the design defines them (k = 10 and 50, all-evidence recall,
        path correctness, entity linking, citations, abstention, leakage, pivot depth and
        amplification, warm and cold latency, cost and index cost line items), paired bootstrap
        (10,000 resamples), McNemar, per question type; the `Judge` and `Reader` traits with no
        implementation
  - [ ] 0.5.3 `RunReport` JSON and a Markdown summary; store the baseline under `eval/baselines/`; a
        baseline changes only with a recorded owner decision committed beside it
  - [ ] 0.5.4 `eval-ci` in CI on the fixture; `eval-nightly` scheduled workflow on the pinned
        corpus, checked out at the pinned commit with a token from the organization's `ci` GitHub App
  - [ ] 0.5.5 Pin a 200-question MultiHop-RAG sample and a 100-question FRAMES slice under
        `eval/sanity/` with their sources and licenses; run them when the pipeline or harness
        changes and report the scores without gating on them
  - _Requirements: 13.4, 13.5, 13.7, 14.3, 14.4, 15.1; Design: Evaluation harness, Arms, Metrics,
    Sanity runs, Decision log D16_

- [ ] 0.6 Phase 0 gate: the harness runs in CI and nightly, and baselines for arms 1 to 3 are
      recorded for both corpora
  - _Requirements: 13, 14; Design: Gates_

## Phase 1: The index and the baseline upgrades

- [ ] 1.1 Implement the store schema version 1
  - [ ] 1.1.1 `MIGRATE_V1_SQL` exactly as in the design; `open` with immediate-transaction
        migration and read-only fallback, as `mif-store` does, plus the newer-version refusal,
        which `mif-store` lacks
  - [ ] 1.1.2 Tests for fresh create, reopen, read-only open, and `schema-too-new`
  - _Requirements: 3.1, 3.2, 3.3; Design: Store schema, version 1_

- [ ] 1.2 Implement reading, sanitizing, and the personal-data scan
  - [ ] 1.2.1 Read Markdown with `mif-frontmatter`, validate with `mif-schema`, skip and report
        invalid documents
  - [ ] 1.2.2 Sanitizer for HTML comments, Obsidian comments, zero-width and tag characters, with
        removed-byte counts
  - [ ] 1.2.3 Personal-data detectors (email, telephone, Social Security number, Luhn card),
        `pii.block`, and the hosted-model guard
  - _Requirements: 1.8, 16.1, 16.2, 16.3, 16.4; Design: Ingest_

- [ ] 1.3 Extract metadata
  - [ ] 1.3.1 Fill `doc_meta` from every listed field, reading `currentStrength` before the
        `strength` alias, and `release`, `access_count`, and `reinforcement_history` when present
  - [ ] 1.3.4 `scopes.toml` rules (namespace prefix or path glob, first match, optional default),
        the individual tier's default file, skip-and-report for unmatched documents, and tests
  - [ ] 1.3.2 Resolve ontology versions with `mif-ontology`, recording the resolved version for
        `latest` without a mismatch report
  - [ ] 1.3.3 Write `index_meta` keys
  - _Requirements: 1.1, 1.7, 1.9, 1.10; Design: Ingest, Scope assignment, Store schema, Decision log
    D20_

- [ ] 1.4 Build passages with contextual headers
  - [ ] 1.4.1 Call `mif_embed::passages::passages` with the active embedder's `count_tokens`;
        replace each `Passage.text` first line with the built header; store `Passage.body` for display
  - [ ] 1.4.2 Header builder (title, entity type, namespace, heading, up to six relationship lines)
        capped at 64 tokens with the drop order from the design
  - [ ] 1.4.3 Write `sections`, `passages`, and `passage_fts`
  - _Requirements: 4.3; Design: Contextual headers_

- [ ] 1.5 Implement the models
  - [ ] 1.5.1 `Embedder` and `Reranker` traits, `models.toml` with pinned revisions, the cache under
        `dirs::cache_dir()/mif/models`
  - [ ] 1.5.2 `MiniLm`, `GteModernBert` (pooling from `1_Pooling/config.json`), `Qwen3Embedding`
        (last token, 512 dimensions, query instruction), `Qwen3Reranker` (card prompt, yes/no
        softmax)
  - [ ] 1.5.3 Generate reference vectors for 20 texts with each model's published Python reference,
        commit them, and test cosine of at least 0.999
  - [ ] 1.5.4 Model mismatch refusal at query time
  - _Requirements: 3.4, 5.1; Design: Models, Decision log D8, D9, D10_

- [ ] 1.6 Implement incremental indexing
  - [ ] 1.6.1 Content-hash skip, per-document replace in one transaction (edges deleted by
        `origin_doc`, derived inverses included), removal with dangling marking, restore
        re-resolution
  - [ ] 1.6.2 `mif-retrieval index <root> [--changed-only] [--ignore GLOB]` and the build report
  - _Requirements: 2.1 to 2.5; Design: Ingest, Error handling_

- [ ] 1.7 Implement hybrid retrieval with filters
  - [ ] 1.7.1 Scope, namespace, entity-type, concept-type, and validity filters inside the SQL
        statements
  - [ ] 1.7.2 BM25 over `passage_fts`, brute-force cosine over passages, best passage per document,
        RRF 60, top 50
  - [ ] 1.7.3 The implicit local principal (`local/_local`, `local/_shared`, or the configured
        list) and per-scope ranking fused by RRF for a principal holding several scopes
  - [ ] 1.7.4 The date-expression parser with a table test per form, feeding `as_of`
  - _Requirements: 4.1, 4.2, 9.1, 9.3, 11.1, 11.6, 11.7; Design: Pipeline and routing, Store schema,
    Principals, Several scopes, Date expressions_

- [ ] 1.8 Implement reranking and the switchable factors
  - [ ] 1.8.1 Rerank the top `rerank_candidates`; 2-second timeout returning the fused order with
        `reranked: false`
  - [ ] 1.8.2 Freshness factor and trust factor behind switches, both off until phase 3 decides
        them, with the half-life formula
  - [ ] 1.8.3 Measure warm p95 with 50, 20, and 10 candidates on the `macos-15` runner over the
        `design-patterns-for-ai` corpus and set `rerank_candidates` to the largest within 800 ms; if
        10 misses, fail the gate and report the measurements to the owner
  - _Requirements: 5.1 to 5.4, 9.4, 15.2; Design: Validity, freshness, and trust, Reranker
    candidates, Decision log D10, D11_

- [ ] 1.9 Phase 1 gate: arm 4 on the new index beats the phase 0 arm 3 baseline on single-hop
      recall@10 by at least 2 points with p < 0.05 on both corpora, with no other question type
      dropping by more than 1 point; build time, index cost, and individual warm p95 within budget;
      the gates marked active from phase 1 pass
  - _Requirements: 14.3, 15.1 to 15.3; Design: Gates_

## Phase 2: The graph and deterministic traversal

- [ ] 2.1 Extract edges
  - [ ] 2.1.1 Edges from `relationships[]`, `entities[]`, citations to indexed documents, lineage,
        and body links, with `origin_doc`, origin, role, `ord`, `dst_scope`, and `indexed_at`;
        relationship `metadata` kept, and its `validFrom` and `validUntil` read into the edge once
        U2 is released
  - [ ] 2.1.2 Use task 0.2.5's `resolveTarget` port and resolve through `sources`; store dangling
        edges and list them
  - [ ] 2.1.3 Edge-type registry from bundle configuration, ontology `symmetric`, and the core
        table; store derived inverses
  - _Requirements: 1.2 to 1.6; Design: Edge-type registry, Ingest, Validity, freshness, and trust_

- [ ] 2.2 Index entities and aliases
  - [ ] 2.2.1 `entities`, `aliases`, `alias_fts`, `entity_mentions` from entity blocks, entity
        files, and ontology aliases and exemplars; entity embedding text from name, aliases, and
        definition
  - [ ] 2.2.2 Recalibrate the confidence tiers per embedding model with `mif-rh`'s
        `stamped-quantile-v1` on the gold corpus; store the calibration beside `models.toml`
  - [ ] 2.2.3 Tier-1-only merges recorded in `entity_merges`; `entities unmerge`; lower tiers listed
        for review
  - _Requirements: 6.1, 6.2, 22.1 to 22.3; Design: Entity linking and merges_

- [ ] 2.3 Implement the graph primitives
  - [ ] 2.3.1 Graph loading per query, masked at the instant (edge validity as the intersection of
        its endpoints' validity) and scoped to the principal, following a `dst_scope` edge only
        into a held scope, on `petgraph`
  - [ ] 2.3.2 `expand_neighborhood`, `find_path`, `list_relationships`, `list_dependents`,
        `list_changes`, with the caps and normative orders in the design
  - [ ] 2.3.3 Validity, standing, `currentVersion`, and supersession folding
  - _Requirements: 7.1 to 7.4, 9.1 to 9.3; Design: Graph primitives, Validity, freshness, and trust,
    Decision log D12_

- [ ] 2.4 Prove parity with the plugin
  - [ ] 2.4.1 Transcribe the expectations of the plugin's `tests/traverse.test.ts`,
        `tests/mcp-graph.test.ts`, and `tests/validity.test.ts` with their fixture notes into Rust
        tests
  - [ ] 2.4.2 Nightly comparison of `mif_vault_*` answers, driven through the plugin's Node harness
        `evals/mcp-client/memory-vault.ts`, with `mif_retrieval_*` answers on the pinned
        `design-patterns-for-ai` commit with zoned instants
  - [ ] 2.4.3 Record every intended difference (D18, paging instead of size-fitting) in
        `docs/reference/plugin-parity.md`
  - _Requirements: 7.5; Design: Graph primitives, Testing strategy_

- [ ] 2.5 Serve the tools over standard input and output
  - [ ] 2.5.1 rmcp 3.13 server, 2026-07-28 revision, fixed tool order, strict schemas, the eight
        tools with the inputs in the design's table (`as_of` on all but `check_claims` and
        `list_changes`)
  - [ ] 2.5.2 The `untrusted` envelope and `<retrieved-content>` wrapping
  - [ ] 2.5.3 `mif-retrieval serve --stdio`
  - _Requirements: 10.5, 12.1, 12.2, 12.4, 12.5; Design: MCP server_

- [ ] 2.6 Draft the specification proposals
  - [ ] 2.6.1 Open one MIF issue per proposal, then five Structured MADR ADRs from ADR-023 with
        Audit sections citing code, each an additive optional change with Markdown and JSON-LD
        examples
  - [ ] 2.6.2 After acceptance, follow the MIF release process and the `mif-rs` schema vendoring
        release; then read the new fields in ingest
  - _Requirements: 24.1, 24.2; Design: Upstream changes U2_

- [ ] 2.7 Phase 2 gate: parity tests pass; path correctness on 2-hop questions at least 0.8;
      access-control and canary tests at zero on the fixture
  - _Requirements: 7.5, 14.2; Design: Gates_

## Phase 3: Graph expansion, routing, and claim checks

- [ ] 3.1 Implement PPR
  - [ ] 3.1.1 Node and edge construction with `strength × type weight × trust factor`,
        document-passage links, normalization
  - [ ] 3.1.2 3-hop subgraph capped at 20,000 nodes, personalization from hybrid hits and linked
        entities, power iteration with the stop rule
  - [ ] 3.1.3 Tests against hand-computed rankings on small graphs
  - _Requirements: 8.1, 8.2; Design: Personalized PageRank_

- [ ] 3.2 Fuse and route
  - [ ] 3.2.1 Three-list RRF before reranking
  - [ ] 3.2.2 The deterministic router and `routing.toml`
  - [ ] 3.2.3 One-hop typed expansion for arm 5
  - _Requirements: 8.3, 8.4, 8.5; Design: Pipeline and routing_

- [ ] 3.3 Wire context assembly, claim checks, and abstention
  - [ ] 3.3.1 Sections, relationship lines, citations with roles, `conflicts-with` neighbors
  - [ ] 3.3.2 Port the plugin's claims engine; transcribe `tests/claims.test.ts`; `check_claims`
        with `answer` and `cited`, returning each sentence's supporting citations
  - [ ] 3.3.3 Abstention rule and `abstain_threshold` tuning
  - _Requirements: 10.1 to 10.4; Design: Pipeline and routing_

- [ ] 3.4 Tune on the tuning split only
  - [ ] 3.4.1 Damping 0.5 versus 0.85; typed versus uniform weights; decay, trust, and supersession
        switches per question type
  - [ ] 3.4.2 Write the chosen values to `routing.toml` and `models.toml`
  - _Requirements: 13.6; Design: Personalized PageRank, Edge-type registry_

- [ ] 3.5 Phase 3 gate: on the held-out split, each graph arm is adopted for a question type only if
      it beats arm 4 on multi-hop all-evidence recall@10 by at least 5 points with p < 0.05;
      abstention accuracy at least 0.8; citation precision 0.9 and recall 0.8; p95 within 1.5 × arm
      4. The report goes to the owner
  - _Requirements: 8.5, 13.5, 14.3, 15.2; Design: Gates_

## Phase 4: The team tier

- [ ] 4.1 Split scopes into files
  - [ ] 4.1.1 Index one file per scope; refuse a query with no tenant
  - [ ] 4.1.2 Reader pool of at most 256 open files with least-recently-used closing
  - _Requirements: 11.4; Design: Tiers and distribution_

- [ ] 4.2 Serve over streamable HTTP with OAuth 2.1
  - [ ] 4.2.1 rmcp `transport-streamable-http-server` behind `axum`; protected-resource metadata
  - [ ] 4.2.2 Token validation with `jsonwebtoken` against the issuer's key set; `entitlements.toml`
        mapping groups to scopes
  - [ ] 4.2.3 Tests with an in-process test issuer covering expired, wrong-audience, wrong-issuer,
        and unsigned tokens
  - _Requirements: 11.5, 12.3; Design: MCP server_

- [ ] 4.3 Check access at every hop
  - [ ] 4.3.1 Scope checks in every store method and every traversal step
  - [ ] 4.3.2 Pivot tests from permitted seeds into forbidden scopes for every tool and arm
  - _Requirements: 11.1, 11.2; Design: Core types, Testing strategy_

- [ ] 4.4 Write the local audit sink
  - [ ] 4.4.1 `AuditRecord` with no document text, appended and fsync'd to the local spool before
        each response; failure returns HTTP 503
  - [ ] 4.4.2 Spool segments closing at 5 seconds or 1,000 records, the shipper with delete after
        confirmed upload, start-up shipping of leftovers, and the 10-minute backlog alert
  - [ ] 4.4.3 Crash test between the append and the response
  - _Requirements: 17.1, 17.3; Design: Audit, Decision log D21_

- [ ] 4.5 Replicate with Litestream
  - [ ] 4.5.1 Pin the latest Litestream 0.5.x release with its checksum; write
        `deploy/litestream.yml` from its configuration reference with `sync-interval: 1s`
  - [ ] 4.5.2 WAL-size alert at 256 MB
  - [ ] 4.5.3 The `replicator` IAM policy, allowing delete only under the scope's replica prefix
  - _Requirements: 19.1; Design: Tiers and distribution, Decision log D4_

- [ ] 4.6 Restore and swap on readers
  - [ ] 4.6.1 60-second restore, integrity check, atomic rename, connection hand-over; keep the last
        good copy on failure; stale marking after 10 minutes
  - [ ] 4.6.2 Nightly integration test with Litestream and MinIO in containers
  - _Requirements: 19.2, 19.3, 19.4; Design: Tiers and distribution_

- [ ] 4.7 Package the server
  - [ ] 4.7.1 A container image with the `mif-retrieval` binary and the pinned Litestream binary,
        built and attested by the release workflow
  - _Requirements: 25.3; Design: Tiers and distribution_

- [ ] 4.8 Measure the team tier
  - [ ] 4.8.1 p95 at 10 queries per second on the pinned corpus replicated to 10 scopes, in the
        nightly MinIO job
  - _Requirements: 15.1, 15.2; Design: Gates_

- [ ] 4.9 Add an approximate index only if needed
  - [ ] 4.9.1 If task 4.8's p95 exceeds 1.2 s, add a `usearch` sidecar per scope file, rebuilt at
        index time and checked against brute force for recall of at least 0.99; otherwise record the
        measurement and skip
  - _Requirements: 15.2; Design: Store schema, Risks_

- [ ] 4.10 Phase 4 gate: zero leakage across all access-control and pivot tests, cross-scope edges
      included; team p95 within 1.2 s; restore and stale-copy tests pass
  - _Requirements: 11, 14.2, 15.2, 19; Design: Gates_

- [ ] 4.11 Start the quarterly red-team exercise **(owner schedules)**
  - [ ] 4.11.1 Write `docs/how-to/red-team.md`: pivot attacks from permitted seeds, injection
        through every hidden-text channel, token forgery, purge escape, and audit tampering, each
        with the evidence to keep
  - [ ] 4.11.2 Run it against the team tier and record findings under `docs/security/red-team/`;
        repeat each quarter and against the enterprise tier once phase 5 passes
  - _Requirements: 14.5; Design: Risks, Testing strategy_

## Phase 5: The enterprise tier and mif-release

- [ ] 5.1 Name the AWS account and Region for phase 5 runs **(owner)**
  - _Requirements: 18.1, 21.3; Design: Decision log D7_

- [ ] 5.2 Add the hosted models
  - [ ] 5.2.1 `BedrockEmbedder` and `BedrockReranker` behind the `bedrock` feature, with model
        identifiers set per index; tests against an in-memory stand-in for the SDK client
  - _Requirements: 4.4, 16.4, 25.5; Design: Models, Decision log D8_

- [ ] 5.3 Build snapshots and manifests
  - [ ] 5.3.1 `mif-retrieval snapshot build` writing the index file and `manifest.json`
  - [ ] 5.3.2 The reusable workflow: verify the release, build per scope, attest, upload with the
        indexer role
  - _Requirements: 20.1, 20.2; Design: Tiers and distribution_

- [ ] 5.4 Promote and serve snapshots
  - [ ] 5.4.1 The promotion job: `gh attestation verify`, then write `current.json` with the
        promoter role
  - [ ] 5.4.2 Reader polling, digest verification, atomic swap, failure reporting; tampered-file
        tests
  - _Requirements: 20.3, 20.4, 20.5; Design: Tiers and distribution_

- [ ] 5.5 Write the infrastructure files and the S3 audit sink
  - [ ] 5.5.1 `deploy/aws/` bucket configurations and the six IAM policies; a CI check that each is
        valid, grants no wildcard resource, and grants a delete only in `replicator` and `purge`
  - [ ] 5.5.2 The S3 shipper target with Object Lock compliance mode; Region refusal
  - [ ] 5.5.3 Per-tenant audit data keys from AWS KMS `GenerateDataKey`; AES-256-GCM query
        encryption with nonce, key ARN, and SHA-256; tests against a KMS stub
  - [ ] 5.5.4 `docs/how-to/deploy-enterprise.md` applying every file with the `aws` CLI
  - _Requirements: 16.5, 17.2, 17.4, 18.1; Design: Tiers and distribution, Audit, Write identity,
    Decision log D6, D7, D19_

- [ ] 5.6 Implement the purge
  - [ ] 5.6.1 `mif-retrieval purge --scope --doc`: row deletion by identifier and by `origin_doc`
        and `dst_id`, then `VACUUM`
  - [ ] 5.6.2 Enterprise re-snapshot and promotion, then deletion of earlier snapshots holding the
        document; team replica re-seed
  - [ ] 5.6.3 Reader confirmation through the status endpoint, listing readers that have not
        confirmed; KMS key deletion scheduling for audit query text; the purge's own audit record
  - [ ] 5.6.4 `docs/how-to/purge.md`, and a MinIO and KMS-stub test that no copy keeps the purged
        text
  - _Requirements: 18.2, 18.3; Design: Purge, Decision log D19_

- [ ] 5.7 Add the source path to the release graph output
  - [ ] 5.7.1 Open the `mif-release` pull request for U3: each record in `graph/records.jsonld`
        gains its source path as an additive field (output version 0.1.0 to 0.2.0), with the
        output reference page and conformance fixtures updated; consume its release
  - _Requirements: 21.1; Design: Upstream changes U3_

- [ ] 5.8 Write the retrieval-index loader in mif-release
  - [ ] 5.8.1 Publish the `mif-retrieval` crates to crates.io with Trusted Publishing, as `mif-rs`
        does
  - [ ] 5.8.2 Add `mif-release-loader-retrieval-index` (loader `retrieval-index`) under
        `mif-release`'s loader guide: crate, workspace entries, CLI registration, reference page
        `docs/reference/loaders/retrieval-index.md`, conformance tests
  - [ ] 5.8.3 Plan and apply logic: create, update (compared on `release` and content hash),
        unchanged, retire with `valid_until` at the manifest's `release.date`; never delete; scopes
        assigned through `scopes.toml`
  - _Requirements: 9.5, 21.1, 21.2, 25.3; Design: mif-release integration, Upstream changes U4,
    Decision log D23_

- [ ] 5.9 Run the enterprise acceptance
  - [ ] 5.9.1 Apply the infrastructure files in the named account; run a release through build,
        attest, promote, and serve
  - [ ] 5.9.2 Run the `kb` loader against a real Amazon Bedrock managed knowledge base with a Custom
        data source at chunking `NONE`; record every action and which metadata limit (41 or 47)
        holds
  - [ ] 5.9.3 Measure p95 at 10 queries per second, the cost per 1,000 queries, and the index cost
        per 1,000 documents, by the design's line items
  - [ ] 5.9.4 Run a purge end to end in the named account and keep its audit record
  - _Requirements: 15.1, 15.2, 15.4, 18.2, 21.3; Design: mif-release integration, Purge, Metrics_

- [ ] 5.10 Phase 5 gate: enterprise p95 within 1.5 s; cost at most 1.00 US dollar per 1,000 queries;
      the first real `kb` run confirms direct ingestion; snapshot verification refuses tampered
      files; the purge leaves no copy
  - _Requirements: 15, 18, 20, 21; Design: Gates_

## Phase 6: Communities for corpus-wide questions

- [ ] 6.1 Build communities within each scope
  - [ ] 6.1.1 Groups by namespace and by ontology metapath; never an inferred clustering written
        silently
  - [ ] 6.1.2 Extractive summaries from member `summary` fields and section openings, built per
        scope only
  - _Requirements: 23.1, 23.2, 11.3; Design: Communities, Store schema_

- [ ] 6.2 Route aggregate questions
  - [ ] 6.2.1 The community arm in the harness and the aggregate route
  - _Requirements: 23.3; Design: Communities, Pipeline and routing_

- [ ] 6.3 Phase 6 gate: the community arm is adopted for aggregate questions only if it beats arm 4
      under the multi-hop gate's rule; otherwise aggregate questions stay on the hybrid route
  - _Requirements: 23.3; Design: Gates_
