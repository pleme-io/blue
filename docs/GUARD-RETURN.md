---
kind: explanation
summary: "Guard-clause return, G1 BUILT: `return x` where the parser can rewrite it into if/else, refused where it cannot (B0080), so blue stays one expression per body at no run-time cost"
---

# Guard-clause `return`: the design of record

G1 is built. G2 is in progress. The [Ledger](#ledger) gives the state of each
item. `crates/blue-lang-syntax/src/guard.rs`
lowers a guard `return` in every tree a `parse_program*` door but the
documented one hands out, and raises it back for `blue fmt` from the spans
the lowering keeps. B0080 refuses the rest. The gates are
`crates/blue-lang-runtime/tests/guard_return.rs` (R-lower, R-total,
R-refuse, each red-run), `crates/blue-lang-fmt/tests/guard_return.rs` and
`spec/rows/returns.b`; khipu's `read_statement` is written flat.

Before this, blue had no `return`. A body is one expression, because blue lowers to tatara-lisp, whose
only non-local exit is `throw`/`try`, which `raise`/`rescue` already use. A
general `return` would be an exception per call: slow, and caught by the wrong
`rescue`. Without it, a reader with several early exits nests: khipu's
`read_statement` (2026-11-06) is four lambdas inside `then(...)`, where guard
clauses would be five flat lines.

## The rule

`return x` is a statement allowed where the parser can rewrite it into
`if`/`else`, and nowhere else.

```text
def read(cs)                       def read(cs)
  s = node(cs)                       s = node(cs)
  if s.why                           if s.why
    return s                           s
  end                    lowers to   else
  p = node(cs, s.i)                    p = node(cs, s.i)
  ok(s, p)                             ok(s, p)
end                                  end
                                   end
```

- **Allowed:** a `return` as the last statement of a branch of an `if`,
  `elsif`, `else` or `case` arm, where every enclosing form up to the
  function body is a statement sequence or one of those branches. The rest of
  the sequence after the `if` becomes the `else`.
- **Refused, with a named rule:** a `return` inside a lambda (whose function
  would it leave?), inside a loop form, inside an argument, or at the top
  level of a file. The refusal names the form that blocks it.
- **Free of cost:** the rewrite happens before lowering, so the evaluator,
  the VM, `def_hash` and the shape hashes see only `if`/`else`. Two programs
  that differ only by a guard `return` versus the nested `if` have the same
  `def_hash`.
- **Additive:** nested `if`/`else` stays valid; `blue fmt` keeps the form a
  file used. One `return` is not kept: one that changes nothing, ending the
  body's last statement, formats as its value, so a bare `return` there is
  written `nil`. A bare `return` that is the whole `else` of an `if` is kept
  even there, because its value form, `else nil`, is written as no `else`
  (B0035), which is another tree. A `case` has no such exception: its
  missing `else` is `else nil`, so a bare `return` that is its whole `else`
  at the end of the body is written as no `else`. The formatter reads the spans the source wrote
  (`try_op::narrow`), and a rendering that lowers to another tree is refused
  (`FormatError::ChangedMeaning`), so no door writes it: `blue fmt --write`
  and `blue fmt --check` exit 1 and name the definition, and `blue run` and
  `blue check --fix` keep the file as written and say so (`blue: FILE is
  kept as written`).
- **Not yet refused:** code after a statement whose every branch returns
  never runs, and the lowering drops it without a word, so `blue fmt`
  deletes it. Code after a `return` in the same sequence is already a parse
  error.
- **Not yet placed:** a `return` inside a `begin`/`rescue` block (a def body
  with `rescue` clauses included) is refused; lowering it into the protected
  body is a G2 question.

## `?`: a refusal that flows

`x = f(y)?` (and `f(y)?` alone, and `[a, b] = f(y)?`) is written as a guard
`return` and lowered by `crates/blue-lang-syntax/src/try_op.rs` before this
rewrite runs:

```text
x = f(y)?        try-subject = f(y)
                 if blue-try-refused?(try-subject)
                   return try-subject
                 end
                 x = blue-try-value(try-subject)
```

`?` reads a kyohi result (the declared union `yes(value) | no(refusal)`, or
the legacy map whose `:ok` is `true` or `false`) or a umu option: a refusal
or a none returns at once; `yes(v)`, `{ok: true, value: v}` and `some(v)`
give `v`; any other value raises :usage ([`ABSENCE.md`](ABSENCE.md) §0). The same placement rule
holds: a `?` in an argument, a lambda or at the top level is a parse error.
Rows: `spec/rows/refusals.b`; tests: `crates/blue-lang-runtime/tests/refusals.rs`.

## Gates

| Gate | Proves | Red run |
|---|---|---|
| R-lower | a guard `return` and its nested `if` lower to the same tree and the same `def_hash` | lower the `return` to `throw` |
| R-refuse | each refused position gives its rule code and names the blocking form | allow `return` in a lambda |
| R-total | a function whose branches all `return` still has a value on every path | drop the implicit `else` |

## Phases

| # | Deliverable | Exit |
|---|---|---|
| G1 | parser rewrite and the refusal rule, with the three gates | `read_statement` in khipu is written flat |
| G2 | `blue fmt` and the language server show the guard form; the tree-sitter grammar knows `return` | editors highlight it |

## Ledger

✅ built and tested · ⏳ in progress · ❌ not built

| Item | State | What makes it true |
|---|---|---|
| G1: a guard `return` lowered to `if`/`else` | ✅ built | `crates/blue-lang-syntax/src/guard.rs`; `crates/blue-lang-runtime/tests/guard_return.rs`: `a_guard_and_its_nested_if_are_one_program` (R-lower), `every_path_has_a_value_when_every_branch_returns` (R-total); `spec/rows/returns.b`. The lowering has no run-time cost. |
| G1: B0080 refuses a `return` the rewrite cannot place | ✅ built | `a_return_the_rewrite_cannot_place_is_refused_by_name`, `code_after_a_return_never_runs_and_is_a_parse_error` (R-refuse). |
| G1: `blue fmt` keeps the guard as written | ✅ built | `crates/blue-lang-fmt/tests/guard_return.rs`: `a_guard_formats_as_written_from_either_tree`, and `every_guard_shape_formats_as_written`, 24540 generated bodies: a guard `return`, a bare `return`, a `nil`, `x = f(y)?` and `f(y)?` in `if`, `elsif`, `else` and `case` arms, nested in a branch or in the body's last statement, with no code after them, with code after them, with only a `nil` or a bare `return` after them, and in the body's last `if` whose whole `else` is a bare `return`; `spec/rows/returns.b` and `spec/rows/refusals.b`: the `nested_guards`, `nil_after_guard` and `bare_after_guard` rows run `blue fmt`, `blue check --fix` and `blue run` on guards and `?` in a branch that more code follows, and on a guard whose only continuation is a `nil` or a bare `return`; the `bare_ends_the_body` and `guard_beside_bare_else` rows run `blue fmt` and `blue run` only. |
| G1: code after a statement whose every branch returns is refused | ❌ not built | An `if` whose `then` and `else` both `return`, followed by `:after`, passes `blue check`, and `blue fmt` writes it without `:after`. Done when the lowering refuses that code as `code_after_a_return_never_runs_and_is_a_parse_error` refuses code after a `return`. |
| G1: no door writes a rendering that changes what the file means | ✅ built | `blue_lang_fmt::keeps_meaning`, checked by every formatter door before it answers: `the_meaning_law_refuses_the_rendering_that_dropped_both_returns`; `crates/blue-lang-pkg/tests/format_doors.rs`: `every_write_door_keeps_each_definitions_def_hash`; a refused rendering keeps the file as written at the surface stage as at the resolved one: `crates/blue-lang-pkg/src/canonical.rs`: `a_rendering_that_changes_meaning_keeps_the_entry_as_written`. |
| G1: a rendering that changes one definition keeps only that definition as written | ❌ not built | `keeps_meaning` names each definition whose rendering lowers to another tree, but a door keeps or refuses the whole file, so that one definition stops the formatting of every other definition in the file. Done when a door formats every other definition and keeps only the named ones as written. |
| `?`: a refusal that flows | ✅ built | `crates/blue-lang-syntax/src/try_op.rs`; `spec/rows/refusals.b`; `crates/blue-lang-runtime/tests/refusals.rs`. |
| G2: the tree-sitter grammar knows `return` | ✅ built | `return` in `tree-sitter-blue/grammar.js`; `@keyword.return` in `tree-sitter-blue/queries/highlights.scm`. |
| G2: the language server shows the guard form | ❌ not built | `crates/blue-lang-lsp/src` has no `return` handling of its own. |
| G2: a `return` inside `begin`/`rescue` | ❌ not built | The parser refuses it today. Done when it lowers into the protected body. |
