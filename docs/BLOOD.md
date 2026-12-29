---
kind: explanation
summary: the blood absorption record — the first peer LANGUAGE; what it teaches lands as rows, its one global memory model lands as a blueshift position, and each row says where blue exceeds it
---

# Blood — a peer language, absorbed by row (2026-12-29)

Up: [ROADMAP.md](ROADMAP.md) · Across: [GOOSE.md](GOOSE.md) (a peer engine),
[RATTLE.md](RATTLE.md) (a peer verifier),
[OBLIGATION-ENGINES.md](OBLIGATION-ENGINES.md),
[PURE-BLUE.md](PURE-BLUE.md) §4 (inferred ownership),
[BLUE-SEAM.md](BLUE-SEAM.md) §7 (memory regimes)

```mermaid
flowchart LR
  B[Blood<br/>one global position] --> F[ideas about programs<br/>tests, models, effects, tasks]
  B --> K[ideas about machines<br/>ownership, prover, native code]
  F -->|frontend space| W[a word in a bidama]
  K -->|backend space| Z[a position on the blueshift,<br/>one per zone]
  W --> S[one blue program]
  Z --> S
```

[Blood](https://github.com/anomalyco/blood) is a general-purpose language from
Anomaly, the team behind OpenCode. Its compiler is written in Blood, it targets
native code and WebAssembly, and its licence is MIT. Read at `63957438`, by its
documents and its `verify` source. It was not run here.

## TL;DR

| | |
|---|---|
| The verdict | the first peer LANGUAGE: it has the whole stack, where goose was an engine and rattle a verifier |
| Why blue can absorb it | Blood holds one position for every program; blue declares a position per zone, so Blood's position is one of blue's |
| Built from it | `tesuto::shrink`, `tesuto::counterexample`, `tesuto/tansaku`, `gurafu::scc` |
| Where blue exceeds it | the explored machine is the shipped handler, not a second model |
| Where Blood leads | native speed over the whole language, and check time on very large trees |

## The two spaces

Goose's law ([GOOSE.md](GOOSE.md), "The two-spaces law") holds for a whole
language too. An idea about programs becomes a word. An idea about machines
becomes a position. Neither one forks the language.

| Blood fixes for every program | Blue's position | Who chooses |
|---|---|---|
| ownership written as `mut` and `move` in each signature | inferred ownership; a zone may demand it be proved | the compiler, then the zone |
| every value fully typed | `dynamic`, `annotated`, `checked`, `restricted` | each definition |
| one heap discipline with one owner | counted, arena or static | each zone |
| native code through LLVM | walker, VM, WASM, Cranelift, LLVM, eBPF | each placement |

### One definition in every space, shown

[`examples/two-spaces/lock.b`](../examples/two-spaces/lock.b) holds one
decision, Peterson's lock, with no type, no ownership word and no memory regime.

| Space | What it does with the same definition | Result |
|---|---|---|
| frontend | explores it: one holder, no deadlock, whoever asks is served | ✅ proved over every state |
| walker, VM | runs it on the counted heap | ✅ 40 of 40 answers |
| heapless | compiles it with no heap at all | ✅ the same 40, answered by native code |
| Cranelift | compiles it for the machine | ✅ the same 40, answered by native code |
| LLVM | compiles it for the machine, optimized | ✅ the same 40, answered by native code (run 2026-12-29; the nix check has no LLVM library, so there this test says it is skipped) |
| kernel | compiles it to BPF, on the pure machine | ✅ the same 40 |

The 40 are every question the lock is ever asked, listed by exploring it. So the
doors are compared over all of them and not over a sample: the frontend space
makes the backend comparison complete. A language with one memory model has
nothing to compare. `proof.b` reads each native door's receipt, because a door
that hands its calls to the walker agrees with it and proves nothing.

Writing it found two forms that cost a function the heapless zone, where the
walker then answers and only the receipt says so: `!=`, and a named constant
(BD.7). `!=` is now in the zone.

## The law: what Blood makes the author write, blue works out

A word in a signature is a fact the author keeps true by hand. Where the
program already holds that fact, blue reads it, reports it, and asks for nothing
(operator, 2026-12-29; ROADMAP R30 is the case of ownership).

| The author writes in Blood | Blue works it out from | Where it shows | State |
|---|---|---|---|
| `mut`, `move`, `.clone()` | the last use of each name | `blue explain --memory` | ⏳ first slices |
| `needs { Clock }` | the words a definition reaches | `blue query '(reaches clock)'` | ✅ |
| `@derive(Json, Eq, Show)` | the value, which is data | `json_stringify`, `==`, `to_s` | ✅ |
| a `Model` beside the code, and `conform` to tie them | the handler itself | `tansaku::explore` | ✅ |
| a type on every parameter | nothing: a type is asked for where a zone needs it | `blue shift` | ✅ |
| `fails { E }` | the kinds a definition and its callees raise | `blue explain --raises FILE`: its own, its callees' and its bidamas', less what a `rescue` takes; what it could not read is said | ✅ BD.6 |

The cost of working it out is that the fact is not on the page. So each row
names where it shows, and a row with no such place is not finished.

## The refactor it paid for

One new word, `gurafu::reach`, and the planned `gurafu::scc` replaced walks that
bidamas had each written by hand.

| Where | Before | After | Proof |
|---|---|---|---|
| `mokuroku::finds_cycle` | its own peel, adjacency and walk | `scc` | 2,000 random graphs, 0 differences; 133 tests |
| `toriyose/danpen::reachable` | its own walk with a seen list | `reach` | 240 tests |
| `gen/split.b` `closure` | a rescan until nothing grew | `reach` | 42 tests |

`kuzushi` and `hashiru` keep theirs: they compile blue, and each dependency they
take is one more thing that compiler must compile. `raifusaikuru::reach` keeps
its own, since it stops after n rounds, which is another meaning.

## The map

✅ built · ⏳ in progress · ❌ not built

| Blood has | Blue has | State | Where blue exceeds, or only matches |
|---|---|---|---|
| tests skipped when nothing they reach changed | tests kept by `def_hash` ([TESTING.md](TESTING.md)) | ✅ | matches |
| a service replaced in a test | `virtualize` ([SAFETY.md](SAFETY.md)) | ✅ | exceeds: the lock records the provider, and no signature changes |
| a dependency that gets no access until the root grants its chain | the ceiling lattice ([SAFETY.md](SAFETY.md)), which names the chain it refuses | ✅ | matches |
| a failing input shrunk | `tesuto::shrink` | ✅ | exceeds: any value shrinks as data, so a hand-written value does too. It trails in one way: Blood shrinks the generator's draws, so a small value is always one the generator could make; blue needs `valid` for that |
| a model checker for safety, deadlock and liveness | `tesuto/tansaku` | ✅ | exceeds: `step` has a server's handler shape, so the shipped handler is explored, and a machine that claims nothing is `:unknown` |
| `conform` and `refine`, which hold real code to its model | not needed when the handler is the model | ➖ | exceeds, for a pure handler |
| linearizability of a recorded history | `tesuto/tansaku::linearizable` | ✅ | exceeds in form: the search for an order is itself an `explore`, so the seen states are the memo and no second engine exists. `linearizable_by` orders each key alone, as Blood does: 12 overlapping writes over 4 keys take 53 states, not 28,561 |
| symmetry folding in the explorer | none | ➖ not built | a fold is safe only if every state and its mirror take the same steps, and checking that on each member of an orbit is the exact walk again; a fold taken on trust can hide a violation. `linearizable_by` splits by key instead, and that split is sound: 28,561 states became 53 |
| `@budget` on allocations, per function | steps, depth and bytes per project or run; `blue bounds --budget NAME=BYTES` per definition | ✅ | held on a real run, by name; no word in the source |
| a prover that removes proved guards, with no `assume` and no SMT | RG.1, RG.2: `zenbu/cli/prover.b` pays goals; nothing is removed from the code | ✅ proves, ➖ removes nothing | measured 2026-12-29 on plo: `bluec` with every overflow check taken out runs fib(38) in 2.8 % and the loop in 1.2 % fewer instructions, and in no less time, so a proof buys certainty here and not speed |
| `needs {}` in each signature | the capabilities each definition reaches, worked out (`blue query '(reaches clock)'`); a declared row to hold it to is RG.16 | ✅ | exceeds: nobody writes the row, and a refusal names the word that reaches the host |
| `scope`, `race`, `all`, `with_timeout` | [ASYNC.md](ASYNC.md) A2, unit L.AS2 | ❌ | |
| virtual time for tasks in a test | the virtual clock ([ASYNC.md](ASYNC.md)) | ✅ | matches |
| ownership checked with no lifetime syntax | inferred ownership, first slices built ([PURE-BLUE.md](PURE-BLUE.md) §4) | ⏳ | exceeds: no `mut`, no `move`, no `clone` |
| a value that must be consumed once | RG.8, seam linearity | ❌ | |
| a body edit that rechecks one file | interface cutoff ([COMPILATION.md](COMPILATION.md) §2) | ❌ | |
| benchmark rows that say `inconclusive` or `NOISY` | `suugaku/toukei::run_verdict` | ✅ | exceeds: it answers `:same` too, with the interval, and its false-win rate is measured |

## The receipt: the handler that ships is the one explored

Two bidamas that ship were explored with `tansaku`, with no change to the code
explored (2026-12-29). Each walk is now a test beside its machine, and each went
red when the machine was broken on purpose.

| Machine | Claim | Walk | Verdict |
|---|---|---|---|
| HTTP/2 stream states, `eigyou/tajuu::step`, two peers | a peer that sends only what `step` allows never causes a fault | 453 states, 1,486 edges, 128 ms | ✅ proved, for at most 2 frames in flight each way |
| a sliding-window rate limiter, in a service package built with blue | never three admitted in one window of two | 1,145 states, 1,734 edges, 112 ms | ✅ proved, for 8 ticks of one key |
| the HTTP/2 machine with `:closed_after_reset` made `:closed` | the first claim | 132 states, 12 ms | ❌ refuted in 5 steps |

The refutation is the race the state exists for: one peer resets the stream
while a frame of the other is still in flight. A proof here covers the machine
explored, bounds included. It does not cover the socket code around it.

## What is refused

| Blood's choice | Why blue does not take it |
|---|---|
| ownership words in everyday code | the compiler works them out, and `blue explain --memory` reports what it found; a zone that needs a guarantee asks for the proof (ROADMAP R30) |
| old paths deleted with no bridge | behaviour is configured off, and a retired word ships its fixer |
| contracts that only trap at run time | blue names that tier `guarded` and counts it as debt |
| its toolchain as a dependency | absorption is by row, never wholesale |

## What Blood does better today

- **Native speed.** Every Blood program is native code. Blue's native backends
  take the definitions its IR can lower, and the rest runs on the VM or the walker.
- **Scale of check.** Blood reports about 0.2 s to check a one-line change in
  3.6 million lines. Blue has no measurement at that size.
- **Breadth in one place.** Blood ships a native UI, a SQLite and a TLS stack of
  its own. Its security page calls the TLS and the cryptography unaudited.

## Honesty note

Blood is pre-alpha. Its security page says its ownership checker still accepts
some unsafe programs. Its benchmark page marks 1 of 6 measured suites
`qualified`, on a shared machine. Treat each of its numbers as its own claim.
Blue is MIT too: a good idea that travels the other way is a good result.

## The open rows

| Unit | Work | Done when |
|---|---|---|
| BD.1 | `shrink`, `counterexample`, `tansaku`, `scc` and `reach` on main and in the distribution | a blue release answers `blue arika word explore` |
| BD.2 | the machines that ship explored beside their own tests | ✅ done: `tajuu` and the limiter each hold a `prove` test that a planted mutation turns red |
| BD.3 | ➖ symmetry folding is not built (above); `linearizable` and `linearizable_by` are | reopened when a machine needs it and its symmetry can be read from the code, so that no walk has to check it |
| BD.4 | an allocation budget per definition | `blue bounds FILE --budget NAME=BYTES` holds the mean bytes one call allocates, its callees included; one over is refused by name and its siblings run; one that never ran is refused too; the count is the same on every run |
| BD.5 | a benchmark verdict that can say it cannot tell | `suugaku/toukei::run_verdict` answers `:faster`, `:slower`, `:same` or `:unknown` with the reason; measured over 1,000 A/A comparisons a side: 0.2 % (6 runs each) and 0.5 % (10 runs each) false wins at a doubt of 1 % |
| BD.6 | the error kinds a definition can raise, its callees' included, worked out | ✅ `blue explain --raises FILE --kind timeout` names every definition that can (a verb over a blue program, not a clause of the Rust query engine); no kind missed over 10,000 generated definitions |
| BD.7 | a named constant inside the heapless zone; a function that stayed out is told why | `lock.b` written with constants is answered by heapless code; a constant bound twice, set by `set!`, computed, or read before it is bound stays a read of the global; `--door-receipt` lists each function outside under `outside`, with its reasons |

The prover, a declared effect row, tasks, linearity and interface cutoff keep
the units they already have (RG.1, RG.2, RG.16, L.AS2, RG.8). RG.38 takes `tansaku` as its
bounded engine, over a node's schedules.
