---
kind: explanation
summary: one obligation shape across blue — a site owes a claim, an engine pays it with evidence, a small kernel re-checks it, trust is counted; the engines are rows, the default is a blueshift position, and the families reach past programs and values to resources, effects, flow, time, supply and delivery
---

# Obligation engines — many provers, one kernel, chosen by blueshift (2026-12-22)

Up: [RATTLE.md](RATTLE.md) § Rigor by default · Across:
[OBLIGATION-GRAPH.md](OBLIGATION-GRAPH.md) (the check stage's obligations),
[COMPILATION.md](COMPILATION.md) §4 (the blueshift dial),
[BLUE-SEAM.md](BLUE-SEAM.md) §7.5 (what blueshift configures),
[REALTIME-PACK.md](REALTIME-PACK.md) (proved goals drop guards).

```mermaid
flowchart LR
  S[site: def, op, call, seam, dep, test, doc, unit] --> O[obligation<br/>kind · claim · owner]
  O --> E1[engine 1]
  O --> E2[engine 2]
  O --> En[engine n]
  E1 & E2 & En --> C[certificate]
  C --> K[small kernel re-checks]
  K -->|accepts| P[✅ paid, tier named]
  K -->|no engine paid| D{on the debt list?}
  D -->|yes| DEBT[⚠️ counted, only shrinks]
  D -->|no| R[❌ the owner refused by name, siblings run]
```

## TL;DR

| | |
|---|---|
| The concept | every place a program can be wrong is a named obligation; evidence pays it; a small kernel re-checks the evidence; what we trust is counted |
| Today | two engines of one idea: the check stage pays **program** obligations with tests (on); the IR lifts **value** goals that nothing pays (off) |
| The move | one record, many engines, one kernel: an engine is untrusted, so adding one adds speed, never trust |
| The default | strict with a debt ratchet; the in-process deciders on; heavy engines a blueshift choice |
| The reach | 14 families, from values to delivery |

## 1. The law of engines: untrusted authors, one checker

An engine is an **author** of evidence, never a judge. Each engine emits a
certificate; one small kernel (`verify.rs`, BLUE-SEAM §9, its trusted
lines counted) re-checks it. This is the de Bruijn criterion, and it is
why the number of engines is free: engine n+1 adds reach and speed and
adds zero lines to what we trust.

An engine that cannot emit a checkable certificate is still allowed, at a
lower **tier**, and its name enters the axiom ledger (RG.6) on every goal
it pays. The tier is part of the evidence, never hidden.

| Tier | Paid by | Trust added |
|---|---|---|
| `checked` | a certificate the kernel re-checks | 0 |
| `engine` | an engine's verdict with no certificate (an SMT `unsat` with no proof) | the engine, named, counted |
| `bounded` | a bounded search found no counterexample within its bound | the bound, stated |
| `tested` | tests that can say no (a kill record, RG.12), a parity run, a property run | the sample, stated |
| `guarded` | the runtime check that raises, which blue has always had | none: it is the debt, made visible |

A posture names the **floor**: the lowest tier that pays a goal. Strict's
floor is `checked` for value goals; program obligations keep their test
evidence as today.

## 2. The engines (how many we can have)

Every row is one entry of an `engines!` table: name, the goal kinds it
takes, certificate form, cost class, determinism, licence, tier. A row is
`enabled` or off, never deleted.

| Engine | Takes | Certificate | Cost | Licence | Tier | Default |
|---|---|---|---|---|---|---|
| fold | constants | the folded value | µs | ours | checked | ✅ on |
| interval | ranges, bounds, widths | the interval chain | µs–ms | ours | checked | ✅ on |
| omega | linear integer arithmetic (Presburger) | the elimination trace | ms | ours | checked | ✅ on |
| congruence | equalities over terms | the union-find trail | µs | ours | checked | ✅ on |
| types | facts the check stage holds | the fact's row | µs | ours | checked | ✅ on |
| egraph | rewrites, equal answers | egg's explanation | ms | egg, MIT (fleet body: mathscape-compress) | checked | ✅ on |
| sat | bit-precise overflow at the declared width, finite domains | LRAT, checked by a blue LRAT checker | ms–s | CaDiCaL, MIT | checked | ⚙️ shift |
| smt | mixed theories (arrays, bit-vectors, reals) | cvc5 Alethe, checked by carcara (Apache); z3 with none | s | cvc5 BSD, z3 MIT | checked (cvc5) or engine (z3) | ⚙️ shift |
| bounded | loops and state to a depth | a counterexample, or none to depth k | s–min | Kani (fleet body: tameshi), MIT/Apache | bounded | ⚙️ shift |
| assistant | goals that need a human-grade proof | a Lean 4 term, checked by Lean's kernel | min | Lean, Apache | checked | ⚙️ shift |
| author | holes: proofs, contracts, invariants, measures | whatever the kernel takes | money | the model socket | checked (the kernel judges) | ⚙️ shift |
| tests | program obligations | kill records (RG.12) | s | ours | tested | ✅ on |
| parity | a tier or profile gives the walker's answer (RG.13) | the row hashes | s | ours | tested | ✅ on |
| guard | anything left | the runtime raise | per call | ours | guarded | ✅ on (debt) |

**Refused:** GPL engines linked into blue (yices, E, the GPL SAT solvers)
— an outside process only, like Blender in cabine. rattle's AnTT stays a
frozen body (RATTLE.md § refusal rows).

## 3. The best default for us — and why

| Choice | Default | Why |
|---|---|---|
| posture | **strict**, with the debt list (RG.0f) | rigor on now without turning the fleet red: old goals are counted, new goals must be paid |
| engines | fold, interval, omega, congruence, types, egraph, tests, parity, guard | in-process, pure Rust or blue, deterministic, µs–ms, nix-hermetic, certificate-checked: they cost the frame loop nothing |
| fuel | counted in **steps**, never wall time | the same program gets the same verdict on a loaded Mac and on rio (the identity test) |
| floor | `checked` for value goals | an `engine` or `bounded` tier is a choice a zone makes out loud |
| order | cheapest first, stop at the first paid | most goals fall to fold and interval |
| cache | by goal hash | a goal proved once is never proved again (COMPILATION.md §3) |
| guard elision | **on** when a goal is `checked` | a proved bound needs no runtime check: rigor pays for speed (realtime track) |
| heavy engines | off, one shift row away | SAT, SMT, bounded, assistant, author: real cost, chosen per zone |

The default is not a compromise between rigor and speed. A proved goal
removes its guard, so strict plus elision makes the cab faster.

## 4. Blueshift carries it: the proof axis

Proof joins the axes a zone already declares (memory regime, arena, loan
policy, fuel; BLUE-SEAM §7.5). One declared source, rendered per
placement, recorded in the profile bidama (RT.12) beside the tier choice.

```
shift("frame-loop", proof: {
  posture: :strict,
  engines: [:fold, :interval, :omega, :congruence, :types, :egraph, :sat],
  fuel: 50_000,
  floor: :checked,
  elide_guards: true
})
shift("import", proof: {posture: :strict, engines: [:default, :smt], floor: :engine})
shift("prototype", proof: {posture: :audit}, why: "spike, two days")
```

Nearest wins: def `@proof`, then file, then zone, then project, then the
implicit default. A weaker position than its surroundings carries a why.

## 5. The families — where else obligations harden our expectations

Today blue has two families on one idea. These are the others, each a
kind of the one record, each paid by engines from §2.

| # | Family | The site owes | Paid by | Hardens | Ledger |
|---|---|---|---|---|---|
| 1 | program | tests reach it, branches, raises | tests (kill records) | ✅ on today | RG.12 |
| 2 | value | no overflow, in bounds, no nil, key present | deciders, sat, smt | arithmetic and access | RG.1, RG.2 |
| 3 | call | the callee's requires | contracts, deciders | interfaces | RG.3 |
| 4 | termination and panics | a measure; no raise reachable | ladder, deciders | loops, frame loops | RG.4 |
| 5 | resource | a handle used once; a loan outlives no grantor | linearity, regions | leaks, use-after-free at seams | RG.8, BLUE-SEAM §7 |
| 6 | effect | a declared capability for every io, net, clock | the capability table | hidden side effects | RG.16 |
| 7 | flow | a secret or a private value never reaches a log, an outbound request or a public doc | taint over the IR | the no-personal-data rule, sops values | RG.17 |
| 8 | time | a frame-loop def stays under its step budget | bench rows, the bounded engine | 60 fps (realtime) | RG.18 |
| 9 | determinism | same input, same output and bytes | identity runs, hashes | reproducible builds and verdicts | RG.19 |
| 10 | supply | a needs range the lock satisfies; a licence the consumer may link | the lock; a licence table | pin drift; no GPL linked | RG.11, RG.20 |
| 11 | tier | a faster tier gives the walker's answer | parity | realtime without wrong answers | RG.13 |
| 12 | accuracy | an error under its tolerance | measured runs (RMSE, FLIP) | photoreal, physics | RG.21 |
| 13 | artifact | generated files fresh; every doc figure sourced | regen checks; claims | stale docs, invented numbers | RG.15 |
| 14 | delivery | done means commits on origin and checks green | git, the land | "done" that is not done | RG.14 |

Each family is a row of the kinds table with an `enabled` field, so a
family is configured off, never deleted, and the tally prints per family.

## 6. Rungs

Order: RG.0 (the wire) → RG.0f (on by default) → RG.10 (one record) →
RG.22 (the engine table and the kernel's certificate forms) → RG.23
(blueshift's proof axis) → engines and families as rows. Each is one
ledger unit in track `rigor`, theory `roadmap/ledger/ledger.b`.
