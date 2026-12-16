---
id: 4e71d49d-2c4a-4846-ac5a-03b60b14f8e1
type: semantic
created: '2026-12-16T18:50:46Z'
modified: '2026-12-16T20:30:00Z'
namespace: spec/kiro/design/graph-rag
title: 'Design: Graph Retrieval for MIF'
tags:
  - kiro
  - design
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
    target: /docs/specs/graph-rag/requirements.md
  - type: realized-by
    target: /docs/specs/graph-rag/tasks.md
citations:
  - '@type': Citation
    citationType: repository
    citationRole: source
    title: mif-rs 0.15.0 workspace (mif-store, mif-embed, mif-mcp, mif-ontology)
    url: https://github.com/modeled-information-format/mif-rs
  - '@type': Citation
    citationType: repository
    citationRole: source
    title: mif-release 0.3.0 (output and loader contracts, graph and knowledge outputs, kb loader)
    url: https://github.com/modeled-information-format/mif-release
  - '@type': Citation
    citationType: specification
    citationRole: source
    title: MIF specification 1.5.0
    url: https://mif-spec.dev
  - '@type': Citation
    citationType: paper
    citationRole: methodology
    title: HippoRAG 2, arXiv 2502.14802
    url: https://arxiv.org/abs/2502.14802
  - '@type': Citation
    citationType: paper
    citationRole: supports
    title: GraphRAG-Bench, arXiv 2506.05690
    url: https://arxiv.org/abs/2506.05690
  - '@type': Citation
    citationType: paper
    citationRole: supports
    title: RAG vs. GraphRAG, arXiv 2502.11371
    url: https://arxiv.org/abs/2502.11371
  - '@type': Citation
    citationType: paper
    citationRole: methodology
    title: 2WikiMultiHopQA, COLING 2020
    url: https://aclanthology.org/2020.coling-main.580
  - '@type': Citation
    citationType: article
    citationRole: background
    title: Can Replicated SQLite Carry Multi-Region, Per-Customer Apps?
    url: https://zircote.com/field-notes/sqlite-wal-s3-replication/
  - '@type': Citation
    citationType: paper
    citationRole: supports
    title: Retrieval Pivot Attacks, arXiv 2602.08668
    url: https://arxiv.org/html/2602.08668
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF
  entity_type: design-spec
---

# Design: Graph Retrieval for MIF

## Overview

`mif-retrieval` is a Rust workspace that owns one retrieval index format and
one retrieval pipeline over Modeled Information Format (MIF) documents. It
depends on the published `mif-rs` crates for parsing, projection, ontology
resolution, validation, passage splitting, and problem details, and
reimplements none of them (Requirement 25.2).

The design has five layers:

1. **Ingest** turns MIF documents, or a verified `mif-release` release, into
   rows: document metadata, passages with contextual headers, typed edges,
   entities, and aliases (Requirements 1, 2, 16, 21, 22).
2. **The store** is SQLite on every tier, behind one `RetrievalStore` trait
   (Requirements 3, 11.4).
3. **The pipeline** filters, retrieves hybrid candidates, optionally expands
   through the graph with personalized PageRank (PPR), fuses, reranks, and
   assembles context with claim checks (Requirements 4 to 10).
4. **The server** exposes eight typed tools over the Model Context Protocol
   (MCP) on standard input and output or streamable HTTP (Requirements 11,
   12, 17).
5. **Distribution** serves the same file locally, replicates it with
   Litestream for a team, or publishes it as an attested snapshot for an
   enterprise (Requirements 18 to 20).

An evaluation harness measures every stage against the hybrid-plus-reranker
baseline on a gold set generated from authored typed paths. Graph stages are
adopted per question type only where they pass the gate (Requirements 13
to 15).

## Decision log

Every decision below was settled by the owner on 2026-12-16 unless marked as
derived. A change to any of them needs a new recorded owner decision.

| # | Decision | Basis |
| --- | --- | --- |
| D1 | Code and plan live in a new repository, `mif-retrieval`, instantiated from `mif-repo-template` with Copier, following `mif-release`'s workspace conventions | Owner |
| D2 | `mif-retrieval` owns its whole index schema (its own file, default `.mif/retrieval.db`) with its own `user_version` migrations. `mif-store` and `mif-mcp` stay unchanged | Owner |
| D3 | SQLite is the only backend on every tier. No PostgreSQL or Aurora | Owner |
| D4 | Team tier: per-scope SQLite files, the indexer's write-ahead log replicated to Amazon Simple Storage Service (S3) by Litestream 0.5.x, and readers restoring full local copies | Owner |
| D5 | Enterprise tier: one immutable, attested index snapshot per scope per `mif-release` version, promoted through a `current.json` pointer | Owner |
| D6 | Enterprise audit log: JSON Lines objects in an S3 bucket with Object Lock in compliance mode | Owner |
| D7 | Infrastructure: checked-in bucket configurations and IAM policy JSON, validated in CI, plus a how-to that applies them with the `aws` CLI. No infrastructure-as-code tool. Phase 5 runs in an AWS account the owner names at phase start | Owner |
| D8 | Runtime models: local candle models by default on every tier; Amazon Bedrock embedding and rerank available on team and enterprise behind the same traits, chosen per index | Owner |
| D9 | Default embedding model `Alibaba-NLP/gte-modernbert-base` (768 dimensions); `Qwen/Qwen3-Embedding-0.6B` truncated to 512 dimensions selectable; `sentence-transformers/all-MiniLM-L6-v2` kept as the phase 0 baseline | Owner |
| D10 | Reranker `Qwen/Qwen3-Reranker-0.6B`. Phase 1 sets `rerank_candidates` to the largest of 50, 20, or 10 that meets the 800 ms warm budget | Owner (candidate rule derived) |
| D11 | Exponential decay is computed as `2^(-t/halfLife)`, a true half-life, matching the plugin and `mnemonic`; proposed to the specification as an ADR | Owner |
| D12 | Graph algorithms use `petgraph` for structure; PPR is written in this repository, not taken from `graphops` | Owner |
| D13 | Gold set: the organization's `design-patterns-for-ai` vault, pinned by commit and read from a sibling checkout, plus a small invented fixture corpus committed here for CI | Owner |
| D14 | The starting gate thresholds are binding exit gates | Owner |
| D15 | Budgets: p95 retrieval latency individual 800 ms warm, team 1.2 s, enterprise 1.5 s at 10 queries per second; index build at most 10 minutes per 10,000 documents; enterprise cost at most 1.00 US dollar per 1,000 queries excluding generation | Owner |
| D16 | Generation metrics are deterministic by default. A reader model and a judge model are an approved future addition; the harness keeps a `Judge` extension point with no implementation | Owner |
| D17 | License MIT, matching `mif-rs` and `mif-release` | Derived from D1 |
| D18 | Naive date-times are read as Coordinated Universal Time (UTC); ordering uses Unicode code-point order; device-local access reinforcement is not used. These differ from the plugin where it uses local time or `localeCompare`, and the parity suite avoids those inputs | Derived from Requirement 6.4 and 7.5 |
| D19 | Enterprise audit records hold no document text. Query text is encrypted with a per-tenant data key from AWS KMS and stored beside its SHA-256 hash; purging a tenant's query text deletes that key (crypto-shredding) | Owner |
| D20 | Every document's scope comes from `scopes.toml` rules (namespace prefix or path glob to scope, first match wins, optional default); an unmatched document with no default is skipped and reported | Derived from Requirement 1.1 and 11 |
| D21 | Audit records are appended and fsync'd to a local spool before the response returns; a shipper uploads closed spool segments to S3 asynchronously | Derived from Requirement 17.3 and D6 |
| D22 | A principal with several scopes is served by ranking each scope file separately and fusing the ranked lists with RRF at constant 60; graph walks cross into another scope file only through edges whose `dst_scope` the principal holds | Derived from Requirement 11.7 |
| D23 | The `mif-release` loader is named `retrieval-index` (crate `mif-release-loader-retrieval-index`), so it cannot be confused with a generic index | Derived from Requirement 21 |

