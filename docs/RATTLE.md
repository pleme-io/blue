---
kind: explanation
summary: the rattle absorption record — a peer VERIFIER, not a peer language; contracts as a separate logical vocabulary, obligations at the IR, and the kernel-checks trust split are the rows we take
---

# Rattle — the proof goes all the way down (2026-12-18)

Across: [BLOOD.md](BLOOD.md), a peer language whose prover joins these rungs.

[anthropics/rattle](https://github.com/anthropics/rattle) (published
2026-12-17, "research preview, not maintained") is a Rust-shaped dependently
typed language whose proofs bottom out at x86/Linux bytes: `requires`/`ensures`
contracts are lifted into obligations over its MIR, a verified backend proves
every fair run of the executable corresponds to a fair run of the MIR, and the
target is a formal x86/Linux model that boots real Linux. Their own words for
the motivation: formal verification is "a critical technology for enabling the
correct and secure development of software **when LLMs write most code**" —
the strongest external anchor yet for the far-shore thesis (C2: the day
compiled code carries a determinism proof is the day it enters the fast lane).

## The verdict

**Rattle is a peer VERIFIER, not a peer language.** Its genius is the proof
spine — obligation generation, kernel trust, the refinement theorem, the
machine model — the layer our verified-backend ladder specifies. It has no
bidamas, no ontology, no artifact, no gates, no composition thesis. Like
goose: the convergence is evidence both designs found the same floor, and the
absorption direction is one-way.

## The absorption map

| Rattle mechanism | Blue's row | Where it lands |
|---|---|---|
| Contracts in a separate logical vocabulary (`specs/`, `types.` auto-defs, never run) | contracts are typed values in the proof layer, not blue code — the `@doc`-as-typed-value doctrine extended: a contract word over a *mathematical view* of a blue value | proof layer over blue-ir |
| Obligations generated at the IR, not the surface; proofs are records that fill goals | blue-ir emits goal records; a proof is a value, not a comment | blue-ir |
| Operators are obligations — `a + b` needs the no-overflow fact, `a[i]` the bound; zero runtime checks | "bad states unrepresentable" pushed to the arithmetic floor | blue-ir |
| Unverified machinery is fine **because a small kernel checks its output**; trusted lines counted and published | the verified backend CHECKS the blue→blue-ir lowering, never trusts it — rattle trusted its frontend and the audit found dozens of bugs there | BACKENDS-PLAN |
| `IsCompiledFrom`: fair-run correspondence with the environment assumptions written out (fds, no `/proc/self/mem`, seccomp, signal budget) | every backend target starts from a written CLAIM list, tested-not-proved against reality | BACKENDS-ABI |
| Machine-model-as-twin: an executable Lean model beside the proof model, parity-tested | the parity-oracle pattern (lareira's delivery oracle) applied to the formal semantics | backend row |
| `x.old / x.now / x.new` for mutation in contracts | the temporal names a contract word needs over seam mutation | proof layer |

## The vehicle (operator, 2026-12-18): blueshift carries the backend rows

The backend half of the map is not hand-wired — it is **declared through
blueshift** (the nexus, [`BLUE-SEAM.md`](BLUE-SEAM.md) §7.5). A zone's
proof posture sits beside its memory regime: obligation generation at
blue-ir, kernel-checked lowering, the per-target CLAIM list — one declared
source, rendered per placement, proven by the ABI matrix against the same
corpus. The frontend half is one bidama (the contract vocabulary), not a
zone posture; rattle's own frontend — undefined surface semantics, known
miscompilations, dozens of audited bugs — is the row we refuse, not a
model. Absorption is by row, never wholesale: rattle's toolchain (frozen,
unaudited) is not a dependency, a target, or an author.

## What rattle does that blue does not yet (worse)

- **End-to-end span.** Contracts on surface syntax → fully-defined MIR
  semantics → verified backend → a model that boots Linux and runs Doom.
  Nobody else has run a real kernel inside the model their compiler targets.
- **A purpose-built proof assistant** (AnTT): cubical type theory, ~25k
  trusted kernel lines, Mathlib-scale, "with agents as its users".
- **Bootstrap from nothing**: AnTT compiles a stage-1 compiler, stages
  converge byte-for-byte by stage 5 — no prebuilt rattle anywhere.
- **Honesty as a first-class artifact**: soundness ledgers, wrong-yes counts
  by month, a THREAT_MODEL that names its own demonstrated `⊥`s.

## The open rows (absorb, don't adopt)

1. **Contract vocabulary as a bidama** — the one row worth scheduling: a
   `contracts` vocabulary where requires/ensures are typed values over
   mathematical views, obligations lifted at blue-ir. Start from rattle's
   attribute ladder (bare = no UB, `never_panics`, `total`, `unconfined`).
