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
| The default | as much on as the project can bear, read from what its Bluefile says it is (§3b); strict with a debt ratchet |
| The reach | 21 families, from values to delivery and compliance |
| Forward | agents declare owed tests ahead (`owes:`); the first green run binds them; done waits for them |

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

### 3b. As much on as possible, read from what the software is (operator, 2026-12-22)

Every family and every engine whose cost the project can bear is on.
The Bluefile already says what kind of software it is; each word it
holds raises obligations and engines, and the author declares nothing
new. A declaration only ever adds rigor; turning one off is a
`proof(…)`/`shift` row with a why.

| The Bluefile holds | It is | On by default, beyond the base |
|---|---|---|
| `target(:bpf)` | a kernel program | `total`, `never_panics`, bounded loops, no heap; sat at the declared widths; floor `checked` (the kernel verifier refuses the rest anyway) |
| `target(:wasm)` | a sandboxed component | determinism; effects only through declared imports |
| `tier(:core)`, `tier(:foundation)` | a base library | pure (no effect), `total` and `never_panics` on exported words, API and layering |
| `package`/`packages`, `registry` | a published library | API compatibility against the last tag, every public word's contract, sourced doc figures |
| `app` | a program | effect rows exact, termination of `main`'s loops by `bounds` |
| `service` | a running service | effect, flow (secrets to sinks), service contracts per consumer, SLOs, concurrency over `schedulers` |
| `frontend` | a view | protocol (its GraphQL surface), accuracy against its oracle, a frame time budget |
| `image`, `workload` | a deployed artifact | supply (licence, provenance), reproducible bytes |
| `generate` | a generator | determinism, freshness |
| `receipt` | a regulated project | the compliance trace |
| `query` | data access | protocol and flow over the data |
| `bounds`, `schedulers`, `allow`/`floors` | declared limits | their numbers become the time, concurrency and effect obligations |
| a `shift` zone with a frame loop | realtime code | time budgets, sat, guard elision |

Beyond the Bluefile, blue reads the context it already has: types and
builtin signatures (facts), `@doc` examples (`#=>` lines are proved
facts, not only tests), settei models (bounds, secrets), the test
corpus (kill records), the git history the obligation graph mines, and
the parity oracles. The heavy engines (sat, bounded) turn on by kind
where the table says so, each with fuel counted in steps; smt, the
assistant and the model author stay one `shift` row away, because their
cost is not bounded by the program.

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
| 15 | protocol | messages on a channel in their declared order | `eigyou/tajuu::allowed_send`/`allowed_recv` as facts; session types | wrong-order sends | RG.35 |
| 16 | concurrency | no deadlock; invariants hold on every schedule | seeded schedules (`schedulers`, the virtual clock) into the bounded engine | races, deadlocks | RG.38 |
| 17 | config | every knob read is modelled, typed, bounded; a deprecated knob owes its removal | settei; `structure/core-model` | hidden constants, dead flags | RG.36 |
| 18 | API | no removed or narrowed public word without a major bump or a `legacy_names` row | a surface diff against the last tag | silent breaks for consumers | RG.33 |
| 19 | layering | a core bidama uses only core bidamas; every package declares its tier | the lock, `tier` | architecture drift | RG.34 |
| 20 | service | each `service(access)` passes a contract test per consumer | tests, promessa receipts | provider breaks consumer | RG.39 |
| 21 | compliance | every control a test names (`satisfies:`) has a passing receipt | `receipt` | unproved controls | RG.37 |

Each family is a row of the kinds table with an `enabled` field, so a
family is configured off, never deleted, and the tally prints per family.
The full level map with outside mechanisms and file:line receipts is the
research record of 2026-12-22 (§6 cites it).

## 6. Strict by default from what blue already knows

The author writes nothing new. Each source below already exists, and each
becomes an obligation's claim or an engine's fact (research 2026-12-22;
measured rows cite a file).

| Blue already holds | It becomes |
|---|---|
| builtin signatures, check-stage types | implicit `requires` for every call; facts for the value engines |
| settei knob `bounds` | interval facts on every read of that knob |
| settei knob `secret` | a flow source; the net, process and log capabilities are the sinks |
| the capability lattice (`capabilities.rs`) | each def's effect row; an undeclared reach refuses |
| `bounds(steps:)` | the termination fallback at the `guarded` tier, counted |
| `tier` in the Bluefile | the layering rule |
| the last tag's word set and shapes | the API baseline |
| `verify(:contents)` | determinism by default |
| `schedulers`, seeds, the virtual clock | the bounded engine's schedules |
| `allowed_send`/`allowed_recv` tables | protocol facts |
| test `satisfies:` | compliance obligations |
| each bidama's LICENSE | licence obligations in the lock |

## 7. Forward obligations — agents plan, later agents honour

