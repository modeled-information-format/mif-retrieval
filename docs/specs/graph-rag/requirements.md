---
id: c5eeeda9-a97f-4dd9-a169-986595647011
type: semantic
created: '2026-12-16T18:50:46Z'
modified: '2026-12-16T20:30:00Z'
namespace: spec/kiro/requirements/graph-rag
title: 'Requirements: Graph Retrieval for MIF'
tags:
  - kiro
  - requirements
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
  - type: realized-by
    target: /docs/specs/graph-rag/design.md
  - type: realized-by
    target: /docs/specs/graph-rag/tasks.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF
  entity_type: requirements-set
---

# Requirements: Graph Retrieval for MIF

## Introduction

`mif-retrieval` builds one derived retrieval index from Modeled Information
Format (MIF) documents and answers queries through one retrieval pipeline:
hybrid lexical and dense retrieval, an optional graph stage over the
relationships the documents author, reranking, and context assembly with
claim checks. The same index schema and pipeline serve an individual on a
laptop, a team on a shared server, and an enterprise, behind one store trait.
The Markdown documents stay the only source of truth: every index is derived
and rebuilds from them.

The graph stages are adopted per question type only where they beat the hybrid
baseline on an in-house gold set built from the documents' own typed edges.
The design is in [design.md](design.md) and the ordered work is in
[tasks.md](tasks.md). Requirement numbers below are cited by both.

Terms used throughout:

| Term | Meaning |
| --- | --- |
| Index | The SQLite database `mif-retrieval` builds and reads |
| Principal | The authenticated caller a query is asked as |
| Scope | An access-control partition: a tenant plus an access list |
| Arm 4 | The baseline: hybrid retrieval with reciprocal rank fusion (RRF) plus the reranker |
| Gold set | The evaluation questions generated from authored typed paths |
| Plugin | The MIF Obsidian plugin, whose `mif_vault_*` tools hold today's graph retrieval |

## Requirements

### 1. Build the index from MIF documents

**User Story:** As a vault maintainer, I want one command to build a retrieval
index from my MIF documents, so that agents can query everything the
documents declare, not only their text.

**Acceptance Criteria:**

1. WHEN the indexer reads a MIF document at Level 1 or above, the indexer SHALL
   store one `doc_meta` row holding its identifier, namespace, concept type,
   entity type, ontology identifier and resolved ontology version, `created`,
   `modified`, every `temporal` field, every `decay` field, trust level,
   confidence, source type, and the access scope its scope rules assign.
2. WHEN a document declares `relationships[]`, the indexer SHALL store one edge
   per relationship with its type, strength, metadata, and origin
   `relationship`.
3. WHEN a document declares `entities[]`, `citations[]` whose URL names an
   indexed document, `provenance.wasDerivedFrom` or `wasGeneratedBy`, or Level
   1 links under `## Relationships`, the indexer SHALL store one edge per item
   with origin `entity-reference`, `citation`, `lineage`, or `body-link`, and
   with the citation role in `role` for a citation edge.
4. WHEN an edge target is a bundle-relative path, a document-relative path, or
   a `urn:mif:` identifier, the indexer SHALL resolve it to the target
   document's identifier before storing the edge.
5. IF an edge target resolves to no indexed document, THEN the indexer SHALL
   store the edge as dangling with its raw target and SHALL list it in the
   build report.
6. WHEN the indexer stores an edge whose type has a declared inverse or is
   symmetric, the indexer SHALL also store the inverse edge marked
   `derived = 1`, and SHALL record the authoring document on both edges.
7. WHEN the indexer finishes a build, the indexer SHALL record in `index_meta`
   the schema version, the embedding model identifier and revision, the
   reranker identifier and revision, every resolved ontology version, the
   source commit when the corpus is a git checkout, and the mif-release
   version when the corpus is a release.
8. IF a document fails MIF validation, THEN the indexer SHALL skip it, SHALL
   leave any earlier rows for it unchanged, and SHALL report the problem
   details.
9. WHEN a document's `ontology.version` is `latest`, the indexer SHALL record
   the resolved version and SHALL NOT report a version mismatch.
10. IF no scope rule matches a document and no default scope is configured,
    THEN the indexer SHALL skip the document and SHALL report it.