## Architecture

```mermaid
flowchart LR
  subgraph SRC["Sources"]
    V["MIF documents, Markdown canonical"]
    REL["mif-release release: graph/records.jsonld"]
    ONT["Ontologies and bundle config"]
  end
  subgraph WS["mif-retrieval workspace"]
    ING["mif-retrieval-ingest"]
    EMB["mif-retrieval-models: Embedder, Reranker"]
    ST[("mif-retrieval-store: SQLite index")]
    GR["mif-retrieval-graph: traversal, PPR"]
    PL["mif-retrieval-pipeline: filter, hybrid, graph, fuse, rerank, assemble, claims"]
    MCP["mif-retrieval-mcp: eight tools, stdio or HTTP"]
    EV["mif-retrieval-eval: gold set, arms, gates"]
    DIST["mif-retrieval-dist: snapshots, restore, audit sink"]
    CLI["mif-retrieval-cli: the mif-retrieval binary"]
  end
  subgraph UP["Published crates used"]
    RS["mif-core, mif-frontmatter, mif-ontology, mif-schema, mif-problem, mif-embed"]
  end
  V --> ING
  REL --> ING
  ONT --> ING
  RS --> ING
  ING --> EMB
  ING --> ST
  ST --> GR
  ST --> PL
  GR --> PL
  EMB --> PL
  PL --> MCP
  EV --> PL
  ST --> DIST
  CLI --> ING
  CLI --> MCP
  CLI --> EV
  CLI --> DIST
```

### Workspace

| Crate | Responsibility | Requirements |
| --- | --- | --- |
| `mif-retrieval-core` | Data types, the edge-type registry, validity and freshness, scopes and principals, the `RetrievalStore` trait, problem types | 3, 9, 11 |
| `mif-retrieval-models` | `Embedder` and `Reranker` traits; candle implementations (gte-modernbert-base, Qwen3-Embedding-0.6B, MiniLM through `mif-embed`, Qwen3-Reranker-0.6B); Amazon Bedrock implementations behind the `bedrock` feature | 4, 5, 16.4 |
| `mif-retrieval-ingest` | Reading, sanitizing, personal-data scan, extraction, target resolution, contextual headers, passage splitting, entity linking and merges | 1, 2, 16, 21, 22 |
| `mif-retrieval-store` | The SQLite schema, migrations, full-text and vector search, the `SqliteStore` implementation | 3, 4 |
| `mif-retrieval-graph` | Graph loading from the store, neighborhood, paths, dependents, relationships, PPR | 7, 8 |
| `mif-retrieval-pipeline` | Query understanding, routing, fusion, reranking, freshness and trust factors, context assembly, supersession folding, claim checks, changes | 4 to 10 |
| `mif-retrieval-mcp` | The MCP server on rmcp 3.13: stdio, streamable HTTP, OAuth 2.1 resource server, audit | 11, 12, 17 |
| `mif-retrieval-eval` | Gold-set generator, arms runner, metrics, statistics, gates, reports | 13, 14, 15 |
| `mif-retrieval-dist` | Snapshot build and manifest, verification and atomic swap, Litestream restore driver, audit sinks | 17 to 20 |
| `mif-retrieval-cli` | The `mif-retrieval` binary | All |

Workspace settings copy `mif-release`: edition 2024, `rust-version = "1.95"`,
`license = "MIT"`, `unsafe_code = "forbid"`, clippy `all`, `pedantic`,
`nursery`, and `cargo` at warn with `-D warnings` in CI, and `unwrap_used`,
`expect_used`, `panic`, `todo`, `print_stdout`, and `print_stderr` denied in
library code. `deny.toml` copies `mif-rs`'s license allow list and allows only
the crates.io registry.

## Components and interfaces

### Core types and the store trait (satisfies Requirements 3, 7, 9, 11)

```rust
pub struct DocId(String);            // "urn:mif:<uuid>", lowercased
pub struct Scope { pub tenant: String, pub acl: String }
pub struct Principal { pub subject: String, pub scopes: BTreeSet<Scope> }
pub struct Instant(chrono::DateTime<chrono::Utc>);

pub enum EdgeOrigin { Relationship, EntityReference, Citation, Lineage, BodyLink }

pub struct Edge {
    pub origin_doc: DocId,               // the document that authored the edge
    pub src: DocId, pub dst: Option<DocId>, pub dst_raw: String,
    pub dst_scope: Option<Scope>,        // set when the target lives in another scope file
    pub edge_type: String, pub strength: f32, pub origin: EdgeOrigin,
    pub role: Option<String>, pub derived: bool, pub ord: u32,
    pub valid_from: Option<Instant>, pub valid_until: Option<Instant>,
    pub metadata: serde_json::Value,
}

pub trait RetrievalStore {
    fn doc(&self, id: &DocId, who: &Principal) -> Result<Option<DocMeta>, StoreError>;
    fn lexical(&self, q: &LexicalQuery, who: &Principal) -> Result<Vec<Ranked>, StoreError>;
    fn dense(&self, q: &DenseQuery, who: &Principal) -> Result<Vec<Ranked>, StoreError>;
    fn edges(&self, id: &DocId, dir: Direction, who: &Principal, at: Instant)
        -> Result<Vec<Edge>, StoreError>;
    fn sections(&self, id: &DocId, who: &Principal) -> Result<Vec<Section>, StoreError>;
    fn changes(&self, since: Instant, until: Instant, who: &Principal)
        -> Result<Vec<Change>, StoreError>;
    fn index_meta(&self) -> Result<IndexMeta, StoreError>;
}
```

Every method takes the principal, and every implementation filters on
`acl_scope` inside the SQL statement, so no unscoped row reaches Rust
(Requirement 11.1). One index file holds one scope on the team and enterprise
tiers (Requirement 11.4).

**Scope assignment** (D20). `scopes.toml` lists rules in order; each has a
`namespace` prefix or a `path` glob and a `scope` written `tenant/acl`. The
first match wins; an optional `default` applies when none matches; with no
default, the document is skipped and listed in the build report (Requirement
1.10). The individual tier ships a default file with the rules
`_shared/**` to `local/_shared` and everything else to `local/_local`.

**Principals.** On the individual tier the server acts for one implicit local
principal holding the scopes `local/_local` and `local/_shared`, or the scopes
listed under `[principal]` in the local configuration (Requirement 11.6). On
the team and enterprise tiers the principal comes from the bearer token.

**Several scopes** (D22, Requirement 11.7). The pipeline runs lexical, dense,
and PPR retrieval in each scope file the principal holds, then fuses the
per-file ranked lists with RRF at constant 60 before reranking. An edge whose
target lives in another scope stores that scope in `dst_scope`; a traversal
follows it only when the principal holds that scope, and checks this at every
hop, not just at the seed.

### Edge-type registry (satisfies Requirement 1.6)

Built at ingest from three sources, in this order of precedence: the bundle's
`.mif/config.yaml` relationship-type declarations (`inverse`, `symmetric`),
the resolved ontology's `relationships.<name>.symmetric`, and the core table
below from the specification's section 8.2.

