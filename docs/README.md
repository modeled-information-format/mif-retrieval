---
diataxis_type: reference
title: Documentation index
description: Index of the mif-retrieval documentation, organized by Diátaxis type.
---

# mif-retrieval documentation

Documentation for `mif-retrieval`, organized by
[Diátaxis](https://diataxis.fr/) type.

---

## Development plan

Two Kiro spec sets. The working concept runs the whole use case on one
machine; the scale set starts only after the concept's acceptance passes.

| Document | Summary |
| --- | --- |
| [Concept requirements](specs/graph-rag/requirements.md) | What the concept must do, as numbered EARS acceptance criteria |
| [Concept design](specs/graph-rag/design.md) | How it is built, with the owner's decision log |
| [Concept tasks](specs/graph-rag/tasks.md) | The ordered, gated plan, ending in the concept acceptance |
| [Scale requirements](specs/graph-rag-scale/requirements.md) | Team and enterprise serving, audit, purge, hosted models, communities |
| [Scale design](specs/graph-rag-scale/design.md) | Scope files, OAuth, Litestream, snapshots, audit keys, purge |
| [Scale tasks](specs/graph-rag-scale/tasks.md) | Phases S0 to S3, after the concept |

---

## Tutorials

Lessons. Follow one from start to end to learn by doing.

| Tutorial | Summary |
| --- | --- |
| [Run the concept](tutorials/run-the-concept.md) | From a folder of Markdown to a release, an index, and answers, as a person and as an agent asks |

---

## How-to guides

Task-oriented. Follow these when you want to accomplish a specific goal.

| Guide | Summary |
| --- | --- |
| [Instantiate with Copier](how-to/instantiate-with-copier.md) | How this repository was generated from its template, and how to pull future improvements with `copier update` |

---

## Reference

Austere, factual machinery description. Consult these when you need to know
exactly what a workflow does, what predicates it produces, or what commands to
run.

| Reference | Summary |
| --- | --- |
| [Parity with the Obsidian plugin](reference/plugin-parity.md) | How the graph answers are checked against the plugin's, and every intended difference |
| [Quality gates and workflows](reference/gates.md) | Every workflow (`ci.yml`, `quality-gates.yml`, `release.yml`, `dast.yml`) — jobs, triggers, predicate types, signing identities, and verification commands |

---

## Explanation

Discursive background. Read these to understand why the release pipeline is structured
the way it is.

| Explanation | Summary |
| --- | --- |
| [The attested pipeline model](explanation/attested-pipeline.md) | The build→attest→verify→publish invariant, the SLSA Build L3 seam, why fail-closed verification matters, and how merge-time and release-time gates differ |

---

For consumer-facing verification instructions see [`SECURITY.md`](../SECURITY.md).
For the org-wide attestation architecture and ecosystem concepts see the
[modeled-information-format docs](https://modeled-information-format.github.io/docs/).
