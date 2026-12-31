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

- **Freeze: LIFTED** (operator, 2026-11-30 ~09:00Z: "just lift the freeze
  completely and lets get code in") — recorded in `docs/COHESION.md`. All
  ❄️ marks below are now buildable. The wave/unit discipline (§5, §3 of
  COHESION.md) remains the quality standard; work lands through it. The rows marked "no
  freeze" (pure additions, family and product repos) proceed (R21,
  amended 2026-11-30). The cohesion track below is the freeze's exit.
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
| A2 | Phase 2: blue-seam (flat layout, verifier, marshalers) + S1/S2/S6 corpus rows — spec: docs/BLUE-SEAM.md | fault battery red-run |
| A3 | Phase 3: heapless posture (B7 row) | negative-test battery (✅ B7 live 2026-12-23 for the scalar zone; ✅ frame lists; ✅ strings 2026-12-24) |
| A4 | Phase 4a/4b: Cranelift + LLVM rows; artifact-level S3 in CD | matrix on shipped artifacts |
| A5 | Phases 5–6: capability codegen; the zero-trust showcase (a DEMONSTRATION by then) | composite-equals-monolithic |

**Next action: none.** Track A is done: A3, A4, A5, B2 and B6 are on main, measured 2026-12-24; BACKENDS-ABI §7 (E1 to E5, the schema catalogue and its matrix cells) 2026-12-25. The matrix runs the shipped `blue-heapless`, `blue-native` and `blue-threshold` packages, the standard library included.
The matrix has 12 rows and 8 live backends: B0 walker, B1 VM, B2 WASM in a
JavaScript engine, B3 WASI, B4 Cranelift baseline, B5 LLVM baseline, B6
kernel eBPF (the kernel family), B7 heapless Cranelift. The cranelift and
llvm conformance columns hold 889 rows each on aarch64-darwin and
x86_64-linux.

| Step | State |
|---|---|
| A0, A1 | ✅ |
| A2 | ✅ S1, S2, S3 (30 triangles), S4, S5 at the language wall (30 backend walls). ✅ S6: tier-0 costs equal the writer's bytes, and `blue ir --cost` crossings equal the measured `host_io`. ✅ the LSP hover of a definition lists each crossing with its cost |
| A3 | ✅ scalar zone (B7). ✅ frame lists on the data stack: a fixed slot per indexed list, freed on return, an out-of-range index declines (`crates/blue-lang-codegen/tests/heapless.rs`, the `scalars` family). ✅ scope rooting: a list passes down to a zone callee as a pointer, one instance per length and item kind, and a callee that returns or stores it is refused. ✅ strings 2026-12-24: a string crosses the door as text and is read natively through `chars`, `nth`, `first`, `last` and `length`; a one-character literal is a scalar; an index past the end declines (`a_string_crosses_the_door_and_is_read_natively_through_its_characters`, and the showcase proof answers on the heapless door). |
| A4 | ✅ 4a baseline (B4): named functions as Cranelift control flow over the running program. ✅ 4b (B5): the same plan through LLVM's C API, loaded with `dlopen`, no waiver. Each answers 244 calls natively across 9 of 9 corpus rows. ✅ `try` lowers to a protected region; a raise inside it lands in its handler on every native door. ✅ a construct the IR refuses (spawn, receive, eval) refuses its own function, and the rest of the program still compiles. ✅ `and`/`or` evaluate an operand only on the branch that needs it. ✅ 4c: LLVM emits an object, stored under a key over the plan, the withheld set and the target, and linked by a later run (`BLUE_CODE_CACHE`); a damaged object is emitted again; `--door native` takes LLVM, else Cranelift, else the walker |
| A5 | ✅ Phase 5: a function that reaches a host word under a withheld capability is never compiled, its call runs on the walker under the run's frame, and an object stored under one withheld set is never linked under another. ✅ Phase 6: `examples/zero-trust-edge-gateway`, an XDP edge, a sealed plugin (`sekisho`, floor empty in the lock), a supervised worker whose crash replays, and `proof.b` holding the composite to the monolith on the cranelift and native doors (`checks.example-zero-trust-edge-gateway`) |

A4 buys the backend that V6's `IsCompiledFrom` theorem is stated over
(RATTLE.md).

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
| B5 | F6 signals/stores; F11 `blue dev` | per FRONTEND-PLAN |
| B6 | F8 hydration; F13 kensa console pilot | per FRONTEND-PLAN |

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

## Track W — cohesion (one model per domain; the freeze's exit)

Canonical: [`COHESION.md`](COHESION.md) (the plan, its units and its
rulings) + [`cohesion/LENSES.md`](cohesion/LENSES.md) (the audit's 25
lenses). Each wave is a set of units; a unit is ✅ when its lock is green on
main. A ruling a unit makes is a row in § Rulings below, from R14.

| Step | Work | Gate |
|---|---|---|
| W0 | Wave 0's first land: U2, U4, U6, U7, U11 (R14 to R16) | on main 2026-11-25 |
| W0b | Wave 0's second land: U3, U8, U9, U12, U14 (R17 to R20, R23); then the held U1, U5, U10, U13 | the land run greens; main fast-forwards |
| W1 | Wave 1: one table per concern (COHESION.md §5) | every wave 1 unit ✅ |
| W2 | Wave 2: unifications on the tables | every wave 2 unit ✅ |
| W3 | Wave 3: closing the chains | every wave 3 unit ✅ |
| W4 | The re-audit with the 25 lenses (COHESION.md §10.4) | no new finding of medium severity or higher |

The track's gate is [`COHESION.md`](COHESION.md) §8, the six exit criteria;
when all six hold, the freeze ends.

**Next action: W0b** — land `cohesion/wave-0b` with `git land`, then the
held units, then W1. R22 is held for U10's D3 ruling in wave 1.

## Track P — the realtime pack (blue at frame speed, per program)

Canonical: [`REALTIME-PACK.md`](REALTIME-PACK.md). Tier: **DESIGN**
(2026-12-20). The forcing function is cabine, whose mesh upload took 24.9 s
on the walker (a frame is 16 ms). A program declares the pack; no other
program changes.

| Step | Work | Gate |
|---|---|---|
| P0 | the cab bench, a ratchet of ms, steps and bytes | a rise is red |
| P1 | `profile(:realtime)`: kitei switches plus a blueshift position | conformance equivalence |
| P2 | the VM takes calls through a value (G18, the door's G19 refusal) | the cab's door is `vm` |
| P3 | Float lists, Float maps and Float lambdas in the native tier | a bench row runs native |
| P4 | unboxed Float arrays with bulk Rust words | normals row ≥ 20× |
| P5 | `native(...)`: compiled by declaration | first run native |
| P6 | `blue dev`: rebuild a changed `def_hash`, swap it live | an edit shows in < 1 s |
| P7 | frame arenas as an opt-in rule | measured on P0 (R12) |

**Next action: P0.** Depends on: kitei `:opt_in` (done, bidama-kitei
292e0d0), Track A for P5's backend.

## Track L — model efficiency (one canonical form per idea, measured)

Canonical: [`HORIZON.md`](HORIZON.md) H9 (the model eval and repair
diagnostics, built) and [`introduction.md`](introduction.md) (the public
statement). Blue's syntax is admitted by a fixed task benchmark (equal or
better first-try pass rate and cache share, cost not worse) and ships as a
mechanical rewrite of every blue program. Order (no freeze: pure additions,
except L.M0 and L.P12, which follow the freeze rules for blue-core):

The steps below are rendered from the plan's ledger, one record per step with its four
tests and its acceptance check; edit the ledger, never this table.

