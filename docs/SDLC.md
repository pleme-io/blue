---
kind: explanation
summary: blue drives its own SDLC — generation everywhere, the CLI as the one driver, CI/CD as renderings of the Bluefile
---

# SDLC — the language drives its own lifecycle

Status: **LIVE where built, DESIGN where marked** (operator, 2026-11-29:
"leverage native blue stuff to maximize generation and ensure we have
everything that keeps this tight in terms of cicd, pipelines, and cli
implementation of the language that drives all this and all SDLC flows").
This is the consolidation doc — the index of what already IS blue-driven,
and the plan for the remainder. Canonical neighbors: [`ROADMAP.md`](ROADMAP.md)
(this is its Track E), the release model (`nix/docs/release-strategy.md`:
a release is a tag; one version across every artifact).

## 0. The law

**Every SDLC artifact is generated from a declaration, and the declaration
is blue.** A Bluefile already IS the pipeline (check rows, generate rows,
run rows); a workflow YAML is a rendering (`gen/ci.b` exists); a page is a
rendering; with the D-stack, a schema is a rendering. Nothing in the
lifecycle is hand-authored where a declaration can generate it —
Pillar 12 applied to the lifecycle itself, blue eating its own SDLC.

## 1. What already is (the standing ground)

| SDLC surface | Blue driver | Status |
|---|---|---|
| The pipeline | the Bluefile's `check`/`generate`/`run` rows; `nix flake check` runs them | ✅ |
| Workflows | `gen/ci.b` renders `.github/workflows` from the Bluefile | ✅ |
| Regen freshness | `nix run .#regen` + the regen gates (a stale rendering fails CI) | ✅ |
| Test discovery | `blue test` over files/dirs; test-beside-judge gates coverage | ✅ |
| Lint | `blue check` — every rule a row in one registry | ✅ |
| Formatting | one formatting, `blue fmt` | ✅ |
| Land discipline | `git land` via `gen/land.b` | ✅ |
| Version bumps | `blue lock`; `gen build .` ties Cargo.gen.lock | ✅ |
| Packaging | `blue bundle` / `blue image build` / `blue workload render` | ✅ |
| Docs | `blue doc`, the Book, llms.txt — generated and gated fresh | ✅ |
| Crash/replay | `blue replay`/`crash`/`receipt verify` | ✅ |

## 2. What remains (the gap rows)

| # | Gap | The delivery |
|---|---|---|
| S1 | **`blue ci`** — one verb that renders the org's workflow set for a repo (checks, release tier, runner policy) from its Bluefile, replacing per-repo YAML entirely; the workflow-lint runs on the rendering | extend `gen/ci.b` into the CLI; gate: a repo with hand-written workflow YAML fails `blue check` |
| S2 | **`blue release`** — the tag-driven model as a verb: cut the tag, one version across every artifact, build each placement's artifact, run the artifact-level gates, publish | wraps the release-strategy doc; gate: a release whose artifacts disagree on version refuses |
| S3 | **`blue deploy`** — deliver a placement's built artifact to its target (the kensa `launch` shape generalized: stage → verify → fire) | gate: deploy verifies the artifact it shipped, by hash |
| S4 | **`blue new --app`** — the APPS.md generator, wired to repo-forge archetypes | gate: app #2 exists |
| S5 | **project health** — `blue status` for a repo: which renderings are stale, which gates red, which deps unpinned — the SDLC's `git status` | gate: it reports this repo truthfully |
| S6 | **the release ladder in blue** — staging→prod promotion policies declared in the Bluefile, enforced by `blue release` | gate: an out-of-order promotion refuses |

Each gap row lands individually, tested on the standing ground above —
the same discipline as the D-stack: planned here, delivered in its own
commits, building only on what is already green.

## 3. The generation census (maximize it)

Everything below is a RENDERING of a blue declaration — the census any new
tool must join, and the checklist when asking "can this be generated?":
workflows (S1) · releases (S2) · deploys (S3) · apps (S4) · schema/types/
queries (D2–D5) · CSS (COMPONENTS §5a) · docs · completions · CHANGELOG ·
the ABI corpus's changelog (BACKENDS-ABI E4) · status cards (S5). **A new
hand-authored artifact in any of these classes is a defect** — the
generated-tree rule generalized to the whole lifecycle.
