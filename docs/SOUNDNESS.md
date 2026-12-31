---
kind: reference
summary: every goal the prover paid and a run broke, by month, with what it believed and what blue does (generated)
---

# The soundness ledger

Rendered from `gen/watched.b` by `nix run .#regen`.

A **wrong yes** is a goal the prover paid and a run breaks. Each one ever found is a
row here, and its def stays in `gen/watched.b`, where the prover must never pay it
again. How goals are paid: [OBLIGATION-ENGINES.md](OBLIGATION-ENGINES.md).

| Month | Wrong yeses found |
|---|---|
| 2026-12 | 7 |

| # | Found | The goal | What the prover believed | What blue does |
|---|---|---|---|---|
| 1 | 2026-12-30 | nonzero | a comparison is exact | an Int and a float compare as floats, so 2^53 + 1 is at most 2^53 |
| 2 | 2026-12-30 | nonzero | a parameter declared `Int` is one | nothing holds a caller to it when the program runs, so it may be a half |
| 3 | 2026-12-30 | nonzero | two unequal numbers lie one above the other | a NaN is unequal to itself and lies nowhere |
| 4 | 2026-12-30 | nonzero | what is not `empty?` has a length above 0 | the empty string is not `empty?`, and its length is 0 |
| 5 | 2026-12-30 | nonzero | `cons(1, x)` is one longer than `x` | `cons(1, "ab")` holds 2 items |
| 6 | 2026-12-30 | nonempty | what is not `[]` holds an item | nil is not `[]`, and `butlast` of nil raises |
| 7 | 2026-12-31 | nonzero | `else` reads the value `if` gave a name | each branch starts from the names that held before the test |
