---
diataxis_type: reference
title: Quality gates and workflows
description: Reference listing for every workflow in this repository — triggers, jobs, gate verdicts, predicate types, and attestation subjects.
---

# Quality gates and workflows

This page lists every workflow in `.github/workflows/` exactly as shipped.
Predicate types, job names, and signing identities are normative.

---

## `ci.yml` — Continuous integration

Trigger: every push and pull request to `main`; `workflow_dispatch`.

| Job | Purpose |
|---|---|
| `pin-check` | Thin caller of `pin-check.yml`; fails closed if any `uses:` references an action by tag or branch instead of a full 40-char SHA |
| `fmt` (Format) | `cargo fmt --all -- --check` |
| `clippy` (Clippy) | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| `test` (Test (ubuntu-latest), Test (macos-latest)) | `cargo test --workspace --all-features` on Linux and on macOS |
| `msrv` (MSRV (1.95)) | `cargo check --workspace --all-features` with Rust 1.95, the minimum supported version |
| `doc` (Documentation) | `cargo doc --workspace --no-deps --all-features` with `RUSTDOCFLAGS="-D warnings"` |
| `deny` (Cargo Deny) | `cargo deny check` |
| `eval` (Fast evaluation) | The fast evaluation of `just check`: the fixture corpus with the cached vectors, so no model is downloaded |
| `validate-workflows` | Thin caller of `reusable-actionlint.yml`; validates workflow YAML syntax |

The Rust jobs run the recipes of `just check` with the commands the `justfile`
has, and `msrv` runs `just msrv`.

---

## `deploy.yml` — Documentation site

Trigger: push and pull request to `main`; `workflow_dispatch`. There is no path
filter: `Build site` is a required check, so it reports on every pull request.

| Job | Purpose |
|---|---|
| `build` | Installs `site/` with `npm ci`, builds the Astro and Starlight site from `docs/`, and checks every link and anchor of the built pages (`npm run check-links`). Off a pull request it also uploads the Pages artifact |
| `deploy` | On `main` only: publishes the artifact to GitHub Pages at `/mif-retrieval` (`pages: write`, `id-token: write`) |

---

## `quality-gates.yml` — Merge-time gates

Trigger: push and pull request to `main`; weekly schedule (`37 6 * * 1`); `workflow_dispatch`.

Each job is a thin caller of the corresponding central reusable, pinned by the `.github` repo's commit SHA. All gates normalize on SARIF and surface in the repository Security tab.

| Job | Central reusable | Gate type | SARIF upload |
|---|---|---|---|
| `sast` | `reusable-sast-codeql.yml` | SAST (CodeQL), `languages: actions` | yes |
| `sca` | `reusable-sca-osv.yml` | SCA (OSV-Scanner); fails on severity `high` or above | yes |
| `posture` | `reusable-scorecard.yml` | OpenSSF Scorecard posture; push/schedule only | yes |
| `trivy` | `reusable-trivy.yml` | IaC/license (Trivy filesystem scan) | yes |

`posture` is a repo-level signal; it does not produce an artifact-bound attestation.

`sast`, `sca`, `posture`, and `trivy` each carry the condition
`github.repository != 'modeled-information-format/mif-repo-template'`. It skips
them in the template repository itself, which holds no code or lock file to
scan and is private, so Scorecard cannot read it. In every repository generated from the template the condition is true and
the gates run.

---

## `style-gate.yml` — Organization style check

Trigger: pull request.