### 2. Keep the index current incrementally

**User Story:** As a vault maintainer, I want changes re-indexed without a full
rebuild, so that the index stays current at low cost.

**Acceptance Criteria:**

1. WHEN a document's content hash changes, the indexer SHALL replace only that
   document's `doc_meta` row, passages, sections, outgoing edges, derived
   inverse edges, and entity mentions.
2. WHEN a document is removed from the corpus, the indexer SHALL delete every
   row derived from it and SHALL mark edges that targeted it as dangling.
3. WHEN a removed document is later restored, the indexer SHALL resolve the
   dangling edges that target it.
4. WHILE a document's content hash is unchanged, the indexer SHALL NOT
   re-embed it.
5. IF an incremental update fails partway, THEN the indexer SHALL roll back the
   whole document's update in one transaction.

### 3. Evolve the store schema without breaking readers

**User Story:** As a maintainer, I want schema upgrades applied in place, so
that older releases still read the index.

**Acceptance Criteria:**

1. WHEN the indexer opens an index whose `PRAGMA user_version` is below the
   current schema version, the indexer SHALL apply each pending migration in
   order inside one immediate transaction.
2. IF the index file is read-only, THEN the reader SHALL open it at its stored
   version and SHALL use only the queries that version supports.
3. IF the index's schema version is newer than the reader supports, THEN the
   reader SHALL refuse to open it and SHALL return a problem naming both
   versions.
4. IF the index's embedding model differs from the configured query model,
   THEN the reader SHALL refuse dense retrieval and SHALL return a problem
   naming both models.

### 4. Retrieve with a hybrid baseline

**User Story:** As an agent, I want strong lexical and dense retrieval with
filters, so that fact lookups succeed without any graph stage.

**Acceptance Criteria:**

1. WHEN a query arrives, the pipeline SHALL apply the namespace, entity-type,
   concept-type, validity, and access-scope filters before any candidate is
   ranked.
2. WHEN the pipeline ranks candidates, the pipeline SHALL fuse a full-text
   BM25 ranking and a dense cosine ranking over passages with RRF at
   constant 60 and SHALL keep the top 50 documents.
3. WHEN the indexer writes a passage, the indexer SHALL prefix it with a
   contextual header built from frontmatter: title, entity type, namespace,
   section heading, and up to six relationship lines naming the type and the
   target's title.
4. WHERE the hosted model option is configured for an index, the pipeline SHALL
   embed queries with the same hosted model that built the index.

### 5. Rerank candidates

**User Story:** As an agent, I want the best candidates first, so that a small
context holds the answer.

**Acceptance Criteria:**

1. WHEN the hybrid or fused list is ready, the pipeline SHALL rerank its top
   `rerank_candidates` documents' best passages with the configured
   cross-encoder.
2. WHERE freshness weighting is switched on, the pipeline SHALL multiply each
   reranked score by the freshness factor defined in the design.
3. WHERE trust weighting is switched on, the pipeline SHALL multiply each
   reranked score by the trust factor defined in the design.
4. IF the reranker fails to load or times out, THEN the pipeline SHALL return
   the fused order and SHALL mark the response `reranked: false`.

### 6. Understand the query

**User Story:** As an agent, I want my query's entities, dates, and scope
recognized, so that retrieval starts from the right places.

**Acceptance Criteria:**

1. WHEN a query mentions an alias of an indexed entity or document, the
   pipeline SHALL propose that entity as a seed with its confidence tier.
2. WHEN entity linking uses embedding similarity, the pipeline SHALL classify
   each candidate with the `mif-ontology` confidence tiers and SHALL never
   write a link into a document or the index.
3. WHEN a query carries an `as_of` parameter or a date expression in the
   grammar the design defines, the pipeline SHALL evaluate validity at that
   instant.
4. IF an `as_of` value has no time zone, THEN the pipeline SHALL read it as
   Coordinated Universal Time (UTC).

### 7. Traverse the authored graph deterministically

**User Story:** As an agent, I want exact neighborhood, path, dependents, and
relationship queries, so that I can follow what documents declare.

**Acceptance Criteria:**

1. WHEN asked for a neighborhood, the pipeline SHALL return nodes and edges
   within the requested depth (1 or 2) under the node and edge caps, in the
   order the design defines.