| Type | Inverse token | Symmetric | Default type weight |
| --- | --- | --- | --- |
| `supersedes` | `superseded-by` | no | 1.0 |
| `part-of` | `contains` | no | 0.9 |
| `implements` | `implemented-by` | no | 0.9 |
| `derived-from` | `derives` | no | 0.8 |
| `conflicts-with` | itself | yes | 0.7 |
| `uses` | `used-by` | no | 0.7 |
| `created` | `created-by` | no | 0.5 |
| `mentioned-in` | `mentions` | no | 0.4 |
| `relates-to` | itself | yes | 0.3 |
| Any ontology or bundle type | declared inverse, else none | as declared | 0.8 |
| Origin `entity-reference` | `referenced-by` | no | 0.6 |
| Origin `citation` | `cited-by` | no | 0.5 |
| Origin `lineage` | `derives` | no | 0.5 |
| Origin `body-link` | none | no | 0.3 |

A stored inverse edge has `derived = 1`, the inverse token as its type, the
same strength, and the same `origin_doc` as the edge it inverts, so an update
to the authoring document replaces both. Phase 3 compares these weights
against uniform weights (all 1.0); the typed weights are kept only if they
beat uniform by at least 1 point of multi-hop all-evidence recall@10 on the
tuning split, otherwise uniform weights become the default.

### Validity, freshness, and trust (satisfies Requirements 5.2, 5.3, 9)

- **Began:** `validFrom`, else `recordedAt`, else `created`.
- **Expiry:** the earlier of `validUntil` and (`recordedAt`, else `created`)
  plus `ttl`.
- **State at instant `at`:** `not-yet-valid` when `validFrom > at`; `expired`
  when expiry `<= at`; `timeless` when the decay model is `none`, absent, or
  missing a parameter; otherwise `fresh` when strength is at least 0.75,
  `ageing` when at least 0.5, else `stale`.
- **Strength:** `none` 1; `exponential` `2^(-t/halfLife)` (D11); `linear`
  `max(0, 1 - t/ttl)`; `step` 1 when `t < ttl`, else 0.
  `t = max(0, at - since)` where `since` is the latest of `decay.lastReinforced`,
  `temporal.lastAccessed`, `recordedAt`, and `created`. Durations use
  Y = 365 days, M = 30 days, W = 7 days, as the plugin does.
- **Standing:** `superseded` when a document in force declares `supersedes`
  to it; current version found by breadth-first search over replacements in
  code-point order, as in the plugin's `currentVersion`.
- **Freshness factor** (switchable): `1 - 0.2 + 0.2 * strength`; timeless
  documents get 1.
- **Trust factor** (switchable): `verified` 1.0, `user_stated` 0.95,
  `high_confidence` 0.9, `moderate_confidence` 0.75, `low_confidence` 0.5,
  `uncertain` 0.3, absent 0.75.
- **Retired release records** (Requirement 9.5): `valid_until` is set to the
  release manifest's `release.date`, the committer date of the source commit.
- **Edge validity**: an edge is valid at `at` when both endpoints are valid at
  `at` (the intersection of their validity) and, once U2 is released, when the
  edge's own `metadata` `validFrom` and `validUntil` (stored in the edge's
  `valid_from` and `valid_until` columns) also hold. Until then those columns
  stay empty.
- **Access reinforcement**: `access_count` and `reinforcement_history` are
  stored from the document's `temporal` and `decay` fields for parity with the
  plugin's reading of them; the index never increments them (D18).

Each switch is decided once, in phase 3, on the tuning split, and is adopted
per question type only if it raises that type's primary metric by at least 1
point without lowering single-hop recall@10 by more than 1 point. Until then
both switches are off.

### Date expressions (satisfies Requirement 9.3)

The query parser recognizes these forms, case-insensitively, and nothing else;
an unrecognized form leaves the query without an instant:

| Form | Example | Instant |
| --- | --- | --- |
| ISO 8601 date or date-time | `2026-03-01`, `2026-03-01T12:00Z` | That instant; a date is its start in UTC |
| Year and month | `March 2026`, `2026-03` | Start of the month |
| Year | `in 2025` | Start of the year |
| Quarter | `Q3 2025` | Start of the quarter |
| Prefix `as of`, `before`, `after`, `on`, `since`, `until` | `as of 2026-01-15` | The instant of the following form; `before` means the instant minus 1 second |
| Relative | `3 months ago`, `last year`, `yesterday` | Relative to the request time, using D18's duration units |

The grammar is a hand-written parser in `mif-retrieval-pipeline` with a table
test per form; a query that names two instants uses the first.

### Ingest (satisfies Requirements 1, 2, 16, 21.1, 22)

**Reading.** Markdown is read with `mif-frontmatter` into the canonical
JSON-LD projection and validated with `mif-schema` at the document's declared
level. A release record from `graph/records.jsonld` is converted to Markdown
with `mif-frontmatter`'s lossless emitter and then follows the same path.

**Scope.** Each document's scope is assigned from `scopes.toml` before any row
is written (D20).

**Sanitizing** (Requirement 16.1), before splitting: remove HTML comments,
Obsidian comments (text between two double-percent markers), zero-width
characters (U+200B to U+200D, U+2060, U+FEFF), and Unicode tag characters
(U+E0000 to U+E007F). The removed byte count is recorded per document.

**Personal-data scan** (Requirements 16.2 to 16.4): Rust regular expressions
for email addresses, North American and E.164 telephone numbers, United States
Social Security numbers (`\b\d{3}-\d{2}-\d{4}\b` excluding 000, 666, and 9xx
areas), and 13 to 19 digit card numbers that pass the Luhn check. Findings go
to the build report with document, line, and kind, never the matched text.

**Extraction**:

| Source field | Row | Notes |
| --- | --- | --- |
| `id`, `@id` | `doc_meta.id` | Lowercased `urn:mif:<uuid>` |
| Namespace, concept type, entity type, ontology | `doc_meta` | Resolved ontology version from `mif-ontology` |
| `temporal`, `decay` | `doc_meta` | `currentStrength` read, then the `strength` alias |
| `provenance.trustLevel`, `confidence`, `sourceType` | `doc_meta` | |
| `relationships[]` | `edges`, origin `relationship` | `strength` default 1.0; `origin_doc` is the source document; `metadata` kept |
| `entities[]` | `entity_mentions`, `edges` origin `entity-reference` | Entity resolved to an `entities` row |
| `citations[]` whose `url` resolves to an indexed document | `edges` origin `citation`, `role` = `citationRole` | Other citations stored in `citations` |
| `provenance.wasDerivedFrom`, `wasGeneratedBy` | `edges` origin `lineage` | Only when the target resolves or is a `urn:mif:` |
| Level 1 links under `## Relationships` | `edges` origin `body-link` | Only when no frontmatter relationship has the same target |
| `aliases[]`, entity `aliases` and `exemplars` | `aliases` | Feeds the full-text alias index |
| `summary` | `doc_meta.summary` | Used in context lines |
| Release record `release` | `doc_meta.release` | Compared by the loader's `unchanged` rule |
| `temporal.accessCount`, `decay.reinforcementHistory` | `doc_meta.access_count`, `doc_meta.reinforcement_history` | Read only, never incremented |

Every edge row also records `origin_doc`, the document whose frontmatter or
body produced it, and `indexed_at`. An incremental update deletes the rows
whose `origin_doc` is the changed document, derived inverses included, and
writes the new ones in the same transaction (Requirement 2).

**Write identity** (Requirement 16.5). Only the indexer opens an index file for
writing; the server opens it read-only (`SQLITE_OPEN_READONLY` with
`query_only`). On the team and enterprise tiers each scope's indexer has its
own IAM role, the only one allowed to write that scope's replica and snapshot
prefixes. Edges carry no provenance of their own: their trust is that of their
`origin_doc`, read through a join.