<!-- kouteihyou:begin (generated by roadmap/roadmap.b render; do not edit) -->
| Step | Work | Status | Depends on |
|---|---|---|---|
| S.T0 | the split tool: `blue/gen/split.b` (plan, consumers, declare, extract, retire) generating docs/SPLIT.md, and repo-forge's `bidama-repo` archetype (Bluefile, flake pinning blue by lock, catalog, coverage, heni, CI via substrate's nix-fleet, README) | done | — |
| S.P1 | split pilot: henkan, nezame and seimei leave blue end to end with the tool (history kept, repos declared, CI green), blue pins them as `source` rows and stays green, nix's consumer of nezame relocks; the N1 ratchet measured: derivations and wall time rebuilt by one leaf change, before and after | in-flight | S.T0 |
| S.C0 | the earlier copies: bidama-chokkan, -fuuin, -hyouji, -houshi, -sendan, -shiryou, -todokede and -rigaku hold copies of blue's bidamas that blue kept editing; each is re-extracted from blue's newer copy by the tool, and the three family repos (houshi, hyouji, sendan) are deprecated, since no two bidamas change together (largest co-change Jaccard 0.14 over 647 commits since 2026-08-01); nix's `source("sendan")` moves to the per-bidama repos | planned | S.P1 |
| S.E0 | the compiled-in distribution follows the pins: blue-lang-pkg embeds the packages of blue's pinned `source` rows beside its own, so a Rust host (banken's `shinsatsu`, motenashi) resolves a moved bidama with no BLUE_PATH | planned | S.P1 |
| S.G0 | one search across the estate: blue's generated views (CATALOG, arika SNAPSHOT, word-shapes, verb tables, REFERENCE, kitei) and arika read every pinned bidama repo, so moving a bidama blue's programs reach changes no answer | planned | S.P1 |
| S.M0 | the maintenance cycle: formigueiro and tend bump `blue` in every bidama repo on a cadence (`nix flake update blue`, `blue lock .`), each repo's own CI decides, and blue bumps its source pins with `blue lock .`; a corpus-wide rewrite (HANGI M0) runs across the estate | planned | S.P1 |
| S.B1a | split batch: leaves blue's programs do not reach: keiyu saishikou chokkan gurafu koutei ugoki touroku | planned | S.P1, S.C0 |
| S.B1b | split batch: leaves blue's programs do not reach: shinsatsu utsushi shuusei shinchoku angou kurasuta ongaku | planned | S.B1a, S.E0 |
| S.B1c | split batch: leaves blue's programs do not reach: toride chozou koubou todokede toriyose | planned | S.B1b |
| S.B1d | split batch: leaves blue's programs reach: fuuin junni umu hannou kitei burauza sabi heni | planned | S.B1c, S.G0 |
| S.B1e | split batch: leaves blue's programs reach: kodou gaisou okite khipu bunsho hon yomi kakehashi hashiru | planned | S.B1d |
| S.B2 | split batch: batch 2, each after its last dependent: eigyou gitto hizuke ibuki isshou kaaneru kikaigo kuzushi maakuappu mitoshi mokuroku suugaku ukai | planned | S.B1e |
| S.B3 | split batch: batch 3, each after its last dependent: fairu gamen kiwari kueri seikika shomei | planned | S.B2 |
| S.B4 | split batch: batch 4, each after its last dependent: baito ran shinsuu shisutemu | planned | S.B3 |
| S.B5 | split batch: batch 5, each after its last dependent: settei shuugou | planned | S.B4 |
| S.B6 | split batch: batch 6, each after its last dependent: deeta hikisuu kousei tesuto | planned | S.B5 |
| S.B7 | split batch: batch 7, each after its last dependent: hadome jisho | planned | S.B6 |
| S.B8 | split batch: batch 8, each after its last dependent: kyohi moji | planned | S.B7 |
| S.B9 | split batch: batch 9, each after its last dependent: junjo | planned | S.B8 |
| S.B10 | split batch: batch 10, each after its last dependent: ronri | planned | S.B9 |
| S.B11 | split batch: batch 11, each after its last dependent: kansuu retsu | planned | S.B10 |
| S.B12 | split batch: batch 12, each after its last dependent: kazu | planned | S.B11 |
| S.Z | blue/bidamas is empty and the gate is on: zenbu (the facade) moves last, and blue's flake check and prepush refuse any `bidamas/` directory and any Bluefile `packages` declaration in the repository | planned | S.B12 |
| L.U0 | `blue arika prefix`: the ranked vocabulary prefix and its hash | planned | — |
| L.U1 | canonical chunks: `format(def)` per fact row, keyed by `def_hash` | planned | — |
| L.U3 | the development task set: grow blue's `eval/` harness (10 tasks, a scorer, a census ratchet) with infrastructure tasks, sized by a power calculation, including a timed newcomer task | planned | H.D0 |
| L.E1 | LSP tier 1: reachable-with-import words, record fields, idiom snippets | planned | L.U0 |
| L.E2 | code action "this is a known word" | planned | — |
| L.E3 | LSP tier 2: completion from a known definition's shape (exact, renamed or wrapped) | deferred | H.U4, H.U5, L.E1 |
| L.E4 | LSP tier 3: model completion as inline ghost text, checked by `blue check` before it is offered; completion items where inline completion is not rendered | deferred | L.E3, H.U4 |
| L.E5 | fleet wiring: the fleet's neovim consumes the public editor kit and turns it on by default | planned | L.E1, L.P8 |
| L.E6 | per-completion telemetry: tier, latency, accept, cache layer, edit distance | deferred | L.E4, H.U6, H.U7 |
| L.M0 | `blue migrate --corpus`: enumerate every repo with a Bluefile (tend's workspace), apply the change's fixer, prove each definition equivalent, write one receipt per repo, open the commits | planned | L.P4 |
| L.P1 | canonical grammar export: `kiwari::canonical` drops every spelling a B-code refuses and renders `blue.lark` and `blue.gbnf`; today kiwari's tree-sitter `grammar.js` still accepts synonyms (`\|\|`, `∨`, `≡`) | done | — |
| L.P2 | repair-census ratchet (the open item of HORIZON H9, which owns the census; this row is its ratchet, not a second owner): `REPAIR_CENSUS` in `blue-lang-check` `fixes.rs` (checked: present) lists rules without a full repair (53, per the review); the count may only fall | planned | — |
| L.P3 | J11, the surface-mechanics share: the measurable form of "the vocabulary carries the meaning" | planned | — |
| L.P4 | `def_hash` golden corpus across releases (extends HORIZON H3, code as content), and a domain-bump rule (the v1 domain string at `def_hash.rs:540` has no golden test) | done | — |
| L.P5 | receipts from local `blue check` and `blue test`: codes, counts, durations, version, no source text | planned | — |
| L.P6 | running untrusted blue: an isolated worker per judge, no network, step, memory and wall-clock bounds, a quota | deferred | H.U4 |
| L.P7 | **BLOCKS** install without nix: signed static binaries for linux x86_64 and aarch64 and darwin arm64, a brew tap, `cargo install` on a clean image; needs the release signing key | blocked | — |
| L.P8 | public editor kit: `editors/` generated from one declaration for neovim, helix, kakoune and vim-lsp, and an upstream tree-sitter PR | planned | L.E1 |
| L.P9 | LSP latency ratchet: the server uses full sync only today (`server.rs:997`); the tier-1 SLO (p95 ≤ 50 ms) needs a measurement and then incremental sync | planned | — |
| L.P12a | an old blue names the version a Bluefile needs and the command to get it (P12 first deliverable) | planned | — |
| L.P12b | version requirement and edition: `blue(">= x")` and `edition` in the Bluefile, blue uses or fetches the required version, `blue migrate --edition` | planned | L.P12a, L.M0 |
| L.Q1 | `taki`: an ordered tier chain with the four paths (miss, failure, false hit, floor), bounded time and cost per step, an observed transition record | planned | — |
| L.Q3 | tier 2, intent: arika `ask` maps a request to one query verb, calibrated on arika's golden questions and grown from receipts | deferred | L.Q1 |
| L.Q4 | tier 3, structural: arika T0-T3 as a `taki` tier | deferred | L.Q1 |
| L.Q5 | tier 4 plus fusion: `junni` RRF over lexical and dense | deferred | L.Q1 |
| L.Q6 | `ruiji`: flat KNN, then ANN behind a Rust primitive; per-entry thresholds; measures canonical vs raw embedding | deferred | L.Q1, L.U1 |
| L.Q7 | the verifier gate: `blue check`, tests, `def_hash` dependency match; the false-hit path evicts or demotes | planned | L.Q1 |
| L.Q9 | `saigen`: replay and the tier cost model | deferred | L.Q1, H.U6 |
| L.A1 | `sutoriimu`: idempotency ids, DLQ, lag, read-your-writes tokens | planned | H.A0, S.P1 |
| L.A2 | `worker(...)` in `service(...)`, rendered by haibi; replicas by lag through a `vigy` | deferred | L.A1 |
| L.A3 | `shigoto`: budgets and a limiter surface over samba | deferred | — |
| L.B1 | `keiryou` metering | deferred | H.U6 |
| L.I1 | in-scope generated records in every context pack (record fields, kinds, `shigen` resources) | deferred | H.U4 |
| L.I3 | infra-aware completion: leaves, estates, postures and the proof posture | deferred | L.E1, B.U5, H.U6 |
| L.L0 | the receipt gate: blue CI refuses a change to the grammar spec, `okite`, the rule registry or the fmt laws unless the commit carries a benchmark receipt reference or updates the receipt file, with a waiver line naming a world-fact | planned | H.U9 |
| L.F3 | the PreToolUse hook asks the cache tiers 1-3 (exact, intent, shape), still advisory (R9) | planned | L.Q1, L.Q4 |
| L.F5a | the neovim AI experience in the editor kit: completion tiers, repair, refactor-to-word, explain, generate, ask buffer | planned | L.P8, L.E1, L.E2, H.U4 |
| L.F5b | the LSP-only face for helix, kakoune and vim-lsp | deferred | L.F5a |
| L.F6a | CLI `blue ask`, talking to the service, falling back to no-model search | planned | H.U4, H.Q8a |
| L.F6b | CLI `blue complete` and `blue fix` (deterministic fixes first, then model repair) | deferred | L.F6a |
| L.N1 | per-bidama derivations that rebuild only their dependents (the `nix-efficiency` skill); ratchets on derivations rebuilt per one-bidama change and on regen wall time. Delivered by the split track: each bidama in its own repository rebuilds only itself and its dependents (S.P1 measures it, S.Z closes it) | planned | S.P1 |
| L.N2 | shift left: every prepush check also runs in `blue check` and as an LSP diagnostic with a code action ("generate a `@doc` stub", "add a test naming this helper", "use the replacement word"); prepush only confirms | planned | — |
| L.N3 | glosses everywhere: every bidama name and B-code carries its English gloss in completion, hover and diagnostics (arika already holds the glosses); `blue explain <name or Bxxxx>`; a glossary page generated from `NAMES.md` and the rule registry | planned | — |
| L.N4 | the newcomer task: a scripted task in set D, from install to a green `blue test`, timed per release for J14; its error messages reviewed by the read-aloud test | planned | L.U3 |
| L.N5 | the seeded-bug task: AI-written blue from set D with one seeded bug; a person locates and fixes it using only blue's tools (`blue context`, arika, `blue explain`, receipts), timed per release for J17 | planned | L.N4, H.U6 |
| L.ML0 | the training set: call sequences, shapes and word contexts from arika facts and opted-in receipts, de-identified and versioned | planned | H.U6 |
| L.ML1 | next-word ranking: an n-gram over call sequences first, a small model only if it beats the n-gram offline; it ranks tier 1's completions in the LSP | planned | L.ML0, L.E1 |
| L.ML2 | continuous "where is blue missing a word": clustering of repeated shapes (arika `groups`, T3 lgg) into candidate words and forms, each with its instances and the saving it would bring | deferred | L.ML0 |
| L.ML3 | idiom notes: code whose surprisal under ML1 or whose shape is rare gets an information-level LSP note, never a gate | deferred | L.ML1 |
| L.ML4 | retrieval ranking for tiers 4-6, learned from accept and reject receipts | deferred | L.ML0, L.Q5 |
| L.ML5 | the model registry and evaluation harness: version, offline score, benchmark gate, serving switch with an off value | deferred | L.ML0 |
| L.RT1 | runtime baselines: message-send cost by payload size (deep copy today, shared `Arc` strings), hot-loop cost with and without the reduction check, process spawn cost, as ratchet files | deferred | — |
| L.RT2 | the seam surface: typed per-zone settings `send`, `preempt`, `contain`, `share` with named values, declared per bidama, process or declaration, checked, and shown by `blue shift` | deferred | — |
| L.RT3 | move-on-send: a value proven unique moves to the receiver with no copy (`send: move`), and the sender can no longer reach it | deferred | L.RT2 |
| L.RT4 | frozen shared values: `freeze` makes a value deeply immutable and shares it across processes by reference (`send: frozen`), like BEAM's refc binaries; strings already share | deferred | L.RT2 |
| L.RT5 | per-process arenas (sumika proper): each process allocates in its own region, a process exit frees it in O(1), and nothing outside the process points into it | deferred | L.RT3, L.RT4 |
| L.RT6 | cheap reduction checks in compiled code (a counter decrement and a branch per loop back-edge and call) and their elision for loops the checker proves bounded (`preempt: elided`) | deferred | L.RT1 |
| L.RT7 | starvation and fairness: one process in a tight loop never delays a sibling past its slice; native or unchecked code is the declared seam | deferred | L.RT6 |
| L.RT8 | crash containment: a panic or a typed crash ends only its process, frees its state, and leaves no leaked or poisoned shared state; FFI runs as `contain: port` (another OS process) or `contain: wasm` | deferred | L.RT2 |
| L.RT9 | cheap spawn: the standard library image is frozen once and shared by every process, so a spawn copies nothing but its own globals | deferred | L.RT4 |
| L.RT10 | `contain: wasm` placement for a process: a WASM instance with fuel metering and hard memory isolation, at a copy cost (the Lunatic model, through placement) | deferred | L.RT2, L.RT8 |
| L.AS2 | structured concurrency: handles, `await`, `scope`, `all`, `any`, `race`, `cancel` (ASYNC A2) | deferred | — |
| L.AS4 | channels (rendezvous, bounded, unbounded; mpsc, broadcast, watch), `select`, streams with backpressure, `throttle`, `retry` (ASYNC A4) | deferred | L.AS2 |
| L.AS5 | `supervise` with restart windows and backoff (ASYNC A5) | deferred | — |
| L.AS7 | the WASM rung on `wasi:io/poll` (ASYNC A7) | deferred | L.AS2 |
| L.CM1 | request and reply: `call` and `reply` with a deadline, one reply or a timeout, never silence | deferred | L.AS2 |
| L.CM2 | one transport interface behind the words: in-process move or borrow, light-process copy, move or frozen, OS-process shared-memory ring or pipe, node NATS and JetStream | deferred | L.CM1, L.RT2 |
| L.CM3 | remote processes: `pid@node` addresses, remote send, link and monitor over NATS, partitions surface as `:noconnection` | deferred | L.CM2 |
| L.CM4 | supervision across levels: a supervisor child may be a light process, an OS process, a wasm instance or a remote service, with the same strategies | deferred | L.AS5, L.CM3, L.RT8 |
| L.CM5 | benchmarks per level: message latency and throughput against Erlang, Go channels, tokio, crossbeam and NATS on the same machine, as a ratchet | deferred | L.CM2, L.RT1 |
| L.CM6 | chaos per level: kill a light process, a host process, a node; supervisors restore, and no message is lost where the contract says at-least-once | deferred | L.CM4 |
| L.CAT1 | durable workflows: a process replayed from its recorded run (extends `blue run --record` and `blue replay`) survives a crash and resumes | deferred | L.CM2 |
| L.CAT2 | virtual actors: a named process activated on its first message and placed by the runtime | deferred | L.CM3 |
| L.CAT3 | shard per core: processes pinned to one scheduler, no cross-shard sharing | deferred | — |
| L.CAT4 | promise pipelining on request and reply across nodes | deferred | L.CM3 |
| L.CAT5 | transactional cells inside one process (`share: transactional`), low priority | deferred | — |
| L.CAT6 | a microVM placement for a unit (kernel-level boundary at container speed), through placement | deferred | L.CM2 |
| L.CFG1 | one setting model: every axis (isolation, transport, scheduling, reclamation, backend, compilation, layout) a typed per-zone setting resolved by precedence over the posture lattice and the beam model; `blue shift` shows each value and its source | deferred | L.RT2 |
| L.CFG2 | pinned and invalid settings: `pin(...)` for settings a contract depends on, and the contradiction table refused per zone with its typed reason | deferred | L.CFG1 |
| L.CFG3 | the equivalence property test: a program runs under every allowed combination of variant settings and must give equal results | deferred | L.CFG1 |
| L.CFG4 | the selector: picks variant values from pinned profile data and checker facts, deterministically, and records each choice with its inputs | deferred | L.CFG3, L.CFG7 |
| L.CFG5 | layout settings: boxed or unboxed, struct-of-arrays or array-of-structs, packed records, frozen or owned, with ABI-pinned layouts | superseded | L.CFG2 |
| L.CFG6 | named profiles: each architecture in the catalogue as a bundle of settings named by what it guarantees; `blue shift --profile` | superseded | L.CFG1 |
| L.CFG7 | the profile file: versioned profile data in git that the selector reads, with its schema | superseded | L.CFG1 |
| L.CFG8 | the profile gate: new profile data lands only when the benchmark shows quality held and cost not worse, and a stale profile file is red | deferred | L.CFG7, L.RT1 |
| RG.0 | the wire: the proof posture is read; `blue check` and `blue test` resolve it per def (def @proof, file @proof, Bluefile proof(), else the implicit default), `audit` lists goals, `strict` refuses a def with an undischarged goal by name and lets its siblings run, an unlowered def is counted as debt; the implicit default stays off until RG.9 | done | — |
| RG.1 | the goal set: every partial op lifts a typed goal (division and remainder by zero, index bounds, nil from absence, missing map key, failed conversion, raise reached, integer overflow at the declared width), claims as typed terms, not strings | planned | RG.0 |
| RG.2 | the auto prover: goals discharged without a proof value by constant folding, interval analysis over the IR, linear integer arithmetic (omega class), congruence closure and the type facts the check stage holds; pure Rust in blue-lang-ir, each discharge a checkable certificate | planned | RG.1, RG.43 |
| RG.3 | contracts at the def: `@spec requires: / ensures:` as keiyaku terms over mathematical views; a callee's requires becomes the caller's goal, its ensures the caller's fact; `.old/.new` at seam mutation; implicit source (OBLIGATION-ENGINES § 6): builtin signatures and check-stage types are every call's implicit requires | planned | RG.2, RG.3a |
| RG.4 | the ladder: bare (no undefined behaviour), `never_panics` (no raise reachable), `total` (terminates: structural recursion recognised, else a `decreases` measure), `unconfined`; a def's rung is declared or inferred and shown by the LSP; implicit source (OBLIGATION-ENGINES § 6): bounds(steps:) is the termination fallback at the guarded tier, counted | planned | RG.3 |
| RG.5 | the agent loop: `?` holes that print their goal, the goal at FILE:L:C, `blue prove --json`, exit codes 0 accepted / 1 refused / 2 bad call / 3 could not tell (rattle's contract), and refusal text that says what to write | planned | RG.2 |
| RG.6 | the axiom ledger: every host word and seam call is an axiom with a contract; axioms are listed in the Bluefile, printed by verify, and an unlisted one refuses | planned | RG.3 |
| RG.7 | the IR's reach: lower the constructs the corpus needs (append, string?, compare, map, try, captured mutation, wide records) until every file of the cabine corpus lowers; the unlowered count is a ratchet that only shrinks | planned | RG.0 |
| RG.8 | seam linearity: a seam resource (file handle, socket, lock, transaction) is consumed exactly once; a dropped or doubled one is a goal | planned | RG.1 |
| RG.9 | the debt reaches zero: the implicit default is strict since RG.0f; blue's std and each repo pay their proof-debt list down to empty, and a repo that keeps debt is listed with its count, which only shrinks | planned | RG.2, RG.3, RG.4, RG.5, RG.6, RG.7, RG.0f |
| BD.1 | blood absorbed, the words: tesuto's smallest and counterexample (a failing value shrunk as data), tesuto/tansaku (every reachable state of a handler explored: safety, deadlock, promises under fairness, claims that must be met) and gurafu's components, on main and in the distribution | done | — |
| BD.2 | the machines that ship are explored beside their own tests: eigyou/tajuu's stream states between two peers, and a service package's rate limiter over a window | done | BD.1 |
| BD.3 | tansaku's two missing judges: linearizability of a recorded history (Wing-Gong with Lowe's memo), and symmetry folding that is certified against the exact walk | planned | BD.1 |
| BD.4 | an allocation budget per definition: a definition states the most live bytes or allocations one call may cost, judged by blue test and refused for that definition alone | done | — |
| BD.5 | a benchmark verdict that can say inconclusive: paired runs with a confidence interval, an A/A control, and the machine's load in the receipt | planned | — |
| BD.6 | the error kinds a definition can raise, worked out: a definition's own raises joined with its callees', less what it rescues, shown by blue query and the LSP; no signature word | done | — |
| RG.46 | a fast version is admitted only when it is proved equal to the simple one: a def says `equals: NAME`, the claim is the same answer for every input its requires allows (a raise is an answer), and the engines pay it; so an author, a person or a model, may try any faster body and only a proved one stays | planned | RG.3, RG.22 |
| RG.47 | what a person must read, and nothing else: `blue prove --read` prints each contract with every word its meaning reaches, each axiom and each waiver; the verdict line names what it rests on (defs in scope, defs not lowered, tiers, axioms), and says proved only when nothing is left out | planned | RG.3, RG.6 |
| RG.48 | a contract may get stronger quietly, never weaker: each change to a contract, or to a word it reaches, is said to be first, tighter, weaker or the same, by proving old from new and new from old; a weaker one is refused at the land until a person gives the why | planned | RG.3, RG.47 |
| RG.49 | a contract is judged before a proof is tried: it is empty when no input meets its requires, an echo when it is its body written again, loose when a mutant of the body still meets it, and unused when no caller needs a clause; each is a finding by name, and the writer reads the doc, the tests and the callers before the body | planned | RG.3, RG.12 |
| RG.50 | the prover is attacked on every land: a set of defs known to be wrong, and slots an attacker fills (a proof, a contract, a helper word, a fact); any acceptance is a wrong yes, goes into the soundness ledger, and its case stays as a test; each guard of the checker is mutated and one attack must then get through | planned | RG.2, RG.43 |
| RG.51 | what the prover believes about an operation is held to what blue does: for each operation the goals and facts speak of, drawn programs are proved and then run on every evaluator, at the edges of each type; a def proved not to fail that fails is a wrong yes | done | RG.2 |
| RG.52 | two checkers, written apart: a second certificate checker, made from the certificate's written form and not from the first checker's code, must also accept; one that differs is a finding against both | planned | RG.22 |
| RG.53 | every kind of goal keeps three watched cases: one that must be proved, one that must be refused because a run breaks it, and one the prover must say it cannot read; so a prover that quietly stops proving, or calls its own gap your fault, turns red; a refresh of expected output may change words and never change which of the three it is | done | RG.2 |
| RG.54 | a wrong yes is closed the same day and fixed later: first the prover is narrowed so that kind of goal is said to be not readable, under the finding's id; then the cause is fixed, the narrowing is deleted and its test turned round; a narrowing past its date is red | planned | RG.43, RG.50 |
| RG.55 | a proof names what it was made for and holds only there: the def's hash, the evaluator, the switches that change how code runs (fuse, fold, native), the number and memory axes and the version; a run under any other set says not proved here, and never proved | planned | RG.13, RG.47 |
| RG.56 | a fresh reader audits the edge of a proof before release: a model with no history gets the code, the contracts and the record only, and is asked what the proof does not cover; each finding comes with the command that settles it, and that command is run before anyone is told | planned | RG.28, RG.47 |
| RG.57 | proving has a budget and a floor: time, memory and certificate size per def, each with a limit, and the count of proved defs, which only rises; a def over its limit is owed by name and never stops the others | planned | RG.2, RG.7 |
<!-- kouteihyou:end -->

**Next action:** the first `planned` step in the table whose dependencies are all `done`.

## Track V — the proof spine (rattle absorbed; rungs V0–V7)

Canonical: [`RATTLE.md`](RATTLE.md) (the absorption record and the rung
table). Rattle (anthropics, 2026-12-17, frozen) proved contracts can go all
the way to x86/Linux bytes; this track takes every load-bearing shape —
contract vocabulary, obligations at blue-ir, kernel-checked lowering, CLAIM
discipline, the refinement theorem — and none of its toolchain. The near
rungs (V0–V2) extend §V.20's ladder one step: **proven**. The far rung
(V6) is C2's far shore: years-scale, never scheduled before V4. Proof
posture is a blueshift position (V4), never a global semantic change.

**Next action:** V0 (the `contracts` vocabulary bidama) — after Track B's
current rung; V2 waits on Track A's IR holding (A0/A1).

Depends on: Track A (the IR), Track W (a new meaning lands through the
concept merge — the proof vocabulary is one meaning, one table).

## Track G — guest languages (operator ask, 2026-12-30)

Blue runs another language's programs by absorbing its tree, never by calling
its toolchain. Blood is the first
([BLOOD.md](BLOOD.md)). Like Mega Man: each language beaten leaves blue one
weapon, and one weapon is equipped at a time.

```mermaid
flowchart LR
  L[a language's programs] --> T[its tree, in blue]
  T --> P{positions on the blueshift<br/>one per axis}
  P -->|blue's defaults| B[values · checked numbers · turns]
  P -->|like: blood| G[addresses · native numbers · processes]
```

**One choice per axis.** A program takes blue's defaults, or a language's
profile (`like`), and may set one axis by itself. Two positions on one axis
cannot both hold. A position that is not built is refused by name.

| Axis | Blue's default | The other position |
|---|---|---|
| `numbers` | `vm`: checked, on the VM | `native`: typed loops as machine words |
| `memory` | `values` | `addressed`: one block of bytes, where an address is a place in it |
| `tasks` | `turns`: one stack, in turn | `processes`: each task a blue process |
| `text` | `utf8` | `bytes`: text that may hold any byte |

| Rung | What | State | Depends on |
|---|---|---|---|
| G.0 | the axes and the profiles as reusable parts of `tsugiki`; `like` as a setting of `yuketsu` | ✅ built, on a branch | — |
| G.1 | `numbers: native`: the assembler learns bits, unsigned and floats; typed loops compile in pure blue. Red until a Blood kernel gives the same bytes faster than the VM, measured | ✅ built, on a branch: 160 s to 1.3 s on four loops; 1.4 to 4.1 times Blood's own optimised build, blue's start included (rio, 2026-12-30). x86-64 Linux; scalars only, no lists | G.0 |
| G.2 | `memory: addressed`: reads, writes, atomics and layouts over one block | ✅ built, on a branch: 195 more tests pass over 23 files of the library (2026-12-30) | G.0 |
| G.3 | `tasks: processes`: two tasks may wait for each other in the middle of their work | ⏳ blocked in the core: a wait inside a callback of a built-in (`map`, `apply`) does not park. Shown to work outside one: two tasks waiting for each other in 351 µs. Worth 11 of the 1,733 library tests that do not pass (2026-12-30) | G.0, that repair |
| G.4 | `text: bytes` | ✅ built, on a branch: every byte value comes back as it was, and is printed as it was | G.0 |

**The order of the languages.** Python now, Go next, then Rattle, by the operator's word
(2026-12-31). The rest are ranked by what blue gains; the rank is a judgement, not a measurement.

| # | Language | The weapon blue keeps | Needs |
|---|---|---|---|
| 1 | Python | whole numbers of any size, and bodies that stop and go on; the largest body of programs people already have | G.0 |
| 2 | Go | goroutines, channels and `select` as parts any language can use; static types that make fast loops possible | G.0, G.3 |
| 3 | Rattle | contracts that a kernel checks; pays into RG.1 to RG.6 | G.0 |
| 4 | WebAssembly | every language that compiles to it (C, Rust, Zig, Go) without a grammar for each | G.1, G.2 |
| 5 | Koka | effects as handlers, a general form of `virtualize` | G.0 |
| 6 | Lean 4 | proofs as programs, for the proof track | G.0 |
| 7 | Gleam | small and typed: it measures how cheap a new language has become | G.3 |
| 8 | Unison | code named by content, against `def_hash` | G.0 |
| 9 | Zig | code run while compiling, layouts under control | G.1, G.2 |

**One Go program, many algorithms** (operator, 2026-12-31). Go fixes its scheduler and its maps inside
its runtime. On blue each is a position, so the same program runs on another one with no edit. ❌ none is built.

| Axis | Go's own behaviour | Other positions |
|---|---|---|
| `tasks` | goroutines on many threads | `turns`: the same order on every run; `explored`: every order in turn, to find a deadlock or a race |
| `maps` | a new order on each walk | `sorted`: one order, so output can be compared |
| `numbers` | a sum that is too big wraps | `checked`: it is refused, with its place |

The judge is Go's own `test/` directory and `go run` on the same file: same output, same exit status.

**Next action:** the core repair that G.3 waits for; then Python against CPython's own
tests; then Go: parse its standard library and compare the trees with `go/ast`.

## Track T — typed test tiers (operator ask, 2026-12-19): enforcement per codebase kind

**DESIGN.** Blue enforces test-beside for bidamas; the same enforcement
must reach the service and app layers, and the project's KIND decides
which gates bind — the Bluefile already knows the kind (a `service()`
row, a `run()`/`app()` row, `packages()`), so detection is free:

| Kind (detected from) | Gate that binds | Tier |
|---|---|---|
| bidama (`packages(dir)`) | test-beside coverage (EXISTS: `checks.test-beside`) | shipped |
| service (`service(name)`) | every declared surface word has a CONTRACT test (a `test` block that calls it through the generated client, not the internal fn); integration receipt = one end-to-end `run` row asserting a real answer through the running service | design |
| app (`app(name, file)`) | the program's `main()` has a run-row receipt asserting its output (EXISTS as freshness; the BEHAVIORAL assert is design); UI apps additionally gate on the parity oracle | design |
| host program (`run(name, file)`) | the run's output pinned and asserted (freshness today, behavior design) | design |

The law: **a kind's gates are derived from the rows the Bluefile
declares** — detection is declaration, no new vocabulary; a service
row without its contract tests is RED the way a bidama without
test-beside is red today. Rungs: T1 the service contract gate, T2 the
app behavioral receipt, T3 the parity-oracle gate for GUI faces.

## The engagement (parallel, time-boxed)

Window 4 runs to 08:00Z 2026-11-30; close-out sequence per the
kensa-engagement skill (stop units → final sync → hakken → triage → notas
→ phase off). Not a track — a scheduled event with a checklist.

## The gap register (every part that does NOT exist, one row each)

Assembled 2026-11-29 by walking every plan's ❄️/❌/⏳/gap rows. This is the
complete build list; a row leaves it when its receipt lands. Nothing
outside this register is missing — everything else exists and is reused.

Each row's id is a row of [`spec/gaps/gaps.b`](../spec/gaps/gaps.b), the
one ledger that allocates every G id (R19, R23). The register was assembled
as G1 to G38, ids the spec rows already used; each row took the id 38 above
(G1 is G39, G38 is G76), and its ledger row names the old id with `was(…)`.

**Language core (freeze-gated unless marked):**

| G# | Missing part | Track | Size |
|---|---|---|---|
| G39 | blue-seam: flat ABI layouts, verifier, marshalers (Ph2) | A2 | L |
| G40 | heapless posture + negative battery (Ph3): zone, battery and B7 done 2026-12-23; frame lists and strings done 2026-12-24 | A3 | M |
| G41 | Cranelift backend (Ph4a) | A4 | XL |
| G42 | LLVM backend (Ph4b): B5 live 2026-12-24 over ORC; object emission is 4c | A4 | XL |
| G43 | capability-enforced codegen (Ph5) | A5 | M |
| G44 | ✅ delivered 2026-11-29: `abi/` (backends, values, programs, faults) + `abi/run.b` harness over B0/B1, held by `checks.abi-conformance` | A1 | M — no freeze: pure addition |
| G45 | composite-artifact linker + its corpus class | A5 | L |
| G46 | `mokei`: the once-declared data model | D1 | M |
| G47 | schema + type renders from G46 | D2-3 | M |
| G48 | fragment-validity lint against the model | D4 | S |
| G49 | model-derived invalidation in kyasshu | D6 | S |
| G50 | `signal`/`store`/`machine` + `gamen::diff` | D7/F6 | L |
| G51 | graphql-ws subscriptions (F9/D8) | B | M |
| G52 | hydration + `Capability::Dom` import table (F8) | B | XL |
| G53 | `blue dev` hot loop (F11) | B | L |
| G54 | PWA offline routes + persist policies (F10) | B | M |

**Product and tooling (mostly NOT freeze-gated):**

| G# | Missing part | Track | Size |
|---|---|---|---|
| G55 | dogu GitHub birth (chain-starved, watcher armed) | B0 | — |
| G56 | maku's real `source()` dep + lock | B1 | S |
| G57 | repo-forge blue-app archetypes | B2 | M — no freeze |
| G58 | app #2 via the generator | B3 | M — no freeze |
| G59 | ✅ delivered 2026-11-29: dogu/table/ (data_table, filter_bar), 33/33 | B4 | S — no freeze |
| G60 | ⏳ reference-library expansion past wave 4 (counted): `yosooi/buhin` holds 144 of the 163 rows of Material, Carbon, Primer and the ARIA patterns, 2026-12-28; the rest needs a script and is in its `owed` | B | L — no freeze |
| G61 | ⏳ compile-time CSS resolver + emission: `yosooi::shitate` compiles the sheet from what a page wears, 2026-12-28; the `frontend` lowering is not built | B | L |
| G62 | ✅ delivered 2026-12-28: `ishou render --target blue` writes the palette as a blue package, and `yosooi::shitate::house` reads it | B | S |
| G63 | web-service app shape (kyuuji) | C1 | M |
| G64 | wasm + wasi app shapes | C2-3 | M |
| G65 | ios/android non-game shape | C4 | L |
| G66 | desktop from one Bluefile (F15) | C5 | M |
| G67 | `blue ci` workflow renderer + hand-YAML gate | E/S1 | M — no freeze |
| G68 | `blue release` verb | E/S2 | M |
| G69 | `blue deploy` verb | E/S3 | M — no freeze |
| G71 | promotion ladder in the Bluefile | E/S6 | M |
| G77 | one meaning for `empty?`: the builtin answers `false` to `empty?({})` and `jisho::empty?({})` answers `true`, silently (2026-12-28); one of the two moves, or a rule with a fix names the call | L | S |
| G78 | `blue lock DIR` writes through a `Bluefile.lock` that is a symlink, so locking a linked copy of a project changes the real one's lock (2026-12-28); write beside it and rename | E | S — no freeze |

**Fleet:**

| G# | Missing part | Owner |
|---|---|---|
| G72 | rio power-cycle | operator |
| G73 | egress-flap root cause | agent |
| G74 | kensa-pentest-access leaf fix | agent |
| G75 | kensa-site 502 fix | agent |
| G76 | runner-pool + origin reversion on rio's return | agent |

Build order follows each track's law; the no-freeze rows (G57-G60,
G67, G69) are startable any session, today. G70 (`blue status`) landed
2026-11-29: the blue program `bidamas/zenbu/cli/status.b`, read from
the distribution. G44 (the ABI conformance harness) landed 2026-11-29: `abi/`
holds the corpus and `abi/run.b` the matrix, green over B0 and B1.

