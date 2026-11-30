---
kind: explanation
summary: the master roadmap an agent follows — every track, its order, its gates, and the one next action at each fork
---

# ROADMAP — what an agent does next, and after that

Status: **LIVE** (assembled 2026-11-29 from the ratified plans; this file
is the index, not a restatement — each section names its canonical doc and
adds only the ORDER and the NEXT ACTION). Read this top to bottom when
picking up work; when two tracks are open at once, the precedence is the
list order. Update the Next Action lines as they complete — a stale Next
Action here is a defect.

## Standing laws (read once, obey always)

- **Freeze**: blue-core takes only cohesion units / fixes with locks /
  security / release mechanics until `docs/COHESION.md` §8 exit criteria
  hold. Everything below marked ❄️ waits on it. Everything else is
  buildable in family repos and product repos.
- **Land discipline**: every phase lands via `git land` with the full gate
  battery. CI green by full SHA or it did not land.
- **Receipts**: a standard is proven by its receipt (app #2, composite
  artifact). Until the receipt exists, the row stays DESIGN.
- **Fleet health first**: if the chain is starved, the gate is the work
  (break-glass is typed and recorded). rio's return unblocks half the
  board.

## Track A — the stacked backends (the language's engine room)

Canonical: [`BACKENDS-PLAN.md`](BACKENDS-PLAN.md) (what) +
[`BACKENDS-ABI.md`](BACKENDS-ABI.md) (the proof). Strict order:

| Step | Work | Gate |
|---|---|---|
| A0 | **Land Phase 1** (blue-lang-ir, 28 gates green on the land branch) | the land run greens; main fast-forwards |
| A1 | ABI corpus skeleton + `abi/run.b` differential harness over B0/B1 | two-backend matrix green in CI |
| A2 ❄️ | Phase 2: blue-seam (flat layout, verifier, marshalers) + S1/S2/S6 corpus rows | fault battery red-run |
| A3 ❄️ | Phase 3: heapless posture (B7 row) | negative-test battery |
| A4 ❄️ | Phase 4a/4b: Cranelift + LLVM rows; artifact-level S3 in CD | matrix on shipped artifacts |
| A5 ❄️ | Phases 5–6: capability codegen; the zero-trust showcase (a DEMONSTRATION by then) | composite-equals-monolithic |

**Next action: A0** — `gh run rerun <land-run> -R pleme-io/blue` until it
greens (the run was re-armed 17:39Z 2026-11-29; it dies to runner flake,
not to code — rerun, do not rebuild).

## Track B — the frontend framework (the product surface)

Canonical: [`FRONTEND-PLAN.md`](FRONTEND-PLAN.md) +
[`COMPONENTS.md`](COMPONENTS.md). F-numbers are the plan's.

| Step | Work | Gate |
|---|---|---|
| B0 | dogu GitHub birth (declared; chain starved) → push waves 1–3 | repo exists, CI green |
| B1 | maku swaps the dev-symlink for `source("dogu", …)` + lock | 3/3 on the real dep |
| B2 | repo-forge archetype from maku's birth | archetypes render |
| B3 | **App #2** — scaffolded by the generator, born under both bars, one deploy | the receipt for APPS.md |
| B4 | Census wave 4: `data_table`, `filter_bar` (kensa console set) | dogu tests |
| B5 ❄️ | F6 signals/stores; F11 `blue dev` | per FRONTEND-PLAN |
| B6 ❄️ | F8 hydration; F13 kensa console pilot | per FRONTEND-PLAN |

**Next action: B0** — the watcher auto-pushes on birth; then B1 same day.

## Track C — the app standard spread (every target)

Canonical: [`APPS.md`](APPS.md). One receipt per lattice row; order by
need:

| Step | Work | Receipt |
|---|---|---|
| C0 | web-static (done — maku) | ✅ |
| C1 | web-service app (kyuuji placement) | a service app born under the bars |
| C2 | wasm row (defprogram placement) | one wasm app |
| C3 | wasi row | one wasi app |
| C4 | ios/android non-game shape (asobi substrate) | one mobile app |
| C5 | desktop (F15) | one desktop build from the same core |

**Next action: none until B3** — the generator must exist so each row is
scaffolded, not hand-assembled.

## Track D — fleet health (the ground everything stands on)