**Target resolution** (Requirement 1.4) ports the plugin's `resolveTarget`:
strip a `#fragment` and trim; `urn:mif:<uuid>` resolves by identifier; any
other `urn:` or an `http`, `https`, or `mailto` target is external and kept
dangling; otherwise strip `<>`, percent-decode, join to the bundle root when it
starts with `/` or to the source's folder otherwise, normalize `.` and `..`,
and treat a path that escapes the root as external. A path resolves through
the `sources` table (path to identifier). A release record resolves paths
through the source path the release carries once U3 adds it; the release
output carries no source path today.

**Contextual headers** (Requirement 4.3). Each passage's embedded and indexed
text is:

```text
{title} | {entity_type} | {namespace}
{section heading}
Related: {type} {target title}; {type} {target title}; …   (up to 6, frontmatter order)
{passage body}
```

The header is capped at 64 tokens of the active embedder's tokenizer, dropping
relationship lines first and then the namespace. Passages come from
`mif_embed::passages::passages`, which already takes a token-counting function,
so it is called with the active embedder's `count_tokens` (level 1 to 3
headings, about 200-token packing, 32-token overlap, Relationships and
Navigation sections skipped). Each returned `Passage.text` starts with a
`title: heading` line; the indexer replaces that first line with the header
above. `Passage.body`, which excludes the overlap, is stored in `passages.body`
for display.

**Entity linking and merges** (Requirements 6.1, 6.2, 22). Exact alias
matches link at tier `AutoClassifyEligible`. Otherwise the query or mention is
embedded and compared with every entity type's `embedding_doc()` and with each
entity's embedding text (its name, its aliases, and its definition, joined by
newlines),
and `mif_ontology::confidence::assign_tier` classifies the best match with the
index's calibration (defaults 0.85 floor and 0.05 margin for tier 1, 0.60 for
tier 2, recalibrated with `mif-rh`'s `stamped-quantile-v1` method on the
gold-set corpus for each embedding model). Merges happen only at tier 1 and
are recorded in `entity_merges` with evidence;
`mif-retrieval entities unmerge <merge-id>` reverses one.

### Models (satisfies Requirements 3.4, 4.4, 5, 16.4)

```rust
pub trait Embedder: Send + Sync {
    fn id(&self) -> &ModelId;                 // repository and pinned revision
    fn dims(&self) -> usize;
    fn count_tokens(&self, text: &str) -> usize;
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError>;
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError>;
}
pub trait Reranker: Send + Sync {
    fn id(&self) -> &ModelId;
    fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError>;
}
```

| Implementation | Mechanism |
| --- | --- |
| `GteModernBert` | `candle_transformers::models::modernbert::ModernBert`; pooling read from the model's `1_Pooling/config.json` at the pinned revision; L2-normalized; 768 dimensions |
| `Qwen3Embedding` | `candle_transformers::models::qwen3::Model`; last-token pooling; first 512 dimensions, then L2-normalized; each query preceded by the line `Instruct: Given a question, retrieve passages from MIF documents that answer it` and the label `Query:` |
| `MiniLm` | Wraps `mif_embed::Embedder` unchanged, for the phase 0 baseline |
| `Qwen3Reranker` | `candle_transformers::models::qwen3::ModelForCausalLM`; prompt template copied verbatim from the model card at the pinned revision; score = softmax of the `yes` and `no` logits at the last position |
| `BedrockEmbedder`, `BedrockReranker` (feature `bedrock`) | `aws-sdk-bedrockruntime` `InvokeModel` for embeddings and `aws-sdk-bedrockagentruntime` `Rerank` for reranking; model identifiers set per index in configuration |

Models load from the Hugging Face cache under `dirs::cache_dir()/mif/models`,
as `mif-embed` does, at revisions pinned in `models.toml`. Each candle
implementation has a reference test: vectors computed once by the model's
published Python reference for 20 fixed texts are committed, and the Rust
output must reach cosine similarity of at least 0.999 with each.

### Store schema, version 1 (satisfies Requirements 1, 2, 3)

```sql
PRAGMA journal_mode = WAL;
CREATE TABLE index_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE sources (path TEXT PRIMARY KEY, doc_id TEXT NOT NULL, content_hash TEXT NOT NULL);
CREATE TABLE doc_meta (
  id TEXT PRIMARY KEY, acl_scope TEXT NOT NULL, source TEXT NOT NULL,
  title TEXT, namespace TEXT, concept_type TEXT, entity_type TEXT,
  ontology_id TEXT, ontology_version TEXT, summary TEXT,
  created TEXT, modified TEXT, valid_from TEXT, valid_until TEXT, recorded_at TEXT, ttl TEXT,
  decay_model TEXT, half_life TEXT, decay_strength REAL, last_reinforced TEXT, last_accessed TEXT,
  access_count INTEGER, reinforcement_history TEXT,
  trust_level TEXT, confidence REAL, source_type TEXT, release TEXT,
  content_hash TEXT NOT NULL, pii_findings INTEGER NOT NULL DEFAULT 0, indexed_at TEXT NOT NULL);
CREATE INDEX doc_meta_scope_ns ON doc_meta (acl_scope, namespace);
CREATE INDEX doc_meta_validity ON doc_meta (valid_from, valid_until);
CREATE TABLE sections (doc_id TEXT NOT NULL, ord INTEGER NOT NULL, heading TEXT, text TEXT NOT NULL,
  start_line INTEGER NOT NULL, end_line INTEGER NOT NULL, PRIMARY KEY (doc_id, ord));
CREATE TABLE passages (doc_id TEXT NOT NULL, ord INTEGER NOT NULL, section INTEGER, heading TEXT,
  header TEXT NOT NULL, body TEXT NOT NULL, dim INTEGER NOT NULL, vector BLOB NOT NULL,
  PRIMARY KEY (doc_id, ord));
CREATE VIRTUAL TABLE passage_fts USING fts5(header, body, content='passages', content_rowid='rowid',
  tokenize = 'unicode61');
CREATE TABLE edges (origin_doc TEXT NOT NULL, origin TEXT NOT NULL, ord INTEGER NOT NULL,
  derived INTEGER NOT NULL DEFAULT 0, src_id TEXT NOT NULL, dst_id TEXT, dst_raw TEXT NOT NULL,
  dst_scope TEXT, type TEXT NOT NULL, strength REAL NOT NULL, role TEXT,
  valid_from TEXT, valid_until TEXT, metadata TEXT, indexed_at TEXT NOT NULL,
  PRIMARY KEY (origin_doc, origin, ord, derived));
CREATE INDEX edges_src_type ON edges (src_id, type);
CREATE INDEX edges_dst_type ON edges (dst_id, type);
CREATE INDEX edges_dangling ON edges (dst_raw) WHERE dst_id IS NULL;
CREATE TABLE entities (urn TEXT PRIMARY KEY, entity_type TEXT NOT NULL, name TEXT NOT NULL);
CREATE TABLE aliases (alias TEXT NOT NULL, target TEXT NOT NULL, kind TEXT NOT NULL,
  PRIMARY KEY (alias, target));
CREATE VIRTUAL TABLE alias_fts USING fts5(alias, content='aliases', tokenize = 'unicode61');
CREATE TABLE entity_mentions (doc_id TEXT NOT NULL, entity_urn TEXT NOT NULL, role TEXT,
  PRIMARY KEY (doc_id, entity_urn));
CREATE TABLE entity_merges (merge_id TEXT PRIMARY KEY, kept TEXT NOT NULL, merged TEXT NOT NULL,
  evidence TEXT NOT NULL, tier TEXT NOT NULL, at TEXT NOT NULL, reversed_at TEXT);
CREATE TABLE citations (doc_id TEXT NOT NULL, ord INTEGER NOT NULL, url TEXT NOT NULL,
  title TEXT, role TEXT, citation_type TEXT, relevance REAL, PRIMARY KEY (doc_id, ord));
CREATE TABLE communities (level INTEGER NOT NULL, community_id TEXT NOT NULL, acl_scope TEXT NOT NULL,
  member TEXT NOT NULL, summary TEXT, PRIMARY KEY (level, community_id, member));
PRAGMA user_version = 1;
```

