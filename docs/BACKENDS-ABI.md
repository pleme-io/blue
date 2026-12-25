---
kind: explanation
summary: the ABI conformance program — every backend, one seam, cross-backend communication, all locked in CI
---

# BACKENDS-ABI — the seam is a contract, and CI holds it

Status: **DESIGN** (operator, 2026-11-29: "full plan to flesh out every
backend and also full test suite to lock in the seam/ABI... compile to
multiple backends, communicate between them, and have that all proven via
ci cd locked in testing"). This is the testing-and-CI half of
[`BACKENDS-PLAN.md`](BACKENDS-PLAN.md); the plan owns WHAT each phase builds,
this owns HOW the seam is proven and kept proven; [`BLUE-SEAM.md`](BLUE-SEAM.md) owns the ABI itself — the tiered byte format, ownership, calling convention and the per-backend map, hardened by verification research. The freeze law holds for
implementation; nothing here touches blue-core before COHESION §8 opens
except where BACKENDS-PLAN already sequenced it.

## 0. The one law

**A backend is a backend because it passes the ABI suite — not because it
exists.** A backend without a green row in the conformance matrix is a
prototype, whatever it compiles. The matrix is the product; the backends
are its rows.

## 1. The backend census (the matrix's rows)

| # | Backend | Posture | Status |
|---|---|---|---|
| B0 | Rust tree-walker (the runtime) | hosted, erased | ✅ exists — the reference |
| B1 | tatara-lisp VM | hosted | ✅ exists |
| B2 | WASM (zero-import, blue-lang-wasm) | sandboxed | ✅ live 2026-12-24: `blue-wasm`, the whole pipeline compiled to wasm32-unknown-unknown with no imports, run by Node's engine through `crates/blue-lang-wasm/host/run.mjs`. The output channel is memory: `blue_run` takes the program, its arguments and its grant as one request, runs it with its output sink pointed at two buffers, and answers with the output and the exit status. `argv` answers the arguments the embedder named, so it needs no import; every word that reaches a host is a typed breach |
| B3 | WASI | sandboxed + syscalls | ✅ live 2026-12-23: `blue-component` (wasm32-wasip2, 64 MiB shadow stack) under wasmtime with a 256 MiB wasm stack; the door receipt is written by the component |
| B4 | Cranelift JIT | native, dev | ✅ live 2026-12-24, baseline tier: every named function the IR lowers runs as Cranelift-compiled control flow, and each operation goes through the running program (`tatara_lisp_eval::observe::Reentry`), so effects run once and errors keep the walker's span. A function declines before it runs (a closure it makes, an unbound word, past depth 128); `--door cranelift` on the `blue-heapless` host; the `cranelift` conformance column holds it to every row. Inline arithmetic and the walker-free fast path are 4b and later |
| B5 | LLVM | native, release | ✅ live 2026-12-24, baseline tier: the same plan B4 emits (`blue-lang-codegen/src/plan.rs`), compiled through LLVM 21's C API and run by ORC's LLJIT at `default<O2>`. libLLVM is loaded with `dlopen` through `blue-lang-dl` from the path `BLUE_LIBLLVM` names, never linked, so it needs no CONTAIN THE C waiver and blue's closure carries no LLVM; without it every function declines to the walker and the receipt says why. `--door llvm` on the `blue-native` host: the heapless build, linked to glibc on Linux, because a static musl binary cannot `dlopen` (substrate's per-variant `linuxAbi`). The `llvm` conformance column holds it to every row, and goes red when its host compiles nothing. Object emission for AOT artifacts is 4c |
| B6 | kernel eBPF (--kernel) | native, kernel | ✅ live 2026-12-24 for the kernel family: a kernel row (`abi/corpus/kernel/`) is integers only, the posture a kernel program has. `abi/bpf.b` puts its `kernel(a, b)` behind an XDP packet entry, compiles it with `kaaneru/bpf` and runs every input on the pure machine, which `kernel/suite.b` holds to real kernels 6.6, 6.12 and 7.0 (docs/KERNEL.md). Every other backend runs the same rows on the whole language. B6's posture admits no other row, so they are ➖ for it, and it takes no part in the S3 triangles or the S5 language walls; its wall is the compiler, which refuses any word with no kernel lowering |
| B7 | heapless native (no heap, no Arc) | native, bare | ✅ live 2026-12-23: the zone `blue_lang_ir::heapless` admits (integers, booleans, nil, records read only by field, and lists read only by `nth`, `length`, `first` and `last` in the frame that made them or a frame below it) on Cranelift. A list that is indexed at run time gets a fixed slot on the frame's data stack, freed when the frame returns; an index past it declines with `Fault::Index` and the walker gives nil; `blue-heapless` host, `--door heapless`. ✅ 2026-12-24: a string crosses the door as text and is read natively through its characters (`chars`, `nth`, `first`, `last`, `length`); an index past its end declines |