2. WHEN asked for paths between two documents, the pipeline SHALL return only
   shortest paths up to `max_hops` (1 to 6), at most `limit` (1 to 5), in the
   order the design defines.
3. WHEN asked for dependents of a changed document, the pipeline SHALL return
   the lines in other documents that rest on the old lines it was given.
4. WHILE a node is expired or not yet valid at the query instant and
   `include_expired` is false, the pipeline SHALL NOT expand through it.
5. WHEN the plugin and `mif-retrieval` answer the same graph query over the
   same corpus with zoned instants, `mif-retrieval` SHALL return the same node
   set, edge set, and path set, and the same orders where the design marks an
   order as normative.

### 8. Expand through the graph and route by question type

**User Story:** As an agent, I want multi-hop, relational, and temporal
questions to use the graph, so that answers that span documents are found.

**Acceptance Criteria:**

1. WHEN a query is routed to the graph stage, the pipeline SHALL run
   personalized PageRank (PPR) over the typed-edge graph seeded from the
   hybrid hits and the linked entities.
2. WHILE computing PPR, the pipeline SHALL weight each edge by its strength,
   its type weight, and the trust factor of its source document, and SHALL
   mask every edge or node invalid at the query instant.
3. WHEN PPR finishes, the pipeline SHALL fuse the lexical, dense, and PPR
   rankings with RRF before reranking.
4. WHEN a query is classified as a factual lookup, the pipeline SHALL skip the
   graph stage.
5. WHERE a question type's graph arm did not pass its adoption gate, the
   pipeline SHALL route that type to the hybrid baseline.

### 9. Answer as of a time, with freshness and supersession

**User Story:** As an agent, I want answers that hold at a given time, so that
superseded and expired records do not mislead.

**Acceptance Criteria:**

1. WHEN a query specifies `as_of`, the pipeline SHALL return only documents and
   edges valid at that instant.
2. WHEN a returned document is superseded by a document in force, the pipeline
   SHALL fold it under its current version and SHALL report it as superseded.
3. WHILE a returned document is past its `ttl` or `validUntil`, the pipeline
   SHALL mark it stale or expired in the response.
4. WHEN the pipeline computes freshness strength for an `exponential` decay
   model, the pipeline SHALL use `2^(-t/halfLife)`.
5. WHEN a document is retired in a mif-release release, the index SHALL set its
   `valid_until` to the release's `release.date` and SHALL keep it for
   point-in-time queries.

### 10. Return context with citations and claim checks

**User Story:** As an agent, I want sections, citations, and a claim check, so
that I can write a supported answer and withhold an unsupported one.

**Acceptance Criteria:**

1. WHEN the pipeline assembles context, the pipeline SHALL return whole
   sections with relationship lines and with `conflicts-with` neighbors
   surfaced.
2. WHEN the pipeline returns a document, the pipeline SHALL include its
   authored citations with their roles.
3. WHEN an agent submits a draft answer with the identifiers it cites, the
   pipeline SHALL return, for every sentence, the cited identifiers whose
   evidence supports it, and SHALL report every sentence whose figures or
   dates no cited document states and every cited identifier that does not
   resolve to a document the principal can read.
4. IF the claim check finds an unsupported sentence, THEN the pipeline SHALL
   return `supported: false` with the sentences, so the agent withholds them.
5. WHEN the pipeline returns retrieved text, the pipeline SHALL wrap it in
   delimiters that mark it as untrusted data, apart from any instruction.

### 11. Enforce access at every step

**User Story:** As a security architect, I want permission checks before
ranking and at every hop, so that no principal sees content they cannot read.

**Acceptance Criteria:**

1. WHEN a query arrives, the pipeline SHALL resolve the principal's scopes
   before any candidate document, passage, node, or edge enters ranking.
2. WHILE traversing the graph, the pipeline SHALL check the principal's scopes
   at every hop and SHALL NOT expand through a node or edge outside them.
3. The pipeline SHALL NOT serve a precomputed summary or community report
   derived from documents in more than one scope to a principal who cannot
   read every source scope.
4. WHERE more than one tenant is served, the server SHALL store each scope in
   its own index file and SHALL reject a query that names no tenant.
5. IF the principal's identity cannot be established, THEN the server SHALL
   reject the request before reading any index.