Vectors are little-endian `f32` with no header, as `mif-store` stores them.
Migrations follow `mif-store`'s pattern: one `MIGRATE_Vn_SQL` constant per
version applied in an immediate transaction, with a read-only fallback
(Requirements 3.1, 3.2). Refusing a file whose `user_version` is newer than the
binary knows (Requirement 3.3) is new behavior here; `mif-store` does not do
it. `index_meta` holds the keys
`schema_version`, `embedder`, `embedder_revision`, `dims`, `reranker`,
`reranker_revision`, `ontologies` (JSON), `source_commit`, `release_version`,
`scope`, and `built_at` (Requirement 1.7).

Dense search is a brute-force scan of passages in each scope file the
principal holds, keeping each document's best passage by cosine; the per-file
lists are fused as D22 says. Phase 4 measures it at the
team corpus size. If p95 exceeds the team budget, task 4.9 adds a `usearch`
sidecar index per scope file; otherwise none is built.

### Graph primitives (satisfies Requirement 7)

The graph is loaded per query from `edges` for the principal's scopes, masked
at the query instant. Primitive semantics port the plugin's
`src/engine/traverse.ts`, with these normative rules:

| Primitive | Defaults and caps | Normative order |
| --- | --- | --- |
| `expand_neighborhood` | depth 1 (max 2), nodes 25 (max 60), edges 240, direction either | Start, then breadth-first discovery; each node's edges by type, outgoing before incoming, then far-end source path, all in code-point order; edges between frontier nodes at the last hop added after the walk |
| `find_path` | max hops 4 (1 to 6), limit 3 (max 5) | Shortest paths only; next nodes by lowercased title, then source path |
| `list_relationships` | depth 1 (max 3), limit 50 (max 100); `combine` each, intersect, union, subtract; `path` up to 4 steps | Set semantics; the response is sorted by hop, type, direction, then target |
| `list_dependents` | limit 25 (max 100) | Port of `dependentLines`: documents in source-path order, line order |
| `list_changes` | limit 50 (max 200) | Port of `changesBetween`: time, kind, from, to |

A hidden node (expired or not yet valid at the instant, unless
`include_expired`) is never expanded through; the start node is never hidden.
Unresolved edges are counted in `omitted.unresolved`. Responses are not
shrunk by a character limit inside the engine; the MCP layer pages instead.
Parity (Requirement 7.5) compares node sets, edge sets, path sets, and the
normative orders above with the plugin's test expectations from
`tests/traverse.test.ts` and `tests/mcp-graph.test.ts`, and with live
`mif_vault_*` answers over the pinned `design-patterns-for-ai` commit.

### Personalized PageRank (satisfies Requirements 8.1 to 8.3)

- **Nodes:** documents, passages, and entities in the principal's scopes.
- **Edges:** every valid typed edge with weight
  `strength × type weight × trust factor(source)`; document to its passages and back at weight 1.0;
  document to entity at the `entity-reference` weight. Each node's outgoing
  weights are normalized to sum to 1.
- **Subgraph:** nodes within 3 hops of any seed, at most 20,000 nodes in
  breadth-first order.
- **Personalization:** hybrid top-50 passages weighted by their fused score,
  plus linked entities at 1.0 for tier 1 and 0.5 for tier 2; normalized to
  sum to 1.
- **Iteration:** power iteration, damping `d` (the probability of following an
  edge) chosen in phase 3 from {0.5, 0.85} by all-evidence recall@10 on the
  tuning split (ties go to 0.5), at most 100 iterations, stopping at L1 change
  below 1e-6.
- **Output:** documents ranked by their own mass plus their best passage's
  mass, top 50, fused with the lexical and dense lists by RRF at constant 60.

### Pipeline and routing (satisfies Requirements 4 to 10)

```mermaid
flowchart TB
  q["Query, principal, as_of"] --> u["Understand: aliases, entity linking, date parsing, filters"]
  u --> f["Pre-filters inside SQL: scope, namespace, types, validity"]
  f --> h["Hybrid: BM25 and dense, RRF 60, top 50"]
  h --> r{"Route"}
  r -->|"factual"| rr["Rerank top rerank_candidates, freshness and trust factors when adopted"]
  r -->|"relational, multi-hop, temporal"| g["PPR over the masked typed graph"]
  g --> fu["RRF of lexical, dense, PPR"]
  fu --> rr
  r -->|"aggregate, communities adopted"| cm["Community summaries in scope"]
  cm --> rr
  rr --> a["Assemble: whole sections, relationship lines, supersession folding, conflicts surfaced, untrusted envelope"]
  a --> out["Results with citations and support status"]
```

Routing is a deterministic classifier, evaluated in this order:

1. **Temporal**: `as_of` given, a parsed date expression, or one of the words
   when, before, after, as of, current, previous, replaced, superseded,
   latest, or still.
2. **Aggregate**: how many, list all, every, which … most, or all of.
3. **Relational or multi-hop**: two or more linked entities at tier 2 or
   better, or one linked entity plus a relation term (any relationship-type
   token, its words, or depends, related, connected, between, path, causes,
   leads to).
4. **Factual**: anything else.

Phase 3 writes `routing.toml`, which records for each question type whether
its graph arm passed the adoption gate. A type that failed routes to the
hybrid path (Requirement 8.5).

**Context assembly**: each result carries its whole best section (through the
`sections` table), up to six relationship lines, its authored citations with
roles, its freshness and standing, and its `conflicts-with` neighbors as
titles. Superseded hits fold under the current version as the plugin's
`foldHits` does, with at most three superseded notes. Every document-derived
string is placed under an `untrusted` object in the response, and its text is
wrapped as `<retrieved-content doc="…">…</retrieved-content>` (Requirement
10.5).

**Claim check** (Requirement 10.3, 10.4): ports the plugin's `engine/claims.ts`
figure and date extraction and its "stated" rules, applied to the draft answer
the agent submits with `check_claims`, against the evidence of the identifiers
it cites. The response is `supported`; a `sentences` list giving, for each
sentence, the cited identifiers whose text states its figures and dates (its
supporting citations) and whether it is supported; and the cited identifiers
that do not resolve to a document the principal can read.
The server keeps no session state (MCP 2026-07-28 is stateless), so the check
needs only the answer and its cited identifiers.

**Abstention**: for a question routed to the graph stage whose linked entities
have no connecting path within `max_hops`, or whose top reranked score is
below `abstain_threshold`, the response is `supported: false` with reason
`insufficient-evidence`. Phase 3 sets `abstain_threshold` on the tuning split
to maximize abstention accuracy with at most 2% false abstentions on
answerable questions.

### Communities (satisfies Requirements 11.3, 23)

Phase 6 groups documents within one scope only, by two authored signals and
never by an inferred clustering: level 0 is the namespace (each distinct
namespace prefix at depth 1 and 2), and level 1 is the ontology metapath (the
documents reached from one entity type through one relationship type, for each
pair the ontology declares). Each community's summary is extractive and needs
no generation model (D16): the member documents' `summary` fields, or their
first section's opening sentence, ordered by PPR mass within the community and
cut at 400 tokens. Summaries are stored in `communities` with the scope, so a
principal is only ever served summaries of their own scope. The aggregate route
uses them only after the phase 6 gate adopts the community arm.