## Precedence when tracks compete

A0 > B0/B1 > the engagement's close-out at its hour > D0/D1 (they unlock
everything) > W, the cohesion waves (they unblock every ❄️ row) > A1 >
B2/B3 > everything else. When in doubt: the step that
unblocks the most other steps wins; among equals, the oldest unfinished
row wins.

## One deliverable, one owner

Some deliverables are planned in several design docs under different ids.
Each has one owner row, which holds the state and the lock. The other ids
are aliases: they point at the owner and keep no state of their own.
Folded 2026-11-18 from a sweep of every plan doc.

| Deliverable | Owner | Aliases |
|---|---|---|
| ownership facts, cached by `def_hash` | PURE-BLUE M1 | FACTS W0 (the fact store in mondou) |
| reuse in place from inferred uniqueness | PURE-BLUE M3, B5 | FACTS W2 (static uniqueness) |
| supervisors, restart windows | PURE-BLUE R5 | ASYNC A5, BUILD-STACK S8, FRONTEND-PLAN S4 |
| `await`, `scope`, the `heikou` space | ASYNC A2 | BIDAMA-COHESION (heikou), STDLIB (heikou) |
| TLS in the runtime | PURE-BLUE R7 | HTTP2 P4, VERB-ROADMAP H1, FRONTEND-PLAN S1, placement G24 |
| the reader, source to tree | PURE-BLUE F1 | NATURALIZE-TREESITTER M3, CST-PLAN P0-P3 |
| secrets | SAFETY row 14 | STDLIB `himitsu`, BIDAMA-COHESION, SUBSTRATE, FRONTEND-PLAN S6, SERVICE-ARCHITECTURE `secret_open` |
| VM re-entry for callbacks | PERFORMANCE 3.3 | BLUE-SPEED row 2, COMPILE-TIME phase 4 |
| `placement` rendered to Flux | SERVICE-ACCESS A7 | BUILD-STACK S5, SUBSTRATE L1.4 |
| the self-hosting fixpoint | PURE-BLUE S1 | BLUE-NATIVE N9, N10 |
| the model eval and its task set | HORIZON H9 | L (the benchmark's development set grows from `eval/`) |
| the repair census | HORIZON H9 | L.P2 (its ratchet) |
| release signing and the production key | HORIZON H10 | L.P7 (waits on the key) |
| `def_hash` stability | HORIZON H3 | L.P4 (golden corpus) |
| running untrusted blue | L.P6 | HORIZON H13, H16 (the authority it enforces) |

## Rulings

One answer per question. An overridden text stays, marked superseded with a
dated receipt.

| # | Conflict | Resolution | Rejected | Date, who |
|---|---|---|---|---|
| R1 | the earlier rule "blue expresses derivations: cut it" vs full nix in blue | operator override: blue lowers to sui's derivation seam (`sui_spec::derivation::apply`), not to `sui-ir`. The earlier rule is superseded (2026-11-06) | lowering to `sui-ir` (it copies Nix syntax) | 2026-10-24, operator |
| R2 | the check ladder's "zero analysis at rung 0" vs nil-safety on by default | builtin signatures are declared, so the nil rule needs no inference across calls; narrowing is local to one function | a global inference pass | 2026-10-24, operator |
| R3 | `delay` re-runs a re-entrant thunk vs lazy scopes for overlays | a cycle is a typed refusal that names its path. The blackhole state is SAFETY.md row 19 (2026-11-06) | silent re-entry | 2026-10-24, operator |
| R4 | FlakeHub as the registry vs pleme-io sui | the Bluefile and the lock are the truth; sui is the primary backend; FlakeHub is optional and off | FlakeHub as primary | 2026-10-24, operator |
| R5 | arika's schema source: forge-gen (OpenAPI in) vs a blue schema | a blue schema over `toriyose/outou`; GraphQL, MCP tools and tables render from it | forge-gen: a third format, and a Rust MCP proxy | 2026-11-06, operator (D2-D4) |
| R6 | mokuroku reads source as text vs the engine's facts | one producer: mondou's emitter. mokuroku reads the facts in Phase 2 and keeps its output | a second analyser | 2026-11-06, operator |
| R7 | arika's own full-text words vs the `sakuin` verb space | arika is the first consumer of `sakuin` and drives it into existence | private full-text words inside arika | 2026-11-06, operator |
| R8 | arika's T6 vs codesearch | codesearch owns vectors, BM25 and trigrams; arika feeds it word chunks and calls it for T6 | a second embedding store | 2026-11-06, operator |
| R9 | a PreToolUse hook that blocks a copy vs one that advises | advisory; the `blue census --reuse` ratchet enforces | blocking at write time | 2026-11-06, operator (D6) |
| R10 | a default that moves work (folding, indexing, the memo) vs a step bound that counts work | the default stands down under any step bound or dispatch bound; its exactness is held by a test that runs without one (FACTS.md C2, C3) | counting the moved work against the bound | 2026-11-17, measured (`processes.spawn_server.dispatch_steps_refuses_a_long_message_and_keeps_the_state` went red) |
| R11 | PERFORMANCE R6, a guard dropped where types are proven, vs an interpreter that emits no type guard | PERFORMANCE R6 folds into the native tier (PERFORMANCE R7): proven types need no entry check there | typed operators on the VM (under 2 % at best) | 2026-11-17, operator |
| R12 | a default that is exact but slower vs the ratchet | a default ships only on a measured gain; the measurement stays beside the rule | shipping it for consistency with the cascade | 2026-11-17, measured (PERFORMANCE R5 on the walker, PERFORMANCE R11 arena) |
| R13 | PERFORMANCE 3.1 and BLUE-SPEED row 4, linear builtins moved to Rust, vs PURE-BLUE, the code moved into blue | both stand: the Rust runtime stays a fully supported fallback, so its builtins are made fast in Rust; the pure-blue runtime writes the same builtins in blue; C1, the three-way conformance, holds the two equal row for row | one runtime dropping its builtins for the other's | 2026-11-17, operator (Rust as the full fallback runtime); applied 2026-11-18 |
| R14 (U2) | CANONICAL-FORMS row 69 and B0047, a map holding a `nil?` key answers `.nil?` with that key, vs okite D0001, D0002 and D0010 and the same row's "each form answers the same on every input class" | `.nil?` is the nil test on every value and never a field, in the runtime and the check stage; a map's `nil?` key is read `m["nil?"]` or `m[:nil?]` | lowering every nil test to `(nil? x)`: a program's own `def nil?` would capture it, and every def_hash that tests nil would move | 2026-11-25, cohesion audit surface-1 |
| R15 (U4) | tatara-lisp's catch-visible tags (`type-mismatch`, `native-fn`) vs a blue keyword, which cannot hold `-`, so no `rescue` could name a runtime fault | every kind a blue program reads is snake case. The erase stage binds each caught error through one seam (`errors::in_blue_words`, the `blue-caught` head): it writes the tag in snake case and the car/cdr wording in blue's words. Every reader of a kind (`.kind`, `rescue :k`, `error_kind`, `to_s`, the uncaught printer) reads through the same seam. A hyphenated kind after `rescue` is read as the snake one (B0037). Naming a kind by meaning (`native_fn` split into `:not_found`, `:parse_error`) is the host-error seam's work, not this one | respelling in tatara (its tags serve its own Lisp, and blue builds on the released crate); respelling only at each reader (the value kept the hyphen, so `==`, rendering and mailboxes disagreed with `.kind`) | 2026-11-25, audit host-1 |
| R16 (U6) | C1's "a row hashiru has no code for is blind" read as any failed compile, and Int rows read from the exit status (b6e7063b), vs I1, R13 and spec/README's "a death is never a pass" | the native column reads a value only from what a `:show` run writes; any other exit or a signal is a crash. Both backend row drivers end an error through `kuzushi::exit_for`: 3, blind, only for a gap (`GAP_KINDS`) or the call-depth bound, and 5, red, for anything else. A name nothing native binds is refused before code is made, and a literal is decoded once (`kuzushi::literal_of`) | an exit status read as a value; a caught error of any kind read as a gap | 2026-11-25, audit (evaluators-4, evaluators-5, r2metal-13) |
| R17 (U3) | one text for a Float: `to_s` wrote one past 1e16 with no point (`10000000000000000`), the formatter wrote it as its literal (`10000000000000000.0`), and the audit's reviewers proposed Ruby's `Float#to_s` (`1.0e+16`) | a Float's text is the formatter's literal (B0033), one function, `blue_lang_syntax::render::render_float`: `10000000000000000.0`, `1.0e21`, `2.5e-300`, so `to_s`, the REPL, source and every emitter built on `to_s` write one text, and every finite Float keeps its point (D0005) | Ruby's layout, a second text beside the canonical literal; serde's `1e+16`, which Nix and YAML 1.1 read as no float | 2026-11-25, cohesion U3 |
| R18 (U8) | `git land --direct`, the operator's push to `main` (2026-11-20), vs "CI guards main" and every gate failing where it runs | a direct land commits the regeneration its rebase needs, then builds every check CI builds for a land, each attribute of `checks.<system>` on the landing machine's system (unless `BLUE_LAND_SYSTEM` names another), before it pushes with the host pre-push gates off, so a red check stops it before `main` moves and the checks judge the tree it pushes; `BLUE_LAND_DIRECT=project` (the Bluefile aggregate alone) and `BLUE_LAND_DIRECT=prepush-only` (the old path) are variants, off by default; the post-merge tier, `cargo test` and the consumers sweep still run after `main` moves; I6 counts hand-written Rust only, a rise needs a typed receipt in the ledger, and a blind measure is red | pushing first and fixing forward after CI reds (`669dfb7e`, `bfd48257`, `161459da`); a second, glob-based gate selection; the Bluefile aggregate alone as the default, which left 63 of CI's 342 `x86_64-linux` checks to run first after `main` moved (counted 2026-11-25) | 2026-11-25, cohesion plan U8 |
| R19 (U9) | G ids allocated in three places with no registry the runner reads: the architecture gap audit (G1 to G23, and the authority series G24 to G29 on 2026-11-07, which HORIZON H11 to H17 carry), this page's placement-parity row (G24 on 2026-11-16, G25 to G28 on 2026-11-20, G29 on 2026-11-25) and the marks in `spec/rows/`, so G24 to G29 each named two gaps | one ledger allocates every G id, `spec/gaps/gaps.b`, and the conformance runner refuses a mark or door rule naming a gap it does not hold or has closed, and an id with two rows. An id keeps the meaning this repository's marks and pages gave it: G24 the component's TLS, G25 to G28 the native column's closed gaps, G29 native `to_s` of nil, G30 and G31 tatara-lisp 0.4.26's macro gaps (U11), G32 the hash order of tatara-lisp-eval's `Display` (U3). The authority series, which no row or page here cites by id, takes G33 to G38, each row naming the audit's id with `was(…)` | the audit's first allocation keeps its id (it renames five marks of this wave, U6's G29 among them, and takes U11's G30 and G31 and U3's G32); a prefix of the suite's own (CG18), since receipts and history cite the ids as they are | 2026-11-25, decided under "one owner per id" (audit evaluators-9) |
| R20 (U9) | STDLIB §0, §2.4 and §4.9 (2026-10-19: raise is the one policy, kyohi's result wrapper is retired, there are no `_or` variants and a §8 rule refuses new ones) vs ABSENCE and HORIZON H1 (the operator's intent of 2026-10-24, Option and Result; kyohi's declared result union and `?` on umu's option, built 2026-11-12) | three channels, stated once in ABSENCE.md §0: an absence is a umu option (a lookup answers nil until ABSENCE's P3), a refusal a caller branches on is a kyohi result, a fault is a raise; nil is the unit and JSON null and nothing else; `umu::value_or` is the one default word, and the legacy `_or` words retire at P3, so callers are rewritten once. STDLIB's texts stay, each marked superseded | raise as the one policy (the code and the operator's intent went to Option and Result); rewriting the `_or` callers now (the corpus would be rewritten twice, before and after P3) | 2026-11-25, recorded under the operator's intent of 2026-10-24 (audit absence-2, absence-14) |
| R21 | new features vs the cohesion refactor ([COHESION.md](COHESION.md)): 276 confirmed findings, most of them two ways for one meaning, grew from parallel sessions that each added a local way with no step that merged the concepts | a feature freeze: until COHESION.md §8's exit criteria hold, main takes only the plan's units and the fixes their reviews ask for, a bug fix with its lock, a security fix, and release, ledger, regen and lock mechanics; every other change waits, and a change that is not a unit names its clause (fix, security or mechanics) in its first sentence (COHESION.md §7). After the freeze, a new meaning lands only through the concept merge (COHESION.md §10.2). Amended 2026-11-30, operator ("balance that"): the freeze holds blue-core, so the rows this page marks ❄️ wait; a row marked "no freeze" (a pure addition, a family repository or a product repository) proceeds beside the waves | building new surfaces beside the refactor, which regrows the drift faster than the waves remove it | 2026-11-25, operator; amended 2026-11-30, operator; lifted 2026-11-30, operator: feature tracks run beside the waves, and COHESION.md §8 still decides when cohesion is done |
| R22 | held for U10's D3 ruling (cohesion wave 1) | not ruled yet | ➖ | 2026-11-30, held |
| R23 | the gap register's ids G1 to G38 (2026-11-29) vs the ids `spec/gaps/gaps.b` already allocates and spec rows mark (G1, G3, G4, G8, G9, G11, G12, G16 to G24, G29 to G38), so one id named two gaps | one gap id, one meaning: the ledger of R19 allocates every G id. The register's rows take G39 to G76 in register order (the old id plus 38), each a ledger row whose `was(…)` names the register's id; a delivered row is a closed gap. A plan that needs a gap id takes the next free one from the ledger | keeping the register's ids and renaming the spec's (the runner, the marks and their receipts cite those); a prefix per series | 2026-11-30, cohesion wave 0b integration |
| R24 (U38) | the pre-push gates vs CI's: the land's local gates measured coverage in a checkout while `checks.test-beside` measures it in the nix sandbox, ran the distribution's shape ratchets only with BLUE_PREPUSH_FULL=1, and kept a hand copy of conformance's environment, so lands met reds in CI their own gates could not show (hon and ukai, a near-duplicate rise, 2026-11-30); and a check's tier was declared twice, by its row's stage and by nix/check-tiers.nix | one gate set: a gate is declared once and the land runs that declaration. The coverage gate is the lock's (`packages`, `coverage(file)`), and the land builds the sandbox checks it judges; a workspaceTests gate runs on the host with the runs and env its flake check declares (`mirrored`); a heavy gate runs on a land only when the paths it reads changed, and every gate stays reachable with BLUE_PREPUSH_FULL=1. A row's stage is its tier (`:post_merge`). A flake check no row declares is a row of nix/hand-gates.nix, which only shrinks | prepush building `.#checks.<system>.conformance` itself (the vendored workspace recompiles with no incremental cargo on every change); a second, local coverage measure kept beside the sandbox one; mechanising the old tier list (vm-run would have lost its pre-push gate) | 2026-11-30, cohesion U38, operator priority |
| R25 (U1) | one name, `def_hash`, for two identities: the memo, folding, fusion and `shift --defaults` key by the resolved tree (`hash_program`); the native tier, profiles, witnesses, receipts and test identities by the tree and its `@doc` (`hash_checked`) | two Rust types: `TreeHash` from `hash_program`, `DefHash` from `hash_checked` and `hash_program_documented`. Each caller names one, and a `TreeHash` passed where a `DefHash` is asked for does not compile. Each store keeps the key it has: the native tier and profiles stay on `DefHash` until a layout v2 moves them. Still open: the memo store and the check cache take `DefHash` buckets, and six sites fill them with tree-hash bytes (`DefHash(hash.0)`), so a store's key type does not yet name its identity | one type for both identities, where the compiler cannot see which one a caller holds | 2026-11-25, decided under the cohesion plan's unit U1 brief (audit pipeline-9; migration: none, so no stored key moves) |
| R26 (U15) | a waiver as a `# waive CODE: reason` comment, which a rule reads though blue holds that no rule reads a `#` comment, and three other waiver spellings (`waive(name, why, until)`, Bluefile `skip`, `quarantine`) vs a waiver in the tree | a waiver is the attribute `@waive CODE, "why"`, or `@waive CODE, "why", "YYYY-MM-DD"` with the last day it holds, directly above the top-level form it waives (above its `@doc`); it is a node of the documented tree (`blue_lang_syntax::doc::WAIVE_HEAD`), so it moves with its definition and every face reads it; `doc::strip` drops it, so it is out of `def_hash`: a waiver is a check-stage fact, never run-time meaning, and a waived definition keeps the identity of the unwaived one. An end day before today (UTC) is B0007 and stops waiving. The comment form is read for one window | the waiver inside `def_hash` (each waived definition would change identity, memo and receipts, for no change in behaviour); a `waive(...)` call (operator decision 3 rejected it) | 2026-11-30, decided under "a waiver is an @waive attribute" (COHESION §2) |
| R27 (U17) | B0028 and CANONICAL-FORMS row 59, `x.f(y)` read as `f(x, y)` and rewritten to it, vs `x.f` reading the field `f`: one dot had two meanings, chosen by whether `(` follows, so a function held in a field could not be called through the dot, and `blue run` wrote the other call into the file (`logger.info("hi")` became `info(logger, "hi")`; `t.count()` on a record answered the builtin `count`) | `x.f(y)` reads two ways, so the parser refuses it in every door (check, run, test, fmt, a session, a dependency compiled as written) as B0028, naming `f(x, y)` and `(x.f)(y)`, and no door writes a fix: only the author knows which was meant. `x \|> f(y)` keeps its machine fix, since it reads one way. After the refusal window, `x.f(y)` means `(x.f)(y)`: read the field, then call what it holds, so the dot has one meaning | `x.f(y)` refused forever; keeping the rewrite to `f(x, y)` | 2026-11-25, operator; built under the cohesion plan's unit U17 (audit surface-4, merged compose-12; migration: none, stored code holds no such call) |
| R28 (U5) | after a VM raise, the auto door's second run on the walker: its outcome replaces the VM's, or only the VM's own raise is accepted | the second run is a witness (FACTS.md §1, C1): every output word of the run and its processes writes through one sink that holds the walker to the bytes the VM already wrote; when the walker writes them, its outcome stands, so `blue run` ends as `--door walker` does; when it writes other bytes, the run ends with `door_divergence`, naming both outcomes | keeping the walker's value after the VM's bytes (exit 0, output lost, a receipt naming an error that was not there); refusing every walker outcome but the VM's raise (wider than the fault: it fails programs the reference runs) | 2026-11-25, U5 (audit evaluators-2) |
| R29 | Track L's deferral (L.CFG5 to L.CFG7, `deferred-until-revenue`) and the native position's rule ("a blueshift point, not a profile") vs the realtime pack | operator override for L.CFG5 to L.CFG7 only: they proceed as Track P's P4 and P1, the rest of Track L stays deferred. A profile bundles cost switches and may require a blueshift position, never replaces it. Every pack setting is a variant (cost, never results), so P1's gate is L.CFG3's equivalence; the arena (kitei R11, refused) returns only as an opt-in rule with a measured gain (R12) | a global speed mode (one semantics for all programs moves); un-deferring all of Track L | 2026-12-20, operator ("fully engage … a separate bluelang pack") |
| R30 | ownership written by the author (Blood's `mut` and `move` in each signature, [BLOOD.md](BLOOD.md)) vs ownership the compiler works out ([PURE-BLUE.md](PURE-BLUE.md) §4) | blue infers ownership and borrowing; no surface word for either exists in any zone. What an author would read from the words is reported instead (`blue explain --memory`), and a zone that needs a guarantee asks for the proof, never for annotations | ownership words in the language, and ownership words only in a strict zone | 2026-12-29, operator |
| R31 | [RATTLE.md](RATTLE.md) refuses Rattle's surface ("the row we refuse, not a model") vs Track G, which runs Rattle programs | both stand: blue's own surface takes nothing from it; its programs run as a guest, opt-in and off by default, in a package blue never loads | a Rattle form in blue | 2026-12-30, operator |
