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

The Kiro spec set for the graph retrieval implementation.

| Document | Summary |
| --- | --- |
| [Requirements](specs/graph-rag/requirements.md) | What the system must do, as numbered EARS acceptance criteria |
| [Design](specs/graph-rag/design.md) | How it is built, with the owner's decision log |
| [Tasks](specs/graph-rag/tasks.md) | The ordered, gated implementation plan |

---

## How-to guides

Task-oriented. Follow these when you want to accomplish a specific goal.

| Guide | Summary |
| --- | --- |
| [Instantiate with Copier](how-to/instantiate-with-copier.md) | Stand up a new project from this template and pull future improvements with `copier update` |

---

## Reference

Austere, factual machinery description. Consult these when you need to know
exactly what a workflow does, what predicates it produces, or what commands to
run.

| Reference | Summary |
| --- | --- |
| [Quality gates and workflows](reference/gates.md) | Every workflow (`ci.yml`, `quality-gates.yml`, `release.yml`, `dast.yml`) — jobs, triggers, predicate types, signing identities, and verification commands |

---

## Explanation

Discursive background. Read these to understand why the template is structured
the way it is.

| Explanation | Summary |
| --- | --- |
| [The attested pipeline model](explanation/attested-pipeline.md) | The build→attest→verify→publish invariant, the SLSA Build L3 seam, why fail-closed verification matters, and how merge-time and release-time gates differ |

---

For consumer-facing verification instructions see [`SECURITY.md`](../SECURITY.md).
For the org-wide attestation architecture and ecosystem concepts see the
[modeled-information-format docs](https://modeled-information-format.github.io/docs/).