2. **CLAIM.md discipline for every backend target** — the assumption list
   shape, adopted into BACKENDS-ABI as a per-target section.
3. **Trusted-line count published for the seam** — one number in
   BLUE-SEAM.md, recomputed on change.
4. **Rattle as a proof body** — frozen and unaudited; not a dependency, not
   a target. If AnTT ever unfreezes, it can sit behind the seam the way any
   engine body does. Never the author.

## The absorption plan — rungs V0–V7 (Roadmap Track V)

Ordered rungs; each is one ledger unit when picked (the agent protocol).
Near rungs are shapes; the far rungs are theorems. Tier is DESIGN until a
receipt on main says otherwise.

**First receipts (2026-12-18, one session):** V0, V1, V2 (data + IR
halves, plus `blue ir --goals`), V3 (verify + the trusted-line ratchet,
BLUE-SEAM §9), V4 (the `proof(mode)` word, parsed only: nothing read it until RG.0), V5, V7 — PARTIAL, each with
tests on main. V6's first unit is RECEIPTED: the parity oracle
(`tests/parity.rs`), the fair-run correspondence in miniature. The full
`IsCompiledFrom` theorem waits on a real backend to compile from — it is
unstatable over a backend that does not exist; the oracle is the twin's
correct first form. keiyaku is
`pleme-io/bidama-keiyaku`; the IR pass is `blue_lang_ir::goals`; the
checker is `blue_lang_ir::verify`; the word is `proof(mode)`.

