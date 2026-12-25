# abi — the ABI conformance harness

Canonical spec: [`docs/BACKENDS-ABI.md`](../docs/BACKENDS-ABI.md). A backend
is a backend because it passes the ABI suite — not because it exists. The
matrix is the product; the backends are its rows.

## Layout

| Path | What it is |
|---|---|
| `backends.b` | the matrix declaration: live rows (B0 tree-walker, B1 tatara VM, B3 WASI, `BLUE_COMPONENT` under `BLUE_WASMTIME`; B4 Cranelift baseline and B7 heapless native on the `blue-heapless` host named by `BLUE_BIN_HEAPLESS`; B5 LLVM baseline on the `blue-native` host named by `BLUE_BIN_NATIVE`, the same build linked to glibc on Linux, loading the libLLVM `BLUE_LIBLLVM` names) and the pending census with reasons |
| `corpus/values.b` | the value battery: every primitive, every composite, nesting to depth 5, unicode edge cases, empty-and-single cases |
| `corpus/programs/` | one `.b` per language feature family (arithmetic, strings, lists, maps, closures, errors, scalars), each with a fixed input and a declared expected receipt; `scalars` is the family the heapless zone admits |
| `corpus/faults.b` | the fault battery generator: deterministic bit flips at declared offsets (0, first byte after the header, middle, last) over each value's flat buffer |
| `run.b` | the harness: runs every row on every live backend through `blue run --door`, reads each door receipt back, differentially compares against B0, writes the matrix |
| `matrix.json` | the committed matrix, written by a fresh `blue run abi/run.b` — never by hand |
| `CHANGELOG.md` | the seam schema's history, rendered by the same run from the shipping catalogue (`crates/blue-seam/src/schema.rs`) — never by hand |

## Running

```
blue run abi/run.b          # print the table, write abi/matrix.json, exit 0 green / 1 red
blue test abi/run.b         # the check: fresh matrix == committed matrix, verdict green
```

B3 and B7 run on binaries the core does not carry. The check gets them from
`checkEnvFor` in `flake.nix`; by hand, name them:

```
BLUE_BIN_HEAPLESS=$(nix build --print-out-paths .#blue-heapless)/bin/blue \
BLUE_COMPONENT=$(nix build --print-out-paths .#blue-component) \
BLUE_WASMTIME=$(nix build --print-out-paths nixpkgs#wasmtime)/bin/wasmtime \
blue run abi/run.b
```

A row whose binary is absent does not execute, and the matrix is red. A
backend declared `native` that answers no call natively is red too.

The check is wired as `checks.abi-conformance` in the root `Bluefile`
(stage `:push`). A divergent or unexecuted row fails it; a backend that
cannot run is a named `:pending` row in `backends.b` with its reason, never
an absent one. The door receipt (`--door-receipt`) is read back on every
row so a run that silently took another evaluator cannot read as executed.

## What is not here yet

The evolution section holds docs/BACKENDS-ABI.md §7: each whole-language
backend emits the battery under the `shipping` (v1) and `overlap-fixture`
(v1 + v2) catalogues, every emitter must agree, and each backend then runs
five consumer cells (`v1→v1+v2`, `v2→v1`, `v2→v1+v2`, `v1+tag10→v1+v2`,
`v3→v1+v2`). A catalogue fault or a retired tag still emitted is red.

S1 and S2 run as the seam rows. S3 runs as the triangles: each ordered
pair of live backends exchanges the value battery as one seam buffer. S5
runs as the walls: each program under `corpus/walls` reaches one capability
and must be refused, by name, on every backend held to `--allow none`. S6 holds for tier-0 types in
`crates/blue-seam/tests/s6_cost.rs`; its report in `blue check` is open.
B2 needs an output channel (F8), B6
needs a seam. A corpus row lands in the same commit as the feature it
covers.