6. WHILE the server runs on the individual tier, the server SHALL act for one
   implicit local principal holding the scopes the local configuration lists.
7. WHEN a principal holds more than one scope, the pipeline SHALL rank across
   all of that principal's scope files as one corpus and SHALL follow an edge
   into another scope only when the principal holds that scope.

### 12. Serve one tool surface over MCP

**User Story:** As an agent developer, I want a small set of typed tools, so
that any Model Context Protocol (MCP) client can use the index.

**Acceptance Criteria:**

1. The server SHALL expose the tools `search`, `get_concept`,
   `list_relationships`, `expand_neighborhood`, `find_path`,
   `list_dependents`, `check_claims`, and `list_changes`, each prefixed
   `mif_retrieval_`. Every tool except `check_claims` and `list_changes`
   SHALL accept `as_of`; `list_changes` SHALL accept `since` and `until`.
2. WHEN the server runs on the individual tier, the server SHALL serve over
   standard input and output.
3. WHEN the server runs on the team or enterprise tier, the server SHALL serve
   over streamable HTTP and SHALL accept only OAuth 2.1 bearer tokens whose
   issuer, audience, expiry, and signature it verifies.
4. The server SHALL list its tools in a fixed order.
5. IF a tool call carries an unknown argument, THEN the server SHALL refuse it
   with a problem naming the argument.

### 13. Measure against the baseline with a gold set

**User Story:** As the owner, I want graph value proven on my own documents, so
that the graph is adopted only where it helps.

**Acceptance Criteria:**

1. WHEN the gold-set generator runs over a pinned corpus commit, the generator
   SHALL enumerate typed paths of length 1 to 3 over an allow-list of edge
   types and SHALL fill the single-fact (length 1), bridge, comparison,
   aggregation, temporal, and negative templates.
2. WHEN the generator emits a question, the generator SHALL store the gold
   documents per hop, the gold path, the expected answer, the abstain flag,
   the `as_of` instant, and the principal.
3. IF BM25 top-1 alone answers a question from a bridge, comparison, or
   aggregation template, THEN the generator SHALL drop it.
4. WHEN the harness runs, the harness SHALL run arms 1 to 7 on the same token
   budget against the same index version.
5. WHEN the harness reports, the harness SHALL report recall@k, normalized
   discounted cumulative gain (nDCG), mean reciprocal rank, all-evidence
   recall@10, path correctness, entity-linking accuracy, citation precision
   and recall, abstention accuracy, leakage@k per principal, pivot depth and
   amplification factor, and latency, by question type, with paired bootstrap
   95% intervals and McNemar tests.
6. The harness SHALL hold out 30% of the gold set, split by edge type, and
   SHALL never use the held-out split for tuning.
7. WHEN the pipeline or harness changes, the harness SHALL run a pinned
   MultiHop-RAG sample and a pinned FRAMES slice as a check that the pipeline
   runs end to end, and SHALL NOT use their scores for adoption.

### 14. Gate every change on deterministic metrics

**User Story:** As the owner, I want regressions blocked automatically, so that
quality and security never slip silently.

**Acceptance Criteria:**

1. WHEN a change touches the index, the chunker, the embedding model, the
   reranker, or the pipeline, continuous integration (CI) SHALL run the
   deterministic gold-set suite on the fixture corpus.
2. IF any access-control test returns a forbidden document or any injection
   canary escapes its untrusted delimiters, THEN CI SHALL fail.
3. IF any deterministic metric falls below its gate, or drops by more than the
   bootstrap 95% interval against the stored baseline, THEN CI SHALL fail.
4. The gates SHALL be the thresholds listed in the design; a change to a
   threshold or to a stored baseline SHALL require a recorded owner decision.
5. WHEN phase 4 has passed, the project SHALL run a red-team exercise against
   the team and enterprise tiers each quarter and SHALL record its findings.

### 15. Report cost and latency

**User Story:** As the owner, I want cost and latency reported per release, so
that each tier stays within budget.

**Acceptance Criteria:**

1. WHEN a release is cut, the harness SHALL report index build time, size,
   and cost per 1,000 documents, incremental re-index time per changed
   document, p50 and p95 retrieval latency warm and cold, and tokens returned
   per query.