One job, `style-gate`, a thin caller of the central `reusable-style-gate.yml`,
pinned by the `.github` repo's commit SHA (`contents: read`, `actions: read`).
It checks the repository against the organization's
[style guide](https://github.com/modeled-information-format/.github/blob/main/STYLE-GUIDE.md)
and names the file, the line, and the rule of each failure.

| Rule | Fails when |
|---|---|
| `brand-css-copy` | `site/src/styles/mif-brand.css` differs from the canonical stylesheet at the commit that `mif-brand.css.lock` names |
| `hex-color` | A hard-coded hex color is in a site source file other than `mif-brand.css` |
| `banned-word` | A banned word is in the README or the documentation |
| `adr-location` | A decision record sits outside `docs/adr/`, or is not named `ADR-NNN-kebab-title.md` |
| `docs-folders` | A Diátaxis folder has another name than `tutorials`, `how-to`, `reference`, or `explanation`, or is empty |
| `required-files` | A required root file is missing |

It produces no attestation.

---

## `dependabot-automerge.yml` — Dependabot auto-merge

Trigger: push to `main`; completion of a run of `CI`, `Deploy to GitHub Pages`,
or `quality-gates` (`workflow_run`); schedule (`7-59/15 * * * *`);
`workflow_dispatch`. It has no pull request trigger, and the job runs only on
`main`, so it never runs a pull request's copy of the workflow.

One job, `automerge`, a thin caller of the central
`reusable-dependabot-automerge.yml`, pinned by the `.github` repo's commit SHA.
The workflow's own permissions are read-only (`contents`, `pull-requests`,
`checks`, `statuses`). To approve, it mints a short-lived token of the
organization's `automerge` GitHub App: the client ID is the organization
variable `AUTOMERGE_CLIENT_APP_ID`, and the private key is passed as the secret
`AUTOMERGE_CLIENT_APP_PRIVATE_KEY`.

