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

Until the owner records the concept acceptance (concept task 4.5), everything
stays on the owner's machine. This repository has no Git remote and no GitHub
repository, `git remote` prints nothing, and nothing is pushed, opened as an
issue or pull request, or published. The template's workflows are kept as
generated and do not run. Gates run through `just check` and `just eval-full`.
Creating the GitHub repository, pushing, and wiring CI are scale task S0.2
([scale tasks](specs/graph-rag-scale/tasks.md)).

Pull later improvements from the template with `copier update` — see
[`how-to/instantiate-with-copier.md`](how-to/instantiate-with-copier.md).
