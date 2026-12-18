---
diataxis_type: reference
title: Template instance record
description: How this repository was instantiated from mif-repo-template, and what has changed since.
---

# mif-retrieval — template instance record

This project was instantiated from
[modeled-information-format/mif-repo-template](https://github.com/modeled-information-format/mif-repo-template)
with Copier.

| Field | Value |
|---|---|
| Project | `mif-retrieval` |
| Owner | `modeled-information-format` |
| Description | Hybrid and graph retrieval over MIF documents: one derived index, one retrieval pipeline, and one store trait from a laptop to an enterprise |

Instantiation is finished: `README.md`, `SECURITY.md`, `.vex/openvex.json`,
and `docs/reference/gates.md` name `mif-retrieval`, and the workflows take the
repository name from `github.repository`. The workflows are unchanged from the
template until scale task S0.2; their mentions of `mif-repo-template` are the
conditions that skip gates in the template repository itself.

## Local until accepted (design decision D32)

This held until 2026-12-18. Decision D67 ended it: the repository is on GitHub,
public, and its workflows run on every pull request. No tag, release or crate
is published. The `main` branch has no branch protection yet; that and the
rest of the hardening are scale task S0.2
([scale tasks](specs/graph-rag-scale/tasks.md)).

Pull later improvements from the template with `copier update` — see
[`how-to/instantiate-with-copier.md`](how-to/instantiate-with-copier.md).