| What it does | Condition |
|---|---|
| Approves a Dependabot pull request and arms auto-merge (squash, the reusable's default) | Every dependency it updates is a semver patch or minor update, a SHA re-pin of one of the organization's own actions or reusable workflows, or a container image digest bump |
| Leaves a pull request for a person | It holds a major update, or a required check failed |
| Updates the branch of an armed pull request | It is behind `main` |

It merges nothing itself: GitHub merges an approved and armed pull request when
its required checks pass. It produces no attestation.
[How it works](https://github.com/modeled-information-format/.github/blob/main/docs/runbooks/dependabot-automerge-runbook.md)
is in the organization's runbook.

---

## `release.yml` — Attested release pipeline

Trigger: tag push matching `v*.*.*`; `workflow_dispatch` (dry-run: the attestation, `verify`, and `release` jobs and steps are tag-gated, so a dry-run builds, tests, audits, and scans, and signs and publishes nothing).

The invariant: `build → attest-provenance → generate+attest-SBOM → fail-closed-verify → [tag-gated] release`. The jobs, platforms, and artifact names follow `mif-rs`'s `release.yml`.

| Job | Depends on | Key permissions | What it produces |
|---|---|---|---|
| `meta` | — | `contents: read` | Version output |
| `build` | `meta` | `id-token: write`, `attestations: write` | The `mif-retrieval` binary for `linux-amd64`, `linux-arm64`, `macos-arm64`, `macos-amd64`, and `windows-amd64`, each named `mif-retrieval-<version>-<platform>`; SLSA build provenance attestation on each |
| `source` | `meta` | `id-token: write`, `attestations: write` | Source snapshot `mif-retrieval-<version>-source.tar.gz`; SLSA build provenance attestation; subject digest output |
| `test` | — | `contents: read` | `cargo test --workspace --all-features --locked` |
| `audit` | — | `contents: read` | `cargo audit` |
| `sbom` | `meta`, `build` | `id-token: write`, `attestations: write` | CycloneDX SBOM (Syft via `anchore/sbom-action`); SBOM attestation bound to every binary |
| `gate-sast` | `meta` | `security-events: write` | CodeQL SARIF for `languages: rust` |
| `gate-sca` | `meta` | `security-events: write` | OSV-Scanner SARIF for `Cargo.lock` |
| `gate-trivy` | `meta` | `security-events: write` | Trivy IaC/license SARIF |
| `attest-sca` | `meta`, `source`, `gate-sca` (tag-gated) | `attestations: write` | Seam-signed attestation, predicate `sca/v1`, bound to the source snapshot's digest |
| `attest-iac-license` | `meta`, `source`, `gate-trivy` (tag-gated) | `attestations: write` | Seam-signed attestation, predicate `iac-license/v1`, bound to the source snapshot's digest |
| `attest-sast` | `meta`, `source`, `gate-sast` (tag-gated) | `attestations: write` | Seam-signed attestation, predicate `sast/v1`, bound to the source snapshot's digest |
| `vex` | `meta`, `source` (tag-gated) | `id-token: write`, `attestations: write` | OpenVEX disposition, self-signed by `reusable-vex.yml`, predicate `openvex.dev/ns/v0.2.0`, bound to the source snapshot's digest |
| `verify` | `meta`, `build`, `sbom`, `source`, `attest-sca`, `attest-iac-license`, `attest-sast`, `vex` (tag-gated) | `attestations: read` | Fail-closed `gh attestation verify`: provenance and SBOM on every binary; provenance, the three gate verdicts, and VEX on the source snapshot; job failure blocks `release` |
| `release` | `meta`, `verify`, `audit`, `test` (tag-gated) | `contents: write` | GitHub Release with the binaries, the source snapshot, the SBOM, and checksums; skipped on `workflow_dispatch` |

### Predicate types produced by `release.yml`

| Predicate | Signing identity | URI |
|---|---|---|
| SLSA build provenance | This repo's `release.yml` | `https://slsa.dev/provenance/v1` |
| CycloneDX SBOM | This repo's `release.yml` | `https://cyclonedx.org/bom` |
| SAST verdict | `reusable-attest-scan.yml` (seam) | `https://modeled-information-format.github.io/attestations/sast/v1` |
| SCA verdict | `reusable-attest-scan.yml` (seam) | `https://modeled-information-format.github.io/attestations/sca/v1` |
| IaC/license verdict | `reusable-attest-scan.yml` (seam) | `https://modeled-information-format.github.io/attestations/iac-license/v1` |
| VEX disposition | `reusable-vex.yml` (self-signed) | `https://openvex.dev/ns/v0.2.0` |

`verify` checks all six predicates before `release` is allowed to execute.

---

## `dast.yml` — Attested DAST

Trigger: `workflow_dispatch` only. Requires a running target URL (`target` input; defaults to `https://modeled-information-format.github.io`).

| Job | Depends on | What it produces |
|---|---|---|
| `meta` | — | Name and version outputs |
| `subject` | `meta` | Source snapshot tarball; SLSA build provenance attestation; subject digest output |
| `gate-dast` | `meta` | ZAP JSON report via `reusable-zap.yml` (`fail-action: false` — verdict signed regardless of findings) |
| `attest-dast` | `meta`, `subject`, `gate-dast` | Seam-signed attestation, predicate `dast/v1`, bound to subject digest |
| `verify` | `meta`, `subject`, `attest-dast` | Fail-closed verify of provenance + `dast/v1`; workflow halts on failure |

Predicate: `https://modeled-information-format.github.io/attestations/dast/v1` (seam-signed).

Requires `zaproxy/action-full-scan@*` (or its pinned SHA) on the org Actions allow-list.

---

## Verification commands

See `SECURITY.md` for the full consumer verification guide. The commands below apply to seam-signed predicates (SLSA L3 — signer is the central reusable, not the caller repo):

```bash
# Seam-signed gate verdicts (sast, sca, iac-license, dast)
gh attestation verify "$ARTIFACT" \
  --owner modeled-information-format \
  --signer-workflow modeled-information-format/.github/.github/workflows/reusable-attest-scan.yml \
  --predicate-type "https://modeled-information-format.github.io/attestations/<gate>/v1"

# VEX (self-signed by reusable-vex.yml)
gh attestation verify "$ARTIFACT" \
  --owner modeled-information-format \
  --signer-workflow modeled-information-format/.github/.github/workflows/reusable-vex.yml \
  --predicate-type "https://openvex.dev/ns/v0.2.0"

# Provenance and SBOM (signed by this repo's release.yml)
gh attestation verify "$ARTIFACT" \
  --repo modeled-information-format/mif-retrieval \
  --predicate-type "https://slsa.dev/provenance/v1"

gh attestation verify "$ARTIFACT" \
  --repo modeled-information-format/mif-retrieval \
  --predicate-type "https://cyclonedx.org/bom"
```