An agent that plans work declares what will be owed **before** the code
exists. Nothing new is minted: `owes:` is a test field and *owed* is a
state of the existing `Obligation` record.

```mermaid
flowchart LR
  P[planning agent] -->|test stub, owes: UNIT| O[owed]
  O -->|first green run on a land,<br/>with a kill record| H[held: an ordinary test]
  H -->|a later change turns it red| X[❌ refused at every door]
  O -->|done UNIT while owed| Y[❌ done refused]
  O -->|owes: names no ledger unit| Z[❌ refused by name]
```

1. **Declare.** The ledger unit's four tests are references
   (`gen/x.b::empty list`), not prose. In code the agent writes each as a
   stub: `test "empty list", {owes: "RG.0f"}` with a hole body.
2. **Count.** `blue census` keeps an exact `owed` count per unit, so
   removing or renaming a stub is a reviewed change, never a quiet one.
3. **Pending, then binding.** An owed stub reports `owed`, not red (the
   pending-pact rule). Its first green run on a land with a kill record
   pays it; from then on it is an ordinary test and every later change must
   keep it green.
4. **Done is blocked.** `roadmap done ID` refuses while a stub owned by ID
   is owed, while a referenced test has no kill record, or while a
   `REPO@SHA` is not on origin's main. A done unit with owed stubs turns
   `roadmap check` red.
5. **Trust stays counted.** An owed goal pays at the `guarded` tier, like
   Dafny's `assume`: shown, never silent.

| Step | State (RG.31) | Where |
|---|---|---|
| `owes:` test key, unit-shaped string | ✅ built | parser, `test_form::owed`, spec rows `testing.declaration.owes.*` |
| stub reports owed, paid runs as any test | ✅ built | `blue-lang-test` `Report::owed`, `blue test` tally `N owed` |
| B0088 does not refuse a stub | ✅ built | `points::strength`, spec row `testing.B0088.an_owed_stub_is_counted_not_refused` |
| exact count per unit | ✅ built | `blue census` → `zenbu/cli/owed.b` against `owed.baseline` |
| unknown unit refused by name | ✅ built | the ledger at `BLUE_LEDGER`; unset, the baseline's rows |
| pay only on a land with a kill record | ❌ waits on RG.12 | today a stub is paid when its body is written |
| `roadmap done` blocked while owed | ❌ theory's door | not in blue |

## 8. Rungs