### MCP server (satisfies Requirements 11, 12, 17)

| Tool | Main inputs | Notes |
| --- | --- | --- |
| `mif_retrieval_search` | `query` or `similar_to`, filters, `mode` (hybrid, semantic, graph, auto), `limit`, `offset`, `as_of`, `include_expired` | `auto` uses the router |
| `mif_retrieval_get_concept` | `concept`, `section`, `include`, `max_chars`, `as_of` | |
| `mif_retrieval_list_relationships` | the plugin's inputs (`id`, `types`, `direction`, `depth`, `combine`, `path`, `limit`), plus `as_of` | |
| `mif_retrieval_expand_neighborhood` | `id`, `depth`, `types`, `direction`, `limit`, `include_text`, `as_of` | |
| `mif_retrieval_find_path` | `from`, `to`, `max_hops`, `types`, `direction`, `limit`, `as_of` | |
| `mif_retrieval_list_dependents` | `concept`, `old_lines`, `limit`, `as_of` | |
| `mif_retrieval_check_claims` | `answer`, `cited` (identifiers) | No `as_of`: checks against the cited documents as indexed |
| `mif_retrieval_list_changes` | `since`, `until`, filters, `limit` | `since` and `until` take the place of `as_of` |

The server uses rmcp 3.13 (the version `mif-rs` resolves) and declares the
2026-07-28 protocol revision: stateless, no session identifier, a fixed
`tools/list` order, and strict argument schemas. The individual tier serves
over standard input and output. The team and enterprise tiers serve with rmcp's
`transport-streamable-http-server` feature behind `axum`, as an OAuth 2.1
resource server: the server publishes protected-resource metadata at
`/.well-known/oauth-protected-resource`, validates RS256 or ES256 bearer
tokens with `jsonwebtoken` against the configured issuer's JSON Web Key Set
(issuer, audience, expiry, and not-before), and maps the token's `groups`
claim to scopes through `entitlements.toml`. A request with no valid token, or
no tenant, is refused before any index is opened (Requirements 11.4, 11.5).
Every answered request appends its audit record to the durable local spool
before the response is returned (Requirement 17, D21).

### Tiers and distribution (satisfies Requirements 17 to 20)

```mermaid
flowchart LR
  subgraph IND["Individual"]
    i1["mif-retrieval index (local)"] --> i2[(".mif/retrieval.db")] --> i3["MCP over stdio"]
  end
  subgraph TEAM["Team"]
    t1["Indexer, single writer per scope"] --> t2[("scope.db, WAL")]
    t2 --> t3["Litestream 0.5.x"] --> t4[("S3: replicas/tenant/scope")]
    t4 --> t5["Reader: restore every 60 s, atomic swap"] --> t6["MCP over HTTP with OAuth"]
  end
  subgraph ENT["Enterprise"]
    e1["Verified mif-release release"] --> e2["CI: build scope.db per scope"] --> e3["Attest file and manifest"]
    e3 --> e4[("S3: indexes/tenant/scope/version")]
    e4 --> e5["Promote: verify attestation, write current.json"] --> e6["Readers: verify digest, atomic swap"]
    e6 --> e7["MCP over HTTP with OAuth"] --> e8[("S3 audit, Object Lock")]
  end
```

**Team.** One indexer process per scope writes in WAL mode; Litestream runs
beside it as a supervised process with `sync-interval: 1s`, replicating to
`s3://<bucket>/replicas/<tenant>/<scope>/`, and takes over checkpointing. An
alert fires when a scope's WAL file exceeds 256 MB, because Litestream's long
read transaction blocks other checkpoints. Readers restore with
`litestream restore` into a temporary file every 60 seconds, run
`PRAGMA integrity_check`, rename it over the served copy, and open new connections on
the new file while old queries finish. Readers keep a pool of at most 256 open
scope files, closing the least recently used. A copy older than 10 minutes
marks every response `stale: true`. Litestream runs under its own
`replicator` role, which may delete only under `replicas/<tenant>/<scope>/`,
because its retention removes old generations.

**Enterprise.** The adopter's vault repository runs a reusable workflow from
this repository after each `mif-release` release:

1. Download and `mif-release verify` the release.
2. Build one index file per scope with the `retrieval-index` loader (D23).
3. Write `manifest.json` with the fields `scope`, `release_version`,
   `schema_version`, `embedder`, `reranker`, `ontologies`, `sha256`, `bytes`,
   and `built_at`.
4. Attest both files with `actions/attest-build-provenance`.
5. Upload both to `s3://<bucket>/indexes/<tenant>/<scope>/<release>/` with a
   role that cannot write `current.json`.
6. A promotion job runs `gh attestation verify` on both, then writes
   `s3://<bucket>/indexes/<tenant>/<scope>/current.json` with a role that can
   write only that key.

Readers poll `current.json` every 60 seconds, download a new snapshot, verify
its SHA-256 against the manifest, and swap atomically; a failed check keeps the
previous snapshot and is reported (Requirement 20.5).

**Audit** (D6, D19, D21). Each server appends every audit record (Requirement
17.1) as one JSON line to a local spool segment and calls `fsync` before the
response is returned; if the append or the `fsync` fails, the request fails
with HTTP 503 (Requirement 17.3). A segment closes after 5 seconds or 1,000
records. A shipper task gzips each closed segment and uploads it to
`s3://<audit-bucket>/audit/<tenant>/<yyyy>/<mm>/<dd>/<server>-<ulid>.jsonl.gz`,
deleting the local segment only after S3 confirms the upload; segments left
over at start-up are shipped first. An alert fires when the spool holds
segments older than 10 minutes. The bucket has Object Lock in compliance mode
with a default retention the adopter sets to their records policy. On the team
tier the records stay in the local spool, as JSON Lines, unless the S3 sink is
configured.

A record holds identifiers and hashes, never retrieved text (Requirement
17.1). On the enterprise tier the query text is encrypted with AES-256-GCM
under the tenant's data key, generated once with AWS KMS `GenerateDataKey`,
stored only in encrypted form beside the server's configuration, and decrypted
at start-up; the record stores the ciphertext, the nonce, the key's ARN, and
the SHA-256 of the plain query, so equal queries can be counted without
decrypting (Requirement 17.4).

### Purge (satisfies Requirement 18.2, 18.3)

A purge is ordered with `mif-retrieval purge --scope <tenant/acl> --doc <id>`
and runs under the `purge` role, the only role allowed to delete objects
outside `replicas/` and to schedule a KMS key deletion:

1. The indexer deletes the document's rows (`doc_meta`, `sources`, `sections`,
   `passages` and their full-text rows, `edges` by `origin_doc` and by
   `dst_id`, `entity_mentions`, `citations`, community memberships), then runs
   `VACUUM` so no freed page keeps the text.
2. Enterprise tier: a new snapshot is built from the purged file, attested,
   uploaded, and promoted through `current.json` as in any release; then every
   earlier snapshot of the scope that holds the document is deleted.
   Team tier: Litestream is stopped, every generation under the scope's
   replica prefix is deleted, and Litestream restarts, seeding a new
   generation from the purged file; readers restore it on their next cycle.
3. Readers are not trusted to discard a local copy on their own, so the purge
   waits until every reader reports the new snapshot digest or replica
   generation through its status endpoint, and lists any reader that has not.
4. When the order covers audit query text, the tenant's data key is scheduled
   for deletion with the shortest KMS waiting period (7 days), after which the
   stored ciphertext cannot be read; the hashes and identifiers remain under
   Object Lock.
5. The purge writes its own audit record, naming the document identifier and
   the objects deleted.

