---
kind: explanation
summary: Track P, blue at frame speed for a program that declares it, with its units, gates and rulings
---

# REALTIME-PACK — blue at frame speed, chosen per program

```mermaid
flowchart LR
  P[program] -->|declares| PR["profile(:realtime)<br/>P1"]
  PR -->|switches| K[kitei rules<br/>memo off · native on · fold · fuse · index]
  PR -->|position| S[blueshift: restricted]
  S --> N["native tier<br/>Float lists, maps, lambdas<br/>P3"]
  S --> V["VM: calls through a value<br/>P2"]
  N --> A["unboxed Float arrays<br/>P4"]
  N --> D["native by declaration<br/>P5"]
  D --> H["blue dev: rebuild a def_hash,<br/>swap it live · P6"]
  B["the cab bench · P0"] -.measures every unit.-> N & V & A & D & H
```

**At stake.** cabine, the operator's cab, is the forcing function for AAA
software (cabine `CLAUDE.md`). On 2026-12-20 its mesh upload took 24.9 s:
305,181,912 steps, 66.5 GB allocated, on the walker (the VM refused a call
through a value). With the memo planner on it ran past 200 s, so the window
froze. A frame is 16 ms. Blue serves every other program as it is; this pack
makes the real-time shape fast **when a program declares it**, and never
changes what any program answers.

| Row | Today (measured 2026-12-20) | Pack target |
|---|---|---|
| the cab's upload, 33,852 triangles | 24.9 s, walker | ≤ 0.5 s |
| a per-frame step (walk, door pose) | interpreted | ≤ 2 ms |
| an edit to a hot definition | restart the program | reloaded in place, state kept |

## Units

Each unit lands with its receipt on the cab bench (P0) and its locks. A unit
that does not move a bench row does not ship (ROADMAP R12).

| Unit | Work | Gate | Builds on |
|---|---|---|---|
| P0 | **the cab bench**: cabine's workloads (artifact read, tessellation, mesh normals, the upload encode) as `bench/realtime/` rows with ms, steps and allocated bytes; a ratchet file | a rise in any row is red | — |
| P1 | **run profiles**: `profile(:realtime)` in a Bluefile names a bundle of kitei switches and a blueshift position; an explicit setting wins (FACTS C8); `blue shift --profile` shows each value and its source. Seeds L.CFG6 and L.CFG7 | the realtime profile passes conformance (L.CFG3's equivalence) | kitei `:opt_in` (shipped 2026-12-20) |
| P2 | **the VM takes calls through a value**: close G18 (a closure is a foreign value on the VM) and the door's `CallThroughValue` refusal, so closure-heavy code leaves the walker | the cab's door is `vm`; conformance three-way | PERFORMANCE 3.3 |
| P3 | **Float data in the native tier**: `List(Float)`, `Map(Str, Float)`, a lambda answering a Float, Float `mod` and `floor` (FACTS W1's refusals) | a P0 tessellation row runs native | FACTS W1 |
| P4 | **unboxed Float arrays**: a typed vector value (contiguous f64, struct-of-arrays for points) with bulk `map`, `zip`, `reduce`, `dot`, `cross` in Rust; boxed lists convert at the seam. Seeds L.CFG5 | P0 normals row ≥ 20× | P3 |
| P5 | **native by declaration**: `native(...)` in a Bluefile compiles a program's named definitions ahead of time, no 0.2 ms warm-up (PERFORMANCE ledger 881) | first run answers natively | P3 |
| P6 | **`blue dev`, hot reload**: a saved edit rebuilds only the `def_hash`es it changed and swaps them into the running process; state lives in the program's one central structure, so it survives (closes G53) | an edit to the cab's door swing shows in under 1 s, the window open | P5 |
| P7 | **frame arenas**: a per-frame allocation region freed in O(1), as an `:opt_in` rule (kitei PERFORMANCE R11 stays refused as a default) | P0 allocated-bytes row falls; ROADMAP R12 receipt | P1 |

## Rulings this track takes (ROADMAP R29)

- **Track L's deferral vs this pack.** Operator override, 2026-12-20: L.CFG5,
  L.CFG6 and L.CFG7 proceed inside this track as P4 and P1. The rest of Track L
  stays deferred, its text unchanged.
- **"The native position is a blueshift point, not a profile."**
  Both stand: a profile bundles cost switches and may require a position; it
  never stands in for one. The compiled posture is still the program's
  declared position (`restricted`).
- **One semantics.** Every pack setting is a variant: it changes cost, never
  results (COMPILATION §4 rule 3, L.CFG3). P1's gate is that equivalence.
- **PERFORMANCE R11, the refused arena.** P7 ships only as an opt-in rule with a measured
  gain on P0 (ROADMAP R12); the default does not move.

Up: [ROADMAP.md](ROADMAP.md) Track P · Across: [PERFORMANCE.md](PERFORMANCE.md),
[FACTS.md](FACTS.md) W1, [COMPILATION.md](COMPILATION.md) §4,
[BACKENDS-PLAN.md](BACKENDS-PLAN.md) · Consumer: cabine `docs/REALISM-GAPS.md`.