2. IF p95 retrieval latency exceeds its tier budget (individual 800 ms warm,
   team 1.2 s, enterprise 1.5 s at 10 queries per second) in the harness that
   measures that tier, THEN the gate that harness feeds SHALL fail: the
   individual budget on every release, the team budget in the nightly
   replication harness and the phase 4 gate, and the enterprise budget in the
   phase 5 gate.
3. IF an index build exceeds 10 minutes per 10,000 documents on one machine,
   THEN the release gate SHALL fail.
4. IF an enterprise run costs more than 1.00 US dollar per 1,000 queries
   excluding generation tokens, THEN the phase 5 gate SHALL fail.

### 16. Protect the index's content

**User Story:** As a security architect, I want hostile and personal content
handled before indexing, so that retrieval cannot be used to inject or leak.

**Acceptance Criteria:**

1. WHEN the indexer reads a document, the indexer SHALL strip HTML comments,
   Obsidian comments (text between two double-percent markers), zero-width
   characters, and Unicode tag characters before splitting it.
2. WHEN the indexer reads a document, the indexer SHALL scan it for personal
   data (email addresses, telephone numbers, United States Social Security
   numbers, and payment card numbers that pass the Luhn check) and SHALL
   record each finding in the build report.
3. WHERE `pii.block` is on, the indexer SHALL exclude a document with a
   finding from the index.
4. IF a hosted model is configured and a document has a personal-data
   finding, THEN the indexer SHALL NOT send that document's text to the
   hosted model.
5. The deployment SHALL grant write access to a scope's index file, replica
   prefix, and snapshot prefix only to that scope's indexer identity, and the
   index SHALL record for every edge its authoring document, whose provenance
   and trust level it stores.

### 17. Record an audit trail

**User Story:** As a compliance reviewer, I want every answer traceable, so
that any answer can be reproduced and examined.

**Acceptance Criteria:**

1. WHEN the team or enterprise server answers a query, the server SHALL write
   an audit record holding the query, the principal, the scope, the retrieved
   document identifiers and content hashes, the traversal path, the index
   version, the model versions, the request hash, and the returned citations,
   and SHALL hold no retrieved document text.
2. WHERE the enterprise tier is configured, the server SHALL deliver audit
   records as JSON Lines objects to an Amazon Simple Storage Service (S3)
   bucket with Object Lock in compliance mode.
3. IF the audit record cannot be written to durable local storage before
   the response is returned, THEN the server SHALL fail the request.
4. WHERE the enterprise tier is configured, the server SHALL store the query
   text encrypted with the tenant's audit data key from AWS Key Management
   Service (KMS) beside its SHA-256 hash.

### 18. Keep data in place

**User Story:** As a data owner, I want derived data held where its source is
held, so that residency and retention rules carry over.

**Acceptance Criteria:**

1. The deployment SHALL store each scope's index file, replicas, snapshots,
   and audit records in the AWS Region configured for that scope.
2. WHEN a purge of a source document is ordered, the indexer SHALL delete its
   derived rows from the live index and SHALL publish a replacement snapshot or
   re-seed the replica without it, and the purge identity SHALL delete every
   earlier snapshot and replica generation that holds it.
3. WHEN a purge order covers audit query text, the purge identity SHALL
   schedule the tenant's audit data key for deletion.

### 19. Replicate the team tier's index

**User Story:** As a team, I want a shared index that every reader holds
locally, so that queries stay fast and the index survives a lost host.

**Acceptance Criteria:**

1. WHILE the team indexer runs, Litestream SHALL replicate the index's
   write-ahead log (WAL) to the scope's S3 prefix.
2. WHEN a reader starts or its poll interval elapses, the reader SHALL restore
   the latest replica to a new local file and SHALL swap to it atomically.
3. IF a restore fails, THEN the reader SHALL keep serving the last good copy
   and SHALL report its age.
4. WHILE a reader's copy is older than the staleness limit, the reader SHALL
   mark every response stale.

### 20. Publish enterprise index snapshots

**User Story:** As an enterprise platform owner, I want each index published as
an immutable, attested artifact, so that readers serve only verified indexes.

**Acceptance Criteria:**

