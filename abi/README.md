# abi — the ABI conformance harness

Canonical spec: [`docs/BACKENDS-ABI.md`](../docs/BACKENDS-ABI.md). A backend
is a backend because it passes the ABI suite — not because it exists. The
matrix is the product; the backends are its rows.

## Layout

| Path | What it is |
|---|---|
| `backends.b` | the matrix declaration: live rows (B0 tree-walker, B1 tatara VM, B7 heapless native on the `blue-heapless` host, named by `BLUE_BIN_HEAPLESS`) and the pending census with reasons |
| `corpus/values.b` | the value battery: every primitive, every composite, nesting to depth 5, unicode edge cases, empty-and-single cases |
| `corpus/programs/` | one `.b` per language feature family (arithmetic, strings, lists, maps, closures, errors, scalars), each with a fixed input and a declared expected receipt; `scalars` is the family the heapless zone admits |
| `corpus/faults.b` | the fault battery generator: deterministic bit flips at declared offsets (0, first byte after the header, middle, last) over each value's flat buffer |
| `run.b` | the harness: runs every row on every live backend through `blue run --door`, reads each door receipt back, differentially compares against B0, writes the matrix |
| `matrix.json` | the committed matrix, written by a fresh `blue run abi/run.b` — never by hand |

## Running

```
blue run abi/run.b          # print the table, write abi/matrix.json, exit 0 green / 1 red
blue test abi/run.b         # the check: fresh matrix == committed matrix, verdict green
```

The check is wired as `checks.abi-conformance` in the root `Bluefile`
(stage `:push`). A divergent or unexecuted row fails it; a backend that
cannot run is a named `:pending` row in `backends.b` with its reason, never
an absent one. The door receipt (`--door-receipt`) is read back on every
row so a run that silently took another evaluator cannot read as executed.

## What is not here yet

The seam properties S1/S2/S6 (round-trip, verifier soundness, cost
honesty) need `blue-seam` — gap G39, Track A2. Until it exists the fault
battery locks its generator's contract (deterministic, declared offsets,
every variant differs from its source) over the JSON rendering as the
stand-in flat buffer; the verifier-refuses-every-variant half joins with
the seam. A corpus row lands in the same commit as the feature it covers.