| Rung | Work | Vehicle | Gate (the rung is done when) |
|---|---|---|---|
| V0 | `contracts` vocabulary — `requires`/`ensures` as typed values at the def site, in a separate logical vocabulary that never runs (the @doc doctrine extended) | one bidama | a word's contract parses, type-checks, is readable by arika, and a contradictory contract is refused by name |
| V1 | mathematical views — the projection of blue values into proof-layer values (`u8`→ℕ, lists; `old`/`now`/`new` at seam mutations) | the same bidama | a parity test: the view of a mutated value names before and after |
| V2 | obligations at blue-ir — every partial op (`+` overflow, index bounds, nil) emits a goal record; a proof is a value that fills it; zero runtime checks | blue-lang-ir | `blue ir` refuses a program with an unfilled goal by name and accepts one whose proof value fills it |
| V3 | the kernel checks the lowering — blue→blue-ir lowering verified by a small checker, unverified machinery allowed because its output is checked; trusted-line count published | seam checker + BLUE-SEAM row | the count is in BLUE-SEAM.md and CI recomputes it |
| V4 | proof posture through blueshift — a zone's proof obligations declared in the Bluefile beside its memory regime, rendered per placement | blueshift nexus §7.5 | one placement renders obligations + its CLAIM list; the ABI matrix carries the row |
| V5 | CLAIM discipline — every backend target's assumption list (fds, no `/proc/self/mem`, signals, budgets) written, tested-not-proved | BACKENDS-ABI | every target row cites its CLAIM section |
| V6 | the refinement theorem — `IsCompiledFrom` fair-run correspondence for ONE backend, with the executable twin (parity oracle) as the tested-not-proved mirror | BACKENDS-PLAN far shore (C2) | the theorem is proven and checked; the oracle runs it — years-scale, do not schedule before V4 | — FIRST UNIT, exact: the parity oracle. `blue-lang-ir/tests/parity.rs`: lower a program, run the SAME program through the VM, and assert correspondence — every executed builtin op appears, in order, as the IR's matching instruction on some path through the blocks (a fair-run in miniature). Four tests: (1) a straight-line program's ops are the IR's single block in order; (2) an if/else run takes exactly the arms' path; (3) a raise exits before the ops after it; (4) a hand-broken IR (an op the run never reaches, or a missing one) fails the oracle. Acceptance: the oracle runs the real pipeline both sides, no hand-built trees (lowering.rs's law)
| V7 | the honesty artifact — a soundness ledger with wrong-yes counts by month, rattle's own shape | blue's SDLC | ledger rows exist and a wrong-yes is recorded the day one is found |

Dependency: Track A (the IR is the substrate; V2 refuses until A0/A1 hold).
Identity fit: the rungs are §V.20's ladder (`dynamic → annotated → checked →
restricted`) extended one more step — **proven**; contracts are positions on
the blueshift (V4), never global semantics. G8's class (the typed contract
not enforced at its boundary) is this track's boundary row: V2 is where the
boundary check becomes an obligation.

## Rigor by default (operator, 2026-12-21)

**The law.** Every blue program is held to full rattle rigor **implicitly**.
A program, file or def that declares a weaker posture is overridden, and so
no longer implicit: `proof(:off | :audit)` in a Bluefile, `@proof` on a file
or def, each with a typed reason. Nearest declaration wins: def, then file,
then project, then the implicit default. Behaviour is configured off, never
deleted.

```mermaid
flowchart LR
  D[def] -->|lowers| G[goals at blue-ir]
  D -->|blue's gap| U[unlowered: debt, counted, only shrinks]
  G --> A[auto discharge<br/>fold, intervals, omega, congruence]
  A -->|proved| OK[✅ proved]
  A -->|left over| P{proof value or contract?}
  P -->|fills| OK
  P -->|no| R[❌ refused, this def only, goal named]
```

### The audit — what Track V claims against what runs (measured 2026-12-21)

| Rattle mechanism | Blue today | Gap |
|---|---|---|
| contracts at the def (`requires`/`ensures`) | keiyaku words build contract values; no def carries one, nothing lifts them | ❌ attach + lift |
| every partial op is an obligation | `goals.rs` (74 lines): `+ - *` and field reads only | ❌ division, index, nil, key, conversion, raise |
| the compiler discharges what it can | nothing discharges; claims are strings | ❌ the auto prover |
| posture is enforced | `proof(mode)` parsed (`bluefile.rs:886`); **no code reads it** | ❌ the wire (RATTLE's V4 "PARTIAL" was the parse only) |
| the attribute ladder: no UB, `never_panics`, `total`, `unconfined` | none | ❌ |
| termination measures, invariants | none | ❌ |
| holes (`?`), goal at a line, JSON report, exit 0/1/2/3 | `blue ir --goals` lists lines | ⚠️ the agent loop |
| axioms named, listed and printed | none; host words are trusted silently | ❌ the axiom ledger |
| the IR reaches every program | 12 of 377 files of cabine's corpus lower; `append` blocks 103, `string?` 56, `compare` 25 | ❌ reach |
| kernel checks the lowering, trusted lines counted | `verify.rs`, BLUE-SEAM §9 | ✅ |
| CLAIM lists | keiyaku `claim_doc` | ⚠️ shapes, no rows |
| the soundness ledger | [SOUNDNESS.md](SOUNDNESS.md), rendered from `gen/watched.b` | ✅ one row for each wrong yes; the prover may never pay it again |
| parity oracle (fair run in miniature) | `tests/parity.rs` | ✅ |

### Rulings

| Question | Ruling | Rejected |
|---|---|---|
| what "on" means while the IR reaches 3% | a def the IR lowers is judged in full; a def it cannot lower is blue's gap, so it is counted as debt that only shrinks, never a refusal of the program (scoped to the fault) | refusing every program blue cannot yet lower |
| a goal nobody can discharge | refuses that def by name; its siblings still run | refusing the file or project |
| when the implicit default flips | after the wire, the auto prover and the goal set land, so the flip costs a measured number of reds; each red repo gets an explicit override with its debt row in the same change | flipping first and fixing the fleet after |
| what the flip owes a bare blue | the judge is a program of the distribution, and a bidama's build runs a blue with none: today a file that declares no posture asks no judge, and one that declares a posture is refused by name there. Before the flip, `bidamas/mk-bidama.nix` hands the build the judge |
| linear-by-default types | a seam resource (handle, socket, lock) is consumed exactly once; plain values stay free | linear values everywhere in a dynamic language |

### The rungs — ledger track `rigor`, units RG.*

Each is one ledger unit (theory `roadmap/ledger/ledger.b`): the wire, the
goal set, the auto prover, contracts at the def, the ladder, the agent
loop, the axiom ledger, the IR's reach, seam linearity, then the flip.

## The refusal rows (what we do NOT take)

- Their frontend trust hole is the lesson, not the pattern: surface
  semantics "best effort" with known miscompilations is the exact shape our
  lowering-check law exists to refuse.
- FFI-axiomatic ("no theorem covers the resulting executable") — our seam
  contract is the opposite claim, and C2 requires keeping it.
- Stack overflow satisfies any contract; resource bounds unprovable — our
  seam budget words are the rung below their floor.

## Honesty note

All performance claims (zlib ~1.5x over libdeflate, competitive-with-O3) are
rattle's own preliminary benchmarks. The GRH proof's peer-review status is
flagged by rattle itself; the AnTT kernel consistency theorem is unpublished.
Not audited, not maintained, x86-64 Linux only. Read as design, per
[`COMPETING-LANGUAGES.md`](COMPETING-LANGUAGES.md).