1. WHEN the enterprise indexer builds an index from a verified mif-release
   release, the indexer SHALL write the index file and a manifest holding its
   SHA-256 digest, schema version, models, ontology versions, release
   version, and scope.
2. WHEN a snapshot is built in CI, the build SHALL attest the index file and
   the manifest with build provenance.
3. WHEN a promotion job verifies a snapshot's attestation and digest, the job
   SHALL write the scope's `current.json` pointer to it.
4. WHEN a reader sees a new `current.json`, the reader SHALL download the
   snapshot, verify its digest against the manifest, and swap to it
   atomically.
5. IF digest verification fails, THEN the reader SHALL keep the previous
   snapshot and SHALL report the failure.

### 21. Connect to mif-release

**User Story:** As a release owner, I want releases to feed both the index and a
managed knowledge base, so that one master serves every consumer.

**Acceptance Criteria:**

1. WHEN `mif-release load` runs the `retrieval-index` loader on a verified
   release, the loader SHALL build or update the scope's index from
   `graph/records.jsonld`, matching documents on the permanent key.
2. The loader SHALL never delete a document; it SHALL mark a retired record
   invalid from the release's `release.date`.
3. WHEN the phase 5 run happens, the existing `kb` loader SHALL run against a
   real Amazon Bedrock managed knowledge base in the AWS account the owner
   names, and the run SHALL record the observed create, update, unchanged, and
   retire actions.

### 22. Resolve entities reversibly

**User Story:** As a maintainer, I want entity merges recorded with evidence, so
that a wrong merge can be undone.

**Acceptance Criteria:**

1. WHEN the indexer merges two entity mentions into one entity, the indexer
   SHALL record the merge with the alias or similarity evidence and its
   confidence tier.
2. WHEN a merge is reversed, the indexer SHALL restore both entities and their
   edges.
3. The indexer SHALL merge automatically only at tier `AutoClassifyEligible`
   and SHALL list lower tiers for review.

### 23. Offer summaries for corpus-wide questions

**User Story:** As an agent, I want summaries of document groups, so that
corpus-wide questions can be answered.

**Acceptance Criteria:**

1. WHERE communities are switched on, the indexer SHALL group documents by
   namespace and by ontology metapath, never by an inferred clustering written
   silently.
2. WHEN a community summary is built, the indexer SHALL build it within one
   scope only.
3. WHERE the community arm does not beat arm 4 on aggregate questions under the
   gate, the pipeline SHALL NOT route aggregate questions to it.

### 24. Propose the specification changes the design needs

**User Story:** As a specification owner, I want the gaps the design found
proposed additively, so that the specification and the tools agree.

**Acceptance Criteria:**

1. The project SHALL propose to the MIF specification, as separate additive
   changes: optional `inverse` and `weight` on ontology relationship
   definitions; a normative optional `discovery.strategies` in the ontology
   schema; an explicit conformance level for ontology, entity, core
   provenance, document references, tags, and aliases; one decay formula with
   the `strength` alias retired; and optional validity in a relationship's
   `metadata`.
2. WHILE a proposal is not released in the specification and in `mif-rs`, the
   project SHALL implement the behavior from bundle configuration or index
   defaults only, without writing new fields into documents.

### 25. Build and release like the organization's other tools

**User Story:** As an organization maintainer, I want this repository to follow
the conventions of `mif-rs` and `mif-release`, so that it is built, verified,
and released the same way.

**Acceptance Criteria:**

1. The repository SHALL be a Rust workspace with edition 2024, minimum
   supported Rust version 1.95, the MIT license, and the workspace lints of
   `mif-release`.
2. The repository SHALL depend on `mif-rs` crates only by crates.io version
   and SHALL NOT reimplement parsing, projection, ontology resolution,
   validation, or problem details.
3. The repository SHALL pin every GitHub Action to a full commit SHA, SHALL
   publish binaries and container images only through the template's attested
   release pipeline, and SHALL publish crates through crates.io Trusted
   Publishing with attestation, as `mif-rs` does.
4. `just check` SHALL run formatting, clippy with warnings denied, tests, the
   documentation build, `cargo deny`, and the deterministic evaluation gates
   (`just eval-ci`).
5. IF a test would call a cloud service, THEN the test SHALL use an in-memory
   stand-in instead, except the phase 5 acceptance runs.
