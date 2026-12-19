---
kind: explanation
summary: the canonical blue-seam specification — the tiered ABI, per-backend constraints hardened by verification research, and the conformance mapping
---

# BLUE-SEAM — the canonical flat ABI specification

Status: **SPEC** (operator, 2026-11-30; the feature set and per-backend
constraints are the operator's verified research, hardened by prior-art
verification against rkyv/rel, Cap'n Proto, FlatBuffers, the eBPF verifier,
WGSL's uniformity analysis and Cranelift's ABI gaps — receipts inline).
This is Phase 2's working spec: [`BACKENDS-PLAN.md`](BACKENDS-PLAN.md) owns
the phase, [`BACKENDS-ABI.md`](BACKENDS-ABI.md) owns the proof, this owns
the ABI itself. The freeze law holds for implementation.

## 0. The golden rule — two tiers over one byte format

**Tier 0 (universal fixed subset)**: 16-byte aligned, fixed-stride structs,
fixed arrays, little-endian scalars. Readable by every backend — including
eBPF and GPUs.
**Tier 1 (rich relative-offset subset)**: adds 1/2/4-byte relative
offsets, inline variable-sized enums, strings, nested slices. Readable
zero-copy by Rust, Cranelift, LLVM, heapless and WASM.

Tier 0 is a strict subset of Tier 1: a packet parsed in eBPF (Tier 0)
embeds directly inside a richer message (Tier 1) without copying or
reformatting a byte. The embedding law: a Tier 0 block sits at a
16-byte-aligned offset inside its parent, its length carried alongside
like any field's — the parent's relative offset points at it exactly as
it points at other data.