| Step | Work | Owner |
|---|---|---|
| D0 | rio physical power-cycle | operator |
| D1 | the ~10-min egress flap hunt (plo uplink/DNS/tailscale) | agent, when network is quiet |
| D2 | kensa-pentest-access leaf (state-loss family, 403 loop) | agent |
| D3 | kensa-site 502 (10d+) — fix rides the static-site primitive | agent |
| D4 | revert plo runners 3→5 and re-point sui originReachable when rio returns | agent |
| D5 | blue CI red (ukai session's shape-hash pins — their tree, their fix) | that session |

## Track E — blue drives its own SDLC

Canonical: [`SDLC.md`](SDLC.md). The standing ground is large (§1: the
Bluefile IS the pipeline, workflows/regen/land/docs already blue); the gap
rows S1–S6 (`blue ci`, `blue release`, `blue deploy`, `--app`, `blue
status`, the promotion ladder) each land individually on it.

**Next action: none until B3** — S4 wants the generator's receipt first;
S1 can ride any quiet session (extend `gen/ci.b`, gate hand-written YAML
out). ❄️ marks apply only where a new CLI verb touches blue-core; S1/S3
render from existing verbs.

## The engagement (parallel, time-boxed)

Window 4 runs to 08:00Z 2026-11-30; close-out sequence per the
kensa-engagement skill (stop units → final sync → hakken → triage → notas
→ phase off). Not a track — a scheduled event with a checklist.

## The gap register (every part that does NOT exist, one row each)

Assembled 2026-11-29 by walking every plan's ❄️/❌/⏳/gap rows. This is the
complete build list; a row leaves it when its receipt lands. Nothing
outside this register is missing — everything else exists and is reused.

**Language core (freeze-gated unless marked):**

| G# | Missing part | Track | Size |
|---|---|---|---|
| G1 | blue-seam: flat ABI layouts, verifier, marshalers (Ph2) | A2 | L |
| G2 | heapless posture + negative battery (Ph3) | A3 | L |
| G3 | Cranelift backend (Ph4a) | A4 | XL |
| G4 | LLVM AOT backend (Ph4b) | A4 | XL |
| G5 | capability-enforced codegen (Ph5) | A5 | M |
| G6 | ✅ delivered 2026-11-29: `abi/` (backends, values, programs, faults) + `abi/run.b` harness over B0/B1, held by `checks.abi-conformance` | A1 | M — no freeze: pure addition |
| G7 | composite-artifact linker + its corpus class | A5 | L |
| G8 | `mokei`: the once-declared data model | D1 | M |
| G9 | schema + type renders from G8 | D2-3 | M |
| G10 | fragment-validity lint against the model | D4 | S |
| G11 | model-derived invalidation in kyasshu | D6 | S |
| G12 | `signal`/`store`/`machine` + `gamen::diff` | D7/F6 | L |
| G13 | graphql-ws subscriptions (F9/D8) | B | M |
| G14 | hydration + `Capability::Dom` import table (F8) | B | XL |
| G15 | `blue dev` hot loop (F11) | B | L |
| G16 | PWA offline routes + persist policies (F10) | B | M |

**Product and tooling (mostly NOT freeze-gated):**

| G# | Missing part | Track | Size |
|---|---|---|---|
| G17 | dogu GitHub birth (chain-starved, watcher armed) | B0 | — |
| G18 | maku's real `source()` dep + lock | B1 | S |
| G19 | repo-forge blue-app archetypes | B2 | M — no freeze |
| G20 | app #2 via the generator | B3 | M — no freeze |
| G21 | ✅ delivered 2026-11-29: dogu/table/ (data_table, filter_bar), 33/33 | B4 | S — no freeze |
| G22 | reference-library expansion past wave 4 (counted) | B | L — no freeze |
| G23 | compile-time CSS resolver + emission | B | L |
| G24 | ishou TokenSet ingestion into `language()` | B | S |
| G25 | web-service app shape (kyuuji) | C1 | M |
| G26 | wasm + wasi app shapes | C2-3 | M |
| G27 | ios/android non-game shape | C4 | L |
| G28 | desktop from one Bluefile (F15) | C5 | M |
| G29 | `blue ci` workflow renderer + hand-YAML gate | E/S1 | M — no freeze |
| G30 | `blue release` verb | E/S2 | M |
| G31 | `blue deploy` verb | E/S3 | M — no freeze |
| G33 | promotion ladder in the Bluefile | E/S6 | M |

**Fleet:**

| G# | Missing part | Owner |
|---|---|---|
| G34 | rio power-cycle | operator |
| G35 | egress-flap root cause | agent |
| G36 | kensa-pentest-access leaf fix | agent |
| G37 | kensa-site 502 fix | agent |
| G38 | runner-pool + origin reversion on rio's return | agent |

Build order follows each track's law; the no-freeze rows (G19-G22,
G29, G31) are startable any session, today. G32 (`blue status`) landed
2026-11-29: the blue program `crates/blue-lang-cli/blue/status.b`, compiled
into the binary. G6 (the ABI conformance harness) landed 2026-11-29: `abi/`
holds the corpus and `abi/run.b` the matrix, green over B0 and B1.

## Precedence when tracks compete

A0 > B0/B1 > the engagement's close-out at its hour > D0/D1 (they unlock
everything) > A1 > B2/B3 > everything else. When in doubt: the step that
unblocks the most other steps wins; among equals, the oldest unfinished
row wins.
