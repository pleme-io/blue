---
kind: explanation
summary: the goose absorption record — a peer engine, not a peer language; the two-spaces law that lets blue blueshift to mutually exclusive architectures
---

# Goose — absorbed, not absorbed by (2026-12-13)

Across: [BLOOD.md](BLOOD.md), a peer language read with this law.

[Goose](https://aardappel.github.io/goose) (Wouter van Oortmerssen, Apache-2.0,
compiler implemented with AI assistance) is a memory-safe systems language
with no heap allocator, no GC and no lifetime annotations: every dynamic
value lives inline on compiler-managed data stacks, growth advances a bump
pointer, scope exit is the free. It claims 3.3x idiomatic C++ / 1.16x
hand-optimized C++ / 1.12x best safe Rust on less memory — goose's own
benchmarks, not ours; treat as documented design, per
[`COMPETING-LANGUAGES.md`](COMPETING-LANGUAGES.md)'s honesty note.

## The verdict

**Goose is a peer ENGINE, not a peer LANGUAGE.** Its genius is entirely in
the memory model and the compilation strategy — the layer
[`BLUE-SEAM.md`](BLUE-SEAM.md) already specifies. It has no bidamas, no
artifact, no gates, no ontology, no capability vtable, no composition
thesis: none of the layers that make blue blue. It cannot absorb us
because it has no concept of our orchestration layer, and we do not need
it to: the seam is the wall, and everything goose knows how to do is a
property of the bytes behind the seam.

## The absorption map — everything load-bearing was already ours

| Goose innovation | Blue's property | Where |
|---|---|---|
| Data-stack memory model, scope-exit free, no allocator | the heapless posture, B7 (named "goose" in the seam since 2026-11-30) | BLUE-SEAM §5 B7 |
| Relative references as narrow 1/2/4-byte offsets, position-independent | tier-1 narrow relative offsets with reach analysis | BLUE-SEAM §1 |
| Variable-sized enums (each value its variant's size) | inline variable-sized enums | BLUE-SEAM §1 |
| Data-is-file-format, verified load, no serializer | canonical preorder form + linear-time verifier + the no-fixups law | BLUE-SEAM §1, §4 |
| Built-in-place construction, no temporaries | in-place destination construction (`out: &mut SeamCursor`) | BLUE-SEAM §2 |
| Threads share nothing, flat values cross typed queues | shared-nothing zones; flat seam buffers ARE the memcpy | BLUE-SEAM §2, BACKENDS-PLAN §constraints |

These were independently derived and hardened against rkyv/rel, eBPF,
Cap'n Proto and FlatBuffers before goose was read; the convergence is
evidence both designs found the same floor, not that one copied the other.

## What remains to absorb (the open rows)

1. **One-C-file emission as a backend strategy** — goose compiles the
   whole program to a single C file, so it runs wherever a C compiler
   does, with an in-process TinyCC JIT for instant runs. A future backend
   row (C emission tier) buys unlimited portability — embedded toolchains,
   exotic OSes, vendor compilers — at the cost of losing LLVM's
   optimization ceiling. A row in [`BACKENDS-ABI.md`](BACKENDS-ABI.md)'s
   census, not a plan yet.
2. **Goose as a compilation-target body** — Apache-2.0, compiles to C,
   calls C directly: it can sit behind blue-seam as an engine body the
   same way mujoco and csgrs do (kaitaku posture), if its data-stack
   regime ever beats our own codegen on a measured workload. A body, never
   the author.
3. **Goose's benchmark suite as a mirror** — its published losses
   (sequential-only variable-size arrays, no escaping closures, no
   function pointers) are the honest map of what the heapless posture
   costs; our negative-test battery should name the same shapes.

## The two-spaces law (operator, 2026-12-13)

**Blue can blueshift to ALL architectures — even mutually exclusive ones —
because it controls both spaces:**

| Space | Blue controls | What it buys |
|---|---|---|
| **Frontend: expression + type land** | the surface, the verbs, the bidamas, the ontology, the artifact | one authoring language; token efficiency — the model (or human) writes once, in the smallest vocabulary that names the domain |
| **Compiled: shared IR + ABI land** | blue-ir, blue-seam tier-0/tier-1, the capability vtable, per-zone memory regimes | every engine and backend renders from one IR over one byte format; maximum performance per target, zero re-authoring |

Mutually exclusive architectures (GC vs arena vs static; interpreter vs
AOT; eBPF's 512-byte stack vs GPU SoA; wasm32 vs bare metal) are not
language forks — they are per-zone declarations that
[`BLUE-SEAM.md` §7](BLUE-SEAM.md) already types as memory regimes with
blueshift as the nexus. A peer language like goose must BE one memory
model; blue declares one per zone. That is the whole asymmetry, and it is
why absorbing goose cost nothing: its model was already a row in our
regime table.