**Verification receipts for the tier split**: FlatBuffers has a verifier
but only the C/C++ implementations ship it — other bindings parse
untrusted buffers blind; SBE ships none at all. blue-seam's Tier 0
exists so the weakest verifier (eBPF, kernel) and the strongest one
(blue's own O(N) pass) read the SAME bytes — the verification asymmetry
of prior art never becomes blue's.

## 1. Memory layout — position-independent, dense, aligned

| Law | Spec | Receipt / trap closed |
|---|---|---|
| Fixed-width scalars | u8..u64, i8..i64, f32, f64, bool — fixed size, little-endian, deterministic C-like alignment. **No usize/isize in the ABI** | layouts bit-identical across wasm32 and x86_64/arm64. eBPF is host-endian: LE is safe on every platform it runs in practice; a BE-host deployment would need byteswap — named, not silently assumed |
| 16-byte base alignment | every seam buffer starts on a 16-byte boundary | matches rkyv's archive alignment, SIMD/GPU vec4 loads — any backend loads aligned without faulting or penalty |
| Narrow relative offsets | variable-length fields use signed/unsigned relative byte offsets (1/2/4 bytes) from the field's OWN address, rkyv-RelPtr style | position-independent: mmap anywhere, memcpy into wasm linear memory, cross-process — zero fixups. The IR layouter picks the width by REACH analysis (1-byte reaches ±127B: only very short inline data; 2-byte caps at 64KiB — a hardening trap named so the layouter never guesses) |
| Inline variable-sized enums | an enum occupies only its active variant's bytes, not the largest | L1 density; goose-style fixed-stride structs remain available for O(1) indexing and eBPF/GPU compat |
| No vtables on hot paths | unlike FlatBuffers, no per-object vtables — both sides compiled from the same blue-ir type hash, field access is one `*(base+offset)` load | closes the FlatBuffers class: vtable indirection per field, and the verifier-coverage gap (only C/C++ ship verifiers) |
| Canonical preorder form | one deterministic single-segment preorder layout rule, Cap'n Proto style | BLAKE3-hashing, signing and blue replay work WITHOUT re-encoding. The malleability trap named: a signed buffer is immutable — re-encoding loses the signature linkage, so the verifier ALSO checks canonical form when the buffer is signed |

## 2. Ownership and transfer — shared nothing

| Mechanism | Spec | Trap closed |
|---|---|---|
| Borrowed loan (`&SeamSlice`) | caller allocates on its own data stack/arena, passes (ptr, len) read-only, reclaims O(1) | zero allocations, zero copies. LLVM marks borrowed inputs `readonly noalias` — unlocking vectorization ACROSS the seam; the borrow discipline makes the annotation true by construction, not UB-by-accident |
| Owned transfer (`OwnedSeamBuf`) | for async/OTP messages and returns outliving the call: the contiguous block transfers to the callee (or an atomic block-pool index in shared memory) | no backend touches another's allocator or refcount — the Arc-cannot-cross-wasm trap closed at the type level |
| In-place destination construction | `fn parse(in: SeamSlice, out: &mut SeamCursor)` — the caller's memory, written directly | zero intermediate copies; the heapless zone's stack is the seam buffer |
| No cross-seam cycles | cyclic relative offsets FORBIDDEN — every buffer is a strict DAG/tree | linear-time validation, deterministic reclamation. The verifier battery's fault rows include cyclic offsets explicitly |

## 3. Calling convention and control flow

- **Register-first fast path**: scalars and small fixed results (≤16-32
  bytes) pass in registers via the fixed convention (extern "C"/SysV/
  AAPCS64); anything larger goes as a (ptr, len) seam slice.
- **Explicit trap channel**: no unwinding, no setjmp/longjmp across seams
  (both break on WASM/eBPF). Every fallible call returns a tagged Result
  or writes a structured trap code to a fixed status slot.
- **Re-entrancy and fuel**: seam depth tracked; an explicit fuel/budget
  counter passes into untrusted or sandboxed zones — a runaway callee
  cannot starve the host.

## 4. Security, validation, capabilities

- **Linear-time untrusted verifier**: one O(N) pass checks alignment,
  offset bounds, non-overlap, acyclicity, UTF-8 and enum tags. Trusted
  seam (compiled↔compiled): skipped, zero cost. Untrusted seam (wasm,
  network, third-party bidama): one pass, then reads are zero-copy.
  The verifier is ITERATIVE, never recursive — heapless-compatible by
  construction. (Receipt: rkyv's bytecheck and FlatBuffers' generated
  verifiers validate before access; SBE ships nothing — blue's verifier
  is one program, not per-binding.)
- **Opaque capability handles**: non-flattenable resources (sockets, fds,
  virtualize clocks, OTP pids) cross as opaque 32/64-bit integer handles.
- **Capability context pointer (cap_ctx)**: every zone receives ONLY the
  function pointers for capabilities granted by `--allow` and the
  Bluefile. Disallowed capabilities are absent from the vtable and
  unlinked — the DUCKDB-DOOR discipline (capability vtables across one
  auditable boundary) applied to every seam.
- **IR type-hash handshake**: every boundary embeds a 64/128-bit hash of
  the exact blue-ir type layout — mismatched versions fail at load time,
  never silently misread.

## 5. The backend map — each backend's subset (hardened)

| Backend | Constraint (the hardest wall) | What it consumes of blue-seam |
|---|---|---|
| B0/B1 dynamic Rust runtime | Arc refcounts cannot cross into non-Rust backends; cannot hold pointers into transient native stacks | marshals Sexp↔SeamBuf once at the boundary; holds `OwnedSeamBuf` as an opaque byte-backed Sexp variant — forwards buffers between native zones WITHOUT unpacking |
| B7 heapless (goose) | compiler-managed data stacks, stack-pointer reset, no global allocator; references must survive stack growth | native fit: the goose data stack IS the seam buffer; in-place destination construction + borrowed (ptr,len) loans = zero-copy calls |
| B4 Cranelift (dev/JIT) | strict alignment, explicit conventions; limited exotic SIMD/register-passing support — no full C-ABI struct-argument support on ARM64 (wasmtime #11951), C-ABI divergences from LLVM remain (rustc_codegen_cranelift, June 2025) | consumes blue-ir directly; standard C/fastcc register passing for small values, (ptr, len, cap_ctx) for seam calls — the ABI never asks Cranelift for the conventions it lacks |
| B5 LLVM (release/AOT) | alias analysis breaks on ambiguous mutability; UB on unaligned/OOB pointer arithmetic | borrowed SeamSlice inputs marked `readonly noalias`, out-cursors `noalias` — full vectorization and DSE across seam boundaries, legal because the borrow discipline guarantees the annotations |
| B2 wasm32 (zero-import) | isolated 32-bit linear memory; cannot dereference 64-bit host pointers; explicit copy or shared WebAssembly.Memory view | because offsets are 32-bit-safe and no usize: ONE memcpy into wasm linear memory makes the whole graph readable, zero fixups |
| B6 kernel eBPF | verifier-checked bounded stack (512 bytes), bounded loops only (kernel 5.3+), pointer arithmetic must stay provably in-bounds, ctx-field access size/alignment checked | the Tier 0 fixed-stride subset ONLY (fixed structs, bounded arrays, no variable-length relative hops); maps 1:1 onto ringbufs and XDP packet buffers, zero copies |
| B8 GPU/NPU (SPIR-V/WGSL/Metal/CUDA) | divergent branching kills throughput; 16-byte vec4 alignment; no recursion, no dynamic allocation; WGSL pointer types parameterized by address space with uniformity analysis | the fixed-stride, 16-byte-aligned SoA subset of Tier 0. On Apple Silicon / UMA platforms, CPU and GPU read the SAME physical buffer with zero copies (Metal `.shared` storage is the native fit); on discrete GPUs the zero-copy claim is UMA-only and the spec says so |

**B8 extends the BACKENDS-ABI census**: the GPU/NPU row joins the matrix
with its own corpus subset (the fixed-stride Tier 0 rows) once a GPU
placement exists.

## 6. Conformance mapping (how BACKENDS-ABI's properties test this spec)

| Property | Locks | Spec section |
|---|---|---|
| S1 round-trip | the canonical preorder form makes `flat(sexp_to_flat(s)) == s` byte-stable | §1.6 |
| S2 verifier soundness | the fault battery (cyclic offsets, OOB, misalignment, bad tags, invalid UTF-8, trailing garbage, non-canonical padding on signed buffers) | §2 no-cycles + §4 verifier |
| S3 triangle | zero-copy exchange: B_i emits, B_j consumes — wasm's one-memcpy proof, UMA GPU's same-physical-buffer proof | §5 per-backend rows |
| S4 determinism | little-endian + canonical form = identical receipts on every backend | §1.1, §1.6 |
| S5 capability wall | cap_ctx vtable injection; disallowed capabilities unlinked; typed refusal naming the capability | §4 |
| S6 cost honesty | register-first fast path counted; seam-crossing costs in check match runtime | §3 |

## 7. Lifetime, arenas, GC across the seam — and blueshift as the nexus

The hardest Phase 2 design question (operator, 2026-11-30: "full lifetime
semantics designed across seam, and arenas across seam, and even gc across
seam while being wise with defaults and mutually exclusive configurations
and architectures and have blueshift configure all of it as the nexus of
that morphality"). The answer is a **memory-regime declaration per zone**,
and blueshift — which already chooses a zone's posture — is the nexus that
configures all of it. Each regime is a typed configuration of the same
seam; mutually exclusive regimes on the same buffer are refusal scopes;
compatible ones compose through the seam's ownership rules.

### 7.1 The three memory regimes (per zone, declared in blueshift)

| Regime | Storage | Lifetime law | Default for |
|---|---|---|---|
| **GC** (hosted: B0/B1) | Arc/Sexp heap, cycle-collecting | the seam buffer is an opaque byte-backed Sexp variant; the Arc holds it; release happens when the GC drops the last reference — the seam NEVER frees it | services, any hosted zone |
| **Arena** (B4/B5/B7 native, and hosted zones that opt in) | region allocator, scoped: everything allocated in a call's arena dies at the call's end, one pointer reset | borrowed loans live exactly as long as the arena; OwnedSeamBuf transfers OUT of the arena into the caller's regime at the boundary — the only object that escapes | compiled zones; hot paths |
| **Static** (B6 eBPF, B8 GPU, B7 bare) | fixed buffers: ringbufs, XDP frames, GPU-resident Tier 0 blocks | lifetime = the packet/frame's; no allocation at all | kernel, GPU, bare metal |

Blueshift declares which regime each zone uses; the same blue source runs
under any regime. Mutually exclusive: a buffer is owned by ONE regime —
the seam's transfer rules are the only way it changes hands. Synergistic:
GC zones hand Arena zones a borrowed loan for a call, the loan dies with
the arena, and the ownership is sound because the loan never outlives its
grantor's scope.

### 7.2 Cross-regime lifetime rules (the soundness core)

| Crossing | Law | Enforced by |
|---|---|---|
| GC → Arena (borrow) | the loan's lifetime ≤ the GC object's remaining lifetime: the GC pins the object (no collection, no move) while the loan is outstanding — tracked by a pin count on the opaque variant, decremented at the call's return | the pin count in the runtime; an unpinned loan is a compile error in the IR (the capability check sees the pin) |
| Arena → GC (transfer) | `OwnedSeamBuf` crosses by COPYING the bytes into a GC-allocated opaque variant at the boundary — the arena's bytes never join the GC heap | the marshaler; zero-copy is impossible here by definition (different allocators) and the spec says so instead of pretending |
| Arena → Arena | the block-pool index in shared memory (BACKENDS-PLAN §2's atomic transfer); both arenas agree on the pool's lifetime — the POOL outlives both calls, declared in the Bluefile | the pool's capability entry; a zone without the pool capability cannot receive transfers |
| GC → GC | plain Arc semantics — the seam is transparent (same allocator both sides) | no machinery; the fast path |
| Static → anything | static buffers are read-only loans with unbounded-but-finite lifetime (the packet/frame dies with its capture) | the receiver's fuel counter bounds the read |

**The one rule that makes all of it sound: a borrowed loan never
outlives its grantor's pinned scope, and an OwnedSeamBuf is always a
COPY at a regime boundary.** Zero-copy happens only inside one regime
(arena→arena through the shared pool, UMA GPU, same-allocator GC). The
spec does not pretend cross-allocator zero-copy is possible.

### 7.3 GC integration across the seam (the honest hard part)

The GC regime's seam buffer is opaque to the GC (a byte-backed variant —
no interior blue pointers, the DAG law guarantees no pointers INTO the
buffer). Consequences, each designed rather than hoped:

- **No seam buffer is ever scanned** by the GC — the opaque variant is a
  leaf. Cycle collection cannot free or relocate it; the pin count is the
  only lifetime coupling.
- **Relocation**: if blue's GC ever moves objects (it does not today —
  Arc), a moved seam buffer must fix up NOTHING because the buffer's
  interior is relative-offset only; the opaque variant's base pointer
  updates once, and native zones holding a LOAN of a moved buffer are
  forbidden by the pin rule (loans pin; pinned objects don't move).
- **Panics mid-call**: the arena's drop is guaranteed by the call frame
  (arena-per-call, dropped in the `ensure` clause) — a panicking callee
  leaks nothing; an OwnedSeamBuf already transferred stays transferred.

### 7.4 Defaults (wise, so nothing is configured until it matters)

- Zones default to their architecture's natural regime: hosted→GC,
  native→Arena, kernel/GPU→Static. `blueshift` changes nothing unless the
  Bluefile says so.
- Calls default to BORROWED loans; OwnedSeamBuf is opt-in per function in
  the IR (the `owns` annotation) — the zero-cost path is the default.
- Escapes to the GC default to COPY (the only sound option); zero-copy
  escapes require the shared pool, declared and capability-gated.

### 7.5 The academic foundations — inventing nothing

Every rule in §7 maps to a published, proven system. This is the merge,
named, so the design is a composition of known-sound mechanisms:

| §7 rule | Academic source | What it proves |
|---|---|---|
| Arena regime, arena-per-call | **Tofte & Talpin, "Region-Based Memory Management"** (Information & Computation 1997; POPL 1997) — regions are stacks of blocks allocated and freed as a whole, with a **type-and-effect system inferring lifetimes statically**; the ML Kit compiler is its industrial form. Crary/Walker/Morrisett 1999 recast it as a calculus of **capabilities** with explicit deallocation | a loan lives exactly as long as its region frame, PROVEN by the type system — our arena frame + ensure-drop is the same mechanism, minus inference (blueshift declares the region instead of inferring it) |
| Borrowed loan outlives check | **RustBelt** (Jung et al., POPL 2018; lambda-rust in Coq) — the semantic soundness of Rust's borrow discipline; **Polonius** (Matsakis's datalog formulation; the 2026 alpha soundness fix; the arXiv verified-abstract-interpretation implementation) — loan liveness as relations over origins | "a loan never outlives its grantor" is the Rust borrow rule restated; RustBelt proves loans sound when the grantor's allocation is stable, and Polonius's origin-relations are what the IR's lifetime declarations become |
| OwnedSeamBuf transfer | **Wadler, "Linear types can change the world"** (1990) and **Baker, "Lively Linear Lisp"** (1992/1994) — affine values used exactly once, no GC needed for them | an owned buffer moves exactly once across a regime boundary; the type system forbids double-transfer |
| The pin discipline | **JNI critical-section rules** (the JNI spec's own soundness argument: a critical region must not call back into the GC or block) — the industry-standard loan-pinning contract | our pin rule is the JNI rule: while a loan is outstanding the grantor is pinned, and the loan-holder must not call back into the grantor's allocator |
| Non-moving GC makes loans sound without pinning | **std::sync::Arc's allocation stability** (Rust std: the payload does not move while the count > 0) + the ML Kit's **mostly non-moving region GC** — and Elsman 2002, "Typed Regions for Tag-Free GC", which COMBINES regions with partial GC support | today's Arc-backed GC is non-moving: loans are sound with the refcount alone; the pin-count machinery is the migration path to a moving collector, designed now so the soundness story never has a gap |
| Opaque buffers need no GC scanning | the classic object-graph result: opaque data is a LEAF — a collector that scans only blue pointers never touches seam bytes | the DAG law (no cross-seam cycles) plus the opaque variant = the GC's scan cost is zero for seam buffers |

**The invariant to lock in tests** (the knowledge made executable): for
every loan, at loan-drop, the runtime asserts the grantor's allocation is
alive and unmodified at its base (refcount assertion in the GC regime;
arena frame-liveness check in the Arena regime; static buffers exempt).
The test: loans that outlive their grantor are REFUSED loudly at drop
time in a debug build — the soundness theorem asserted on every drop, not
proven once in a paper. Combined with the fault battery (§8), the
lifetime law is enforced by tests the same way S1-S6 enforce the layout.

### 7.5 What blueshift configures (the nexus)

Per zone, in the Bluefile, blueshift sets: the memory regime; the arena
size/bounds; the pool membership (shared arena pools, capability-gated);
the loan policy (borrow-by-default, pin accounting); and the fuel budget.
Blueshift renders ALL of it into the zone's backend configuration — the
morphism's nexus: one declared source, every lifetime decision rendered
per placement, and the ABI matrix proving each rendering against the same
corpus.

## 8. What the verification research changed

- **The 1-byte offset width is restricted by reach**, not offered
  unconditionally — rkyv's RelPtr carries explicit metadata for the same
  reason; blue's layouter does reach analysis instead of runtime metadata.
- **eBPF gets Tier 0 ONLY** — relative-offset chasing is statically
  unprovable to the kernel verifier; the spec says so instead of hoping.
- **GPU zero-copy is UMA-conditional** — Apple Silicon's `.shared`
  storage and the metal-usm pattern are the receipt; discrete GPUs need
  staging copies, and the corpus's GPU rows (when they exist) declare the
  platform.
- **The canonical-form check joins the verifier for signed buffers** —
  closing the re-encoding malleability trap the signing law would
  otherwise open.
- **Cranelift's ABI gaps are respected by design** — the seam never asks
  for struct-argument passing or exotic vector conventions it lacks.

## 9. The proof kernel's trusted lines (Track V, V3)

Rattle counts its trusted lines and publishes the number; so does blue.
The kernel is the checker, not the generator: `blue-lang-ir`'s
`verify.rs`, the code a lowering must satisfy. **176 lines**,
recomputed by `the_trusted_line_count_is_the_kernel_on_disk`, so the
kernel cannot grow silently — a bump is a review, and both move in one
commit. (First cut, 2026-12-18: the goals pass and the lowering are the
generator side — untrusted, because `verify` checks their output.)