B0 and B1 are the parity precedent this program generalizes: sui-spec
already proves two evaluators against one spec corpus with drift
impossible (`sui-spec-pattern`, 21/21). The ABI suite is that pattern
promoted from "two evaluators agree" to "every backend agrees".

## 2. The seam contract (what the suite tests)

The seam is `blue-seam` (BACKENDS-PLAN Phase 2). Its contract, stated as
testable properties:

| Property | The test that locks it |
|---|---|
| **S1 Round-trip**: `flat(sexp_to_flat(s)) == s` for every corpus value | marshal/unmarshal over every corpus constant, compared structurally |
| **S2 Verifier soundness**: a corrupted buffer never passes; the verifier is linear-time | the fault-injection battery (below) |
| **S3 Zero-copy exchange**: a value crosses any two backends losslessly — B_i emits, B_j consumes, B_i consumes back, all three agree | the triangle test: every ordered pair of live backends (✅ 2026-12-24: 30 ordered pairs over B0, B1, B3, B4, B5, B7; the value battery crosses as one seam buffer through `seam_emit` and `seam_take`, and all three buffers are the same bytes) |
| **S4 Determinism**: the same program on every backend produces the identical receipt (value + effect log) | the differential runner: one corpus, N backends, byte-compared receipts (✅ 2026-12-23 on the corpus rows and the seam buffers; a seam refusal names the blue kind, never the evaluator's form, locked by `spec/rows/seam.b`) |
| **S5 Capability wall**: a backend refuses to emit or link a host-call stub beyond the granted set; the refusal is a typed error naming the capability | negative corpus rows per capability (✅ 2026-12-23 at the language wall: `abi/corpus/walls/` holds one program per capability (filesystem, environment, clock, process, network); run with `--allow none` on every live backend, each is refused before it runs, prints nothing, and names its capability. The codegen half, a stub never emitted, is A5) |
| **S6 Cost honesty**: seam-cost reported by check matches measured crossings at runtime within a stated bound | instrumented runs vs static report (✅ 2026-12-23 for tier 0, bound 0: `blue_seam::cost` gives each fixed type its path, registers or slice, and its bytes, equal to what the writer emits; a tier-1 type is `Sized`, never given a static cost. `blue ir --cost` reports each crossing with the path of every value, and on a straight-line program the count of crossings it reports equals the `host_io` a run's receipt measures, bound 0: `crates/blue-lang-cli/tests/seam_cost.rs`. The LSP hover of a definition lists the same crossings with their cost: `hover_carries_the_seam_cost_of_each_crossing`) |

**S3 is the cross-backend communication proof**: it is not "each backend
works", it is "every pair talks". Pair coverage is O(n²) in live backends
and the suite runs all of it — with 4+ backends that is the point of the
matrix, not a cost to avoid.

## 3. The corpus

One corpus, versioned in-tree (`abi/corpus/`), shared by every backend —
the sui-spec rule: **two implementations that never coordinated agreeing is
the only evidence that counts**.

- **values**: every primitive, every composite, nesting to depth 5, unicode
  edge cases, the empty-and-single cases of every collection
- **programs**: one file per language feature, each with a fixed input and
  expected receipt (the spec-row shape: program + result)
- **faults**: corrupted-buffer variants generated deterministically from the
  value corpus (bit flips at declared offsets) — the verifier must refuse
  every one, and the refusal must be typed
- **capabilities**: one program per capability overreach — each must fail
  to compile/link with the typed refusal
- **seam traffic**: programs that marshal, cross, unmarshal and re-marshal
  in a loop — degradation (if any) must be zero

A corpus row is added in the same commit as the feature it covers; a
feature without a row is not a feature (the conformance law blue already
runs for builtins, generalized to backends).

## 4. The harness

`abi/run.b` (blue, of course — the suite is a blue program):

1. enumerate live backends from the matrix declaration
2. for each: run the corpus, capture receipts (value + effect log + exit)
3. differential-compare: every backend against B0 (the reference), and the
   structural value compared across ALL backends
4. for each ordered pair: the S3 triangle
5. emit the matrix as both human table and machine JSON (`abi/matrix.json`)

The harness refuses to report green on a backend that failed to execute —
an absent result is a result about the probe, never a pass (the
absence-second-probe law, built into the tool).

## 5. The CI lock

Two gates, both in `.github/workflows/` rendered by the Bluefile:

- **`abi-conformance`** (every push): runs the full matrix. A backend row
  that regresses fails the build. A backend that lands WITHOUT a row fails
  the build — the all-variants proof from the DOMINATION REFLEX: the matrix
  declaration is checked against the crate census, so a new backend cannot
  exist untested.
- **`abi-matrix-freshness`** (the ratchet): `abi/matrix.json` committed in
  the same commit as any seam/backend change; a stale matrix (differs from
  a fresh run) fails. Green CI is then evidence, not noise.

Cross-CD: the release workflow builds every artifact kind per backend
(wasm blob for B2, native binaries for B4/B5) and runs the S3 triangle on
the ARTIFACTS, not just the workspace build — what ships is what was
proven.

## 6. Order of work (folding into BACKENDS-PLAN's phases)

- With Phase 1 (blue-ir, landing now): the corpus skeleton + `abi/run.b`
  over B0/B1 — the differential harness exists before any new backend does
  (✅ delivered 2026-11-29: `abi/`, `checks.abi-conformance`, both doors
  green on every row; the S1/S2/S6 rows wait on Phase 2)
- With Phase 2 (blue-seam): S1, S2, S6 rows; the fault battery
- With Phase 3: the heapless posture joins the matrix (B7) (✅ 2026-12-23: the `scalars` family, B7 answers its zone natively and the harness refuses a native row that answered nothing)
- With Phase 4a/4b: Cranelift and LLVM rows; the artifact-level S3 in CD (✅ 2026-12-24: B4 and B5 answer 244 calls across 9 of 9 rows; S3 holds 42 triangles)
- With F8/WASI: B2/B3 rows; the matrix reaches the browser target (✅ B3 2026-12-23, B2 2026-12-24 in a JavaScript engine; B6 the kernel family 2026-12-24)
- The showcase (Phase 6) is then a DEMONSTRATION, not a test — the proof
  already exists in the matrix (✅ 2026-12-24: `examples/zero-trust-edge-gateway`)
- §7 is built (✅ 2026-12-25): the schema is the typed catalogue in
  `crates/blue-seam/src/schema.rs`, and the matrix's evolution section
  holds E1 to E5 on every whole-language backend

## 7. Evolving the ABI itself (the schema's own law)

Zero drift is not stasis. The seam's *schema* — its layouts, opcodes,
capability set — must evolve, and the evolution is itself a typed surface
with the same discipline blue applies to its own words:

- **E1 Versioned buffers.** Every seam buffer opens with a version tag.
  The verifier reads the tag first; a version it does not know is a typed
  refusal naming the version, never a misparse (S2 extended: unknown
  versions refuse, they do not guess).
- **E2 Additive first.** New layouts, opcodes and capabilities are ADDED;
  a consuming backend that does not know an addition refuses it by tag, so
  old and new coexist on one fleet without coordination — the same overlap
  window the sui cache key rotation and `legacy_names` use.
- **E3 Removal is a ratchet with a receipt.** A layout leaves the ABI in
  three committed steps: (1) marked deprecated in the corpus with the
  replacement named, (2) every backend's emission of it removed in one
  cycle, (3) the corpus rows deleted only when the committed matrix shows
  zero live emitters. Skipping a step fails `abi-matrix-freshness`.
- **E4 The corpus is versioned with the schema.** A schema change lands in
  the same commit as its corpus rows and its migration note; `abi/CHANGELOG`
  is generated from those commits, never hand-written.
- **E5 Cross-version triangles.** The matrix's S3 pairs run not just
  backend×backend but version×version within the overlap window: a v1
  emitter talking to a v2 consumer is a first-class row, so the
  communication proof holds *during* evolution, not only between
  synchronized upgrades.

This is the DOMINATION REFLEX applied to the ABI: the schema is a typed
catalogue, evolution is a declaration against it, and the matrix is the
gate that refuses the unproven combination.

**Built (2026-12-25).** One catalogue, `crates/blue-seam/src/schema.rs`,
names each version's tags with a layout and a standing (live, deprecated
with its replacement, removed). The verifier, reader and writer take their
tags from it; `seam_emit`, `seam_take`, `seam_tags` and `seam_schema` name
the catalogue they act under.

| Rule | Where it holds |
|---|---|
| E1 | `bad_version` for a version the consumer's catalogue does not hold (`tests/evolution.rs`, matrix cell `v3→v1+v2`) |
| E2 | `bad_tag` for a tag the buffer's version does not define (cell `v1+tag10→v1+v2`) |
| E3 | static: `Catalogue::faults` refuses a skipped deprecation, a dropped row, a reused code, a missing replacement; measured: the matrix refuses a retired tag any emitter still emits (`seam_tags`) |
| E4 | `abi/CHANGELOG.md`, rendered from the shipping catalogue by `blue run abi/run.b` and held fresh by the check. It renders the catalogue, not the commit log: the catalogue lands in the same commit as its corpus rows, and it is the typed source |
| E5 | five cells per consumer: `v1→v1+v2`, `v2→v1`, `v2→v1+v2`, `v1+tag10→v1+v2`, `v3→v1+v2`, every emitter first held to one buffer per version |

Shipping holds only version 1. The `overlap-fixture` catalogue adds a
version 2 that moves integers to tag 10 and deprecates tag 2, so every
cell runs against a real second version. No shipped writer emits it.

## 8. Blueshift generalized

The theory this program implements (operator, 2026-11-29): **blueshift was
the frontend's trick — the same source shifting to a compiled posture —
and the stacked backends extend it to the whole language.** Every backend
row in §1 is one shift target; the seam is what lets shifted and unshifted
code compose; the matrix is the proof that shifting changes WHERE code
runs, never WHAT it means. blue-ir is the blueshift point: one verified
source, N postures, zero semantic drift — frontend to backend, hosted to
kernel.

And the closure of that theory (operator, 2026-11-29): **a language free to
evolve into mutually exclusive and mutually synergistic structures through
configuration alone — which is more bluelang as configuration.** The
posture, the capability set, the zone and the backend are all DECLARED, not
rewritten: one program, N declared shapes, each shape a configuration of
the same verified core. Mutually exclusive structures (heapless vs hosted,
kernel vs userland) are refusal scopes, not forks; mutually synergistic
ones (the triangle, the seam) are compositions the matrix proves. This is
CORE-MODEL.md's law — every surface a rendering of one core — extended
from a program's surfaces to the language's own backends. The destination
sentence: *to change what blue is, you change what blue is configured to
be.*

### The composite artifact (the destination made concrete)

The theory's hardest consequence, stated so the suite can test it
(operator, 2026-11-29): **ONE compiled artifact contains several backends,
and they communicate in contiguous memory through the hardened tested
ABI.**

- A blue program's zones each compile to their declared backend (B4 JIT
  next to B7 heapless next to B2 wasm-in-process); the artifact
  composition step links them into a single load image. The seam's
  layouts are position-independent and pointer-free BY DESIGN
  (BACKENDS-PLAN §2) precisely so one contiguous buffer can be handed
  between zones with zero copies — a slice of memory IS the message.