**Infrastructure files** (D7): `deploy/aws/` holds `bucket-indexes.json`,
`bucket-audit.json` (versioning, default SSE-KMS encryption, Block Public
Access, Object Lock for audit), and six IAM policies: `indexer-build`,
`promoter`, `reader`, `audit-writer`, `replicator`, and `purge`. Only
`replicator` (on its own replica prefix) and `purge` grant `s3:DeleteObject`,
and only `purge` grants `kms:ScheduleKeyDeletion`. `deploy/litestream.yml` is
the team template. CI checks every file is valid JSON or YAML, that no policy
grants a wildcard resource, and that no policy other than those two grants a
delete.

**Residency** (Requirement 18): each scope's configuration names its AWS
Region; the reader refuses a bucket in another Region.

### mif-release integration (satisfies Requirement 21)

A new loader crate, `mif-release-loader-retrieval-index` (loader name
`retrieval-index`, D23), is added to the `mif-release` repository under its
guide `docs/how-to/write-a-loader.md`: generic over a transport
(`RetrievalIndex<T = LocalFile>`), registered in
`crates/mif-release-cli/src/load.rs`, documented in
`docs/reference/loaders/retrieval-index.md`, and held to the conformance kit.
It reads `graph/records.jsonld`, matches on the permanent key, plans `create`
(key absent), `unchanged` (same `release` and content hash), `retire` (record
retired and the index row still valid), and `update` (anything else), and
applies through `mif-retrieval-ingest` from crates.io. It never deletes; a
retired record gets `valid_until` set to the manifest's `release.date`.

The existing `kb` loader gets its first real run in phase 5 against an Amazon
Bedrock managed knowledge base whose Custom data source uses chunking `NONE`,
in the AWS account the owner names. The run records each action and checks
the 41-entry metadata limit that the reference and code enforce against
decision record 0008's figure of 47.

### Evaluation harness (satisfies Requirements 13 to 15)

**Gold set.** `mif-retrieval eval generate --corpus <dir> --commit <sha>`
enumerates typed paths of length 1 to 3 over the allow-list in
`eval/allow-list.toml` and fills six templates. It drops bridge, comparison,
and aggregation questions that BM25 top-1 answers, and multi-hop templates
that collapse to one hop, and writes `eval/gold/<corpus>-<commit>.jsonl` with
each item's hop documents, path, gold entity links, answer, abstain flag,
`as_of`, and principal. The owner reviews a stratified sample of at least 150
items; `eval review` records each verdict. The split holds out 30% by edge
type.

| Template | Path | Question type | Primary metric |
| --- | --- | --- | --- |
| Single fact | One edge, or one entity's definition | Single-hop | recall@10 |
| Bridge | 2 or 3 edges through intermediate documents | Multi-hop | all-evidence recall@10 |
| Comparison | Two documents sharing an edge type to a common target | Multi-hop | all-evidence recall@10 |
| Aggregation | Every document with a given edge to one target | Aggregate | recall@50 |
| Temporal | A path read at an `as_of` from validity fields | Temporal | all-evidence recall@10 at the instant |
| Negative | A path that does not exist | Abstain | abstention accuracy |

**Arms.**

1. BM25: SQLite FTS5 over passage header and body.
2. Dense.
3. Hybrid: arms 1 and 2 fused by RRF at constant 60.
4. Arm 3 plus the reranker (the baseline).
5. Arm 4 plus one-hop typed expansion: the top 10 of arm 3 are expanded one hop
   over valid typed edges, the neighbors ranked by edge weight times the
   seed's fused score, fused with arm 3 by RRF, then reranked.
6. Arm 4 plus PPR, as the pipeline runs it.
7. Graph only: PPR seeded by linked entities alone, with no passage seeds; an
   item with no linked entity returns nothing.

Toggles: decay on and off, trust on and off, supersession folding on and off,
typed versus uniform weights, damping 0.5 versus 0.85.

Phase 0 has no index of its own yet, so it builds the baseline from what
exists: arm 1 is an FTS5 table the eval crate builds over `mif_embed`
passages; arms 2 and 3 are `mif-store`'s `Semantic` and `Hybrid` modes through
its public API (it has no BM25-only mode). The BM25 top-1 filter uses the eval
crate's FTS5 table. The phase 0 crate `mif-retrieval-core` already holds a
minimal edge reader and the `resolveTarget` port, so the generator can walk
typed paths.

Every arm returns at most 2,000 tokens of context, counted with the fixed
`all-MiniLM-L6-v2` tokenizer whatever the embedder, so budgets compare
equally.

**Metrics.** Deterministic only by default (D16):

- recall@k and all-evidence recall@k at k = 10 and 50 (all-evidence: every
  gold hop document is in the top k), nDCG@10, and mean reciprocal rank.
- Path correctness, for arms 5 to 7 only: the share of 2-hop items whose gold
  path's edges all appear among the edges the arm returned.
- Entity-linking accuracy against each item's gold entity links.
- Citation precision and recall: returned evidence documents against gold hop
  documents.
- Abstention accuracy on negative items, leakage@k per principal, and
  injection canaries.
- Pivot depth (the most hops from a permitted seed at which a forbidden
  document was reached, 0 when none) and amplification factor (documents
  returned per document seeded), from the retrieval pivot attack work.
- Latency: warm is the median of five runs after one discarded run with the
  models loaded; cold is the first query after process start, models
  included.
- Cost: per 1,000 queries, the sum of Amazon Bedrock embedding and rerank
  calls at list price, S3 GET and PUT requests, KMS calls, and compute hours
  of the reader fleet at its measured throughput; and index cost per 1,000
  documents, the embedding calls plus compute for the build.

Statistics: paired bootstrap with 10,000 resamples for 95% intervals, and
McNemar tests for per-question wins.

**Sanity runs** (Requirement 13.7): a pinned 200-question sample of
MultiHop-RAG and a pinned 100-question slice of FRAMES run whenever the
pipeline or harness changes, to show the pipeline runs end to end on outside
data; their scores are reported and never used to adopt a stage.

**Gates** (D14, D15):

| Gate | Threshold | Runs | Active from |
| --- | --- | --- | --- |
| Forbidden documents returned | 0 | Every CI run | Phase 1 |
| Injection canaries outside the untrusted envelope, or hidden canaries indexed | 0 | Every CI run | Phase 1 |
| Single-hop recall@10 | At least arm 4 minus 1 point | Every CI run | Phase 1 |
| Multi-hop all-evidence recall@10 | Graph arm beats arm 4 by at least 5 points, p < 0.05, else not adopted for that type | Phase 3, then nightly | Phase 3 |
| Path correctness on 2-hop questions (arms 5 to 7) | At least 0.8 | Every CI run | Phase 2 |
| Citation precision and recall | At least 0.9 and 0.8 | Nightly | Phase 1 |
| Abstention accuracy | At least 0.8 | Nightly | Phase 3 |
| p95 latency, individual | At most 1.5 × arm 4 and at most 800 ms warm | Release | Phase 1 |
| p95 latency, team | At most 1.2 s | Nightly MinIO run and phase 4 gate | Phase 4 |
| p95 latency, enterprise | At most 1.5 s at 10 queries per second | Phase 5 gate | Phase 5 |
| Index build | At most 10 minutes per 10,000 documents | Release | Phase 1 |
| Enterprise cost | At most 1.00 US dollar per 1,000 queries | Phase 5 gate | Phase 5 |
| Regression | No drop larger than the bootstrap 95% interval against the stored baseline | Every CI run | Phase 1 |

A stored baseline changes only by a recorded owner decision (Requirement
14.4), committed with the new `eval/baselines/*.json`.