Order: RG.0 (the wire) → RG.0f (on by default) → RG.31 (owed tests) → RG.10 (one record) →
RG.22 (the engine table and the kernel's certificate forms) → RG.23
(blueshift's proof axis) → engines and families as rows. Each is one
ledger unit in track `rigor`, theory `roadmap/ledger/ledger.b`.

## 9. What Anneal teaches us (read 2026-12-30, commit `67c96c4`)

[Anneal](https://github.com/google/anneal) is Google's verifier for Rust, with the
proofs in Lean 4. It has our law of §1: the author of a proof is trusted with
nothing. It is ahead of us in what comes after that law. It makes no claim about
speed or about the cost of a model.

```mermaid
flowchart LR
  A[author<br/>person or model] -->|contract| P[a person reads this]
  A -->|body, proof| K[checkers]
  K -->|accepts| R[receipt: what it rests on]
  R --> P
  X[attacker] -->|wrong defs, bad proofs| K
  K -->|a wrong yes| L[soundness ledger]
```

What blue proves today (read in main at `167b61e7`): with `@proof :strict`, that a def
cannot fail on division, bounds, absence or overflow. It is off unless a def, file
or project asks (`IMPLICIT` in `zenbu/cli/rigor.b`). There are no contracts, so blue
does not yet prove that an answer is the right one: tests carry that.

| Anneal has | Blue | Unit |
|---|---|---|
| specs a proof is held to | ❌ not built | RG.3 |
| a list of all that is trusted without proof | ❌ not built | RG.6 |
| holes and goals a model can work from | ❌ not built | RG.5, RG.28 |
| an optimized body proved equal to a simple one | ❌ was not planned | RG.46 |
| a bounded list of what a person must read | ❌ was not planned | RG.47 |
| a weaker spec needs the person's word | ❌ was not planned | RG.48 |
| a spec checked for empty, echo and unused parts before the proof | ❌ was not planned | RG.49 |
| attacks on the verifier as a standing check | ⏳ `gen/attacks.b` draws whole blue defs, asks the prover, and runs each at the edges; each guard of the prover is also removed in turn (`bidamas/heni/mutations/zenbu/cli/prover.json`). The slot for a contract waits for RG.3 | RG.50 |
| its model of the language held to other implementations | ✅ each of the 18 operations the prover reads stands in a drawn program that is run, over Ints, floats, lists, texts, maps and nil, and a new one that does not is red (`bidamas/zenbu/cli/prover.b`) | RG.51 |
| proofs replayed by a second kernel | ❌ was not planned | RG.52 |
| watched cases, so that "cannot read this" never hides a fault | ✅ `gen/watched.b`: each claim of the IR keeps one case that must be proved, one a run breaks, and one the prover must say it cannot read; a claim without its three is red | RG.53 |
| a hole closed the same day, its cause fixed later | ❌ was not planned | RG.54 |
| a proof bound to the configuration it was made for | ❌ was not planned | RG.55 |
| a fresh reader who audits what the proof leaves out | ❌ was not planned | RG.56 |
| a budget for proving, and a floor under what is proved | ❌ was not planned | RG.57 |

The first day of RG.51 found three goals the prover paid and a run broke. The 1,200
drawn goals had used small Ints only. After the fix, 28,800 new goals gave 10,118 proofs
and no wrong one (2026-12-30). The same day, 1,500 drawn goals about lists found three
more, all from values that are not lists. Each is a row of [SOUNDNESS.md](SOUNDNESS.md).

On 2026-12-31 the prover was attacked with 2,200 drawn defs (`ATTACKS=200 SEED=8 blue
gen/attacks.b`). Four were proved and failed, all from one cause outside the prover: the
lowering let `else` read a name that `if` had bound again. The prover now reads no function
whose values are used where they were not made, and the lowering is fixed.

| What the prover believed | What blue does | Now |
|---|---|---|
| a comparison is exact | an Int and a float compare as floats, so 2^53 + 1 is at most 2^53 | such a test proves nothing unless one side is a whole number of 2^53 or less |
| `n: Int` makes `n` an Int | nothing holds a caller to it when the program runs | only a value the program made or tested with `integer?` is one; RG.3 gives the declared type back as the caller's debt |
| two unequal numbers lie one above the other | a NaN is unequal to itself and lies nowhere | the split is taken for Ints, and for a goal that the same value is not zero |
| what is not `empty?` has a length above 0 | the empty string is not `empty?`, and its length is 0 | holds for a value known to be a list |
| `cons(1, x)` is one longer than `x` | `cons(1, "ab")` holds 2 items | holds when `x` is known to be a list; it is never empty |
| (kept out) what is not `[]` holds an item | nil is not `[]`, and `first` of nil raises | `list?(x)` first, or test with `empty?(x)` |

RG.46 is the one that makes code faster. A model may try any body, and the proof
decides which one stays. Taking guards out does not do it: with every overflow
check removed, `bluec` runs fib(38) in 2.8 % fewer instructions and in no less time
([BLOOD.md](BLOOD.md)).

| Not taken | Why |
|---|---|
| Lean as the daily checker | proofs cost minutes and gigabytes; it stays one engine, off by default (RG.30) |
| a sandbox around proof code | our certificates are data that a checker adds up, so no proof runs as a program |
| a search for contracts that are too weak, used as a defence | an attacker passes it; RG.49 helps an honest writer, and RG.48 asks a person |

## 10. The default way: proved, compiled, fast (operator, 2026-12-30)

Rigor and speed are one loop. What blue proves, it may compile with less code; what it
compiles, it must answer as before.

```mermaid
flowchart LR
  W[a def] --> G[goals it owes]
  G -->|prover, then a checker| P{paid?}
  P -->|yes| C[compiled, that guard gone]
  P -->|no| D[compiled, guard kept, debt counted]
  C --> E[same answers as the walker]
  D --> E
  E -->|measured faster| K[kept, with a receipt]
  R[real runs at the edges] -->|a wrong yes| G
```

| Rule | Holds because | State |
|---|---|---|
| strict is the position of a def that says nothing | a new goal refuses its def by name, an old one is counted debt | ❌ `IMPLICIT` is `off` (`bidamas/zenbu/cli/rigor.b`); RG.0f turns it |
| a belief of the prover is run before it is held | drawn programs run at the edges of each kind of value | ✅ `bidamas/zenbu/cli/prover.b` |
| each guard of the prover is one that a test misses | `heni` removes them in turn, on every land's post-merge run | ✅ `bidamas/heni/mutations/zenbu/cli/prover.json` |
| the prover never calls its own gap the def's fault | each goal is answered proved, owed or not read, and three watched cases hold each claim to that | ✅ `gen/watched.b` |
| a def is compiled without being asked | PERFORMANCE R7, [PERFORMANCE.md](PERFORMANCE.md) §1.4.0, off with `BLUE_NATIVE=off` | ⏳ a def the tier refuses runs on the VM |
| a faster body is kept only when it answers the same | the parity check today, a proof with RG.46 | ⏳ RG.13, RG.46 |
| a proved goal takes its guard out | RG.27, from tier `checked` only | ❌ |
| a proof costs the check, never the run | paid once by goal hash | ❌ the goal cache is RG.22 |

**A proof does not make every program faster.** With every overflow check gone, fib(38) took
2.8 % fewer instructions and no less time. The gain is in the bodies a proof lets us try.