- The proof is a corpus class of its own: **composite programs** — one
  program, multiple declared zones, run end-to-end in the artifact, with
  the receipt compared against the same program run monolithically on
  B0. Composite-equals-monolithic is the theorem; the artifact is its
  witness; `abi-conformance` runs it on every push.
- The contiguous-memory claim is tested, not asserted: the composite
  harness pins buffers at known addresses and asserts in-place exchange
  (no marshal copies) via the seam's zero-copy mode, with the fault
  battery run against those exact in-memory buffers.
- This is why the capability vtable matters: in one process, the wall
  between zones is not an address space — it is the ABI's verifier plus
  the capability check at every crossing. The hardened stack IS the
  isolation story for the composite artifact.

## 9. What this plan refuses

- A per-backend test suite. One backend's tests prove that backend; only
  the shared corpus proves the seam.
- A "known-divergences" list. Divergence between backends is a defect, not
  a documented accommodation; if a posture genuinely cannot match (kernel
  eBPF and heap allocation, say), the corpus row declares the posture's
  permitted subset and the REFUSAL is what's compared — backends agree on
  what they refuse, too.
- An unversioned buffer or a silent schema break. The tag is in the first
  byte; the refusal naming the version is the only unknown-version
  behavior. An ABI change without its corpus rows, migration note and
  cross-version triangle rows does not land.
- Manual matrix runs. The committed `abi/matrix.json` is written by CI or
  it is stale by definition.