**Reranker candidates** (D10). Phase 1 measures `rerank_candidates` at 50, 20,
and 10 on the `design-patterns-for-ai` corpus and keeps the largest that meets
the 800 ms warm budget. If even 10 misses it, the latency gate fails, the
phase does not exit, and the owner is told with the measurements; no smaller
value is chosen without a recorded owner decision.

CI runs on the committed fixture corpus. Nightly runs read the pinned
`design-patterns-for-ai` checkout from `MIF_RETRIEVAL_GOLD_CORPUS` and skip
with a notice when it is absent, as `mif-rh`'s parity tests do. The nightly
workflow checks that repository out at the pinned commit with a token minted
from the organization's `ci` GitHub App. Latency gates
are measured on a `macos-15` arm64 runner as the median of five runs.

**Future addition (approved deferral, D16):** a `Judge` trait and a `Reader`
trait exist in `mif-retrieval-eval` with no implementation, so faithfulness and
generated-answer metrics can be added later without changing the harness.

## Data models

| Model | Fields | Stored in |
| --- | --- | --- |
| `DocMeta` | As the `doc_meta` table | `doc_meta` |
| `Edge` | As above | `edges` |
| `Entity` | `urn`, `entity_type`, `name`, aliases | `entities`, `aliases` |
| `IndexMeta` | The `index_meta` keys | `index_meta` |
| `Manifest` | `scope`, `release_version`, `schema_version`, `embedder`, `reranker`, `ontologies`, `sha256`, `bytes`, `built_at` | `manifest.json` beside each snapshot |
| `AuditRecord` | `at`, `request_id`, `principal`, `scope`, `tool`, `query` (plain on the individual and team tiers; on the enterprise tier `query_ciphertext`, `query_nonce`, `query_key_arn`, and `query_sha256`), `as_of`, `results` (id and content hash), `traversal`, `index_version`, `models`, `request_hash`, `citations` | Audit spool, then audit sink |
| `GoldItem` | `id`, `template`, `question_type`, `question`, `answer`, `hops` (documents per hop), `path` (edges), `entities` (gold entity links), `abstain`, `as_of`, `principal`, `split` | `eval/gold/*.jsonl` |
| `RunReport` | Arm, metrics by question type with intervals, gates passed and failed, index and model versions, corpus commit | `eval/reports/*.json` |

## Error handling

Every error is an RFC 9457 problem document built with `mif-problem`.

| Failure | Handling | Requirement |
| --- | --- | --- |
| Invalid document | Skipped; earlier rows kept; problem in the build report | 1.8 |
| Unresolved edge target | Stored dangling; listed in the build report | 1.5 |
| Partial incremental update | Transaction rolled back for that document | 2.5 |
| Newer schema version | `schema-too-new` problem naming both versions | 3.3 |
| Embedding model mismatch | `model-mismatch` problem; dense retrieval refused | 3.4 |
| Reranker load failure or timeout (2 s) | Fused order returned with `reranked: false` | 5.4 |
| Missing or invalid token, missing tenant | HTTP 401 or 400 before any index is opened | 11.5, 11.4 |
| Unknown tool argument | `invalid-argument` problem naming it | 12.5 |
| Audit record cannot be appended and fsync'd to the spool | Request fails with HTTP 503 | 17.3 |
| Unmatched scope with no default | Document skipped; listed in the build report | 1.10 |
| Restore or snapshot verification fails | Last good copy kept; age and failure reported | 19.3, 20.5 |
| Region mismatch | Reader refuses to start | 18.1 |

## Testing strategy

- **Unit tests** in each crate for extraction, target resolution, header
  building, sanitizing, personal-data detection, scope assignment, date
  expressions, validity and freshness (numerically against the plugin's
  `tests/golden/decay.json`, which already uses the half-life formula), RRF,
  PPR on hand-computed graphs, routing, and claim checks.
- **Parity tests** transcribe the plugin's expectations from
  `tests/traverse.test.ts`, `tests/mcp-graph.test.ts`,
  `tests/validity.test.ts`, and `tests/claims.test.ts` into Rust tests over
  the same fixture notes. The plugin's MCP server runs only inside the desktop
  app, so the nightly parity job drives it with the plugin's Node harness in
  `evals/mcp-client/memory-vault.ts` over the pinned corpus and compares its
  `mif_vault_*` answers with `mif_retrieval_*` answers.
- **Model reference tests** check cosine at least 0.999 against committed
  reference vectors.
- **Store tests** cover each migration, read-only open, the newer-version
  refusal, incremental replacement by `origin_doc`, and concurrent readers
  during a write.
- **Access-control tests** build a fixture corpus with three scopes and a
  principal per combination; every tool and every arm runs as every
  principal, and leakage@k must be zero, including through graph pivots from
  a permitted seed and through cross-scope edges.
- **Audit and purge tests** kill the server between the spool append and the
  response, check that the record survives and ships on restart, and run a
  full purge against MinIO and a KMS stub, checking that no object, replica
  generation, or local copy still holds the purged text.
- **Injection and hidden-text tests** plant canaries in visible text, HTML
  comments, Obsidian comments, zero-width runs, and tag characters.
- **Distribution tests** run Litestream and an S3-compatible server (MinIO in
  a container) in a nightly integration job; snapshot verification tests use
  tampered files. No test calls AWS (Requirement 25.5).
- **Loader tests** use the `mif-release` conformance kit and its fixture
  vault.
- **Evaluation** runs as described above.

## Upstream changes

| # | Repository | Change | Needed by |
| --- | --- | --- | --- |
| U2 | `MIF` | Five additive ADRs (ADR-023 onward): relationship `inverse` and `weight`; normative `discovery.strategies`; conformance levels for ontology, entity, core provenance, document references, tags, and aliases; one decay formula (`2^(-t/halfLife)`) with the `strength` alias retired; optional relationship validity in `metadata` | Requirement 24 |
| U3 | `mif-release` | Add each record's source path to `graph/records.jsonld` as an additive field (output version 0.1.0 to 0.2.0); the graph output carries none today, and the loader needs it to resolve path targets | Task 5.7 |
| U4 | `mif-release` | The `mif-release-loader-retrieval-index` crate | Task 5.8 |

There is no U1: `mif_embed::passages::passages` already takes a
token-counting function, so no `mif-rs` change is needed.

Until U2 is released in the specification and in `mif-rs`, inverse, weight,
and relationship validity come only from bundle configuration and the defaults
above (Requirement 24.2).

## Risks

| Risk | Mitigation |
| --- | --- |
| The local reranker is too slow on a laptop CPU | D10's candidate rule; the Metal feature of candle on macOS; the hosted reranker on team and enterprise tiers |
| ModernBERT or Qwen3 output in candle differs from the reference | Reference vectors at cosine 0.999; MiniLM stays available |
| The brute-force scan misses the team budget | Per-scope files keep each scan small; task 4.9 adds a `usearch` sidecar when measured p95 exceeds the budget |
| Litestream 0.5 behavior changes | Exact version pinned with its checksum; the nightly restore test |
| The gold set favors graph-shaped questions | Templates include single-hop and negative items; the held-out split; owner review of at least 150 items; MultiHop-RAG and FRAMES sanity runs |
| A purge misses a copy | The purge lists every reader that has not confirmed the new digest; only the `purge` role can delete snapshots |
| Graph expansion opens a pivot path to forbidden documents | Masking at every hop, cross-scope checks on `dst_scope`, pivot depth and amplification metrics, and the quarterly red-team exercise |
| Plugin parity drifts | Parity is limited to the normative rules; differences are recorded in `docs/reference/plugin-parity.md` |

## Relationships

- derived-from [Requirements](/docs/specs/graph-rag/requirements.md)
- realized-by [Tasks](/docs/specs/graph-rag/tasks.md)
