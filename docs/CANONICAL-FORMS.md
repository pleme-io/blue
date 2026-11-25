---
kind: reference
summary: every place the surface accepts two spellings, the one blue writes, and the rule that names it
---

# Canonical forms

blue has one way to write each thing. This is the inventory of every place where
the surface accepts two or more spellings of one meaning, the spelling blue
writes, why, which layer of the compiler holds it, and the rule that names it.

## The principles, in order

1. **Readability first.** The canonical spelling is the one a person reading the
   line cold understands fastest: words over symbols where blue offers both,
   the descriptive name over the terse one, no clever shorthand. This decided
   every row marked *readability* below. **Amended 2026-10-27
   (`OPERATORS.md` §2):** universal notation is the readable spelling, so a
   symbol wins for indexing, ranges, membership and a science's own operators,
   when the corpus ranks the shape in its top tier or a discipline blue serves
   spells it that way. A rewrite whose safety needs a type fires only at a
   blueshift rung that knows the type; below it the long form stays canonical.
2. **One tree.** Two spellings of one meaning lower to one AST, so every tool
   (the evaluator, the VM, `def_hash`, the checker, the formatter, the LSP)
   sees one shape. Where two spellings built different trees with the same
   meaning, the parser or the resolver now builds the canonical tree.
3. **Corpus frequency** decides only what the first two leave open, measured
   with the parser over the 240 tracked `.b` files of pleme-io on 2026-10-19
   (blue, nix, arnes, substrate, ola-mundo, blackmatter-akeyless, makoto,
   nupastel), aggregated in DuckDB.

## How a rule is held

Every form below still **parses**: an older program, a model or a Ruby habit is
read and means exactly what it says. What it cannot do is stay in a stored
file:

| door | what happens to a non-canonical spelling |
|---|---|
| `blue fmt --write` | writes the canonical spelling |
| `blue run`, `blue profile`, `blue trace`, `blue test`, `blue bundle` | `blue run`, `blue profile` and `blue trace` format a writable entry in place and say so, and `blue test` and `blue bundle` refuse it naming `blue fmt --write`; `BLUE_LAYOUT=judge` or `BLUE_LAYOUT=rewrite` overrides either. A loaded dependency is compiled as written: its form is judged by its producer (`BLUE_FORM`, `docs/COMPOUNDING.md`) |
| `blue fmt --check`, a bidama's form check | fail naming the file, the rules and the first place |
| `blue check`, the LSP | report each finding with its code; `blue check --fix` applies the fixes |
| a session, `blue eval`, a string | accepted as written: it has no canonical text to hold |

Two doors decide. The **form door** (`pipeline::form_diagnostics`) compares a
file with its canonical rendering; the parser records which accepted spelling
explains each difference (`blue_lang_syntax::spelling`). The **check stage**
holds what only resolution knows (a builtin's other name, a zero-parameter call)
and the refusals. `blue explain CODE` prints each row.

## The inventory

| written | canonical | why | layer | rule | fix |
|---|---|---|---|---|---|
| `a && b`, `a \|\| b`, `!x`, `∧ ∨ ¬` | `a and b`, `a or b`, `not x` | readability: read aloud without a lookup; `!` vanishes beside a name. Corpus: 676 `&&`, 333 `\|\|`, 208 `!` | parser (one tree) | B0025 | autofix |
| `unless c` | `if not c` | readability: one conditional keyword; `unless … else` reads backwards. Corpus: 0 | parser | B0026 | autofix |
| `else` holding only `if … end` | `elsif` | one tree; a flat chain, one `end`. Corpus: 2 | parser, formatter | B0027 | autofix (kept when a comment sits beside the inner `if`) |
| `x \|> f(y)` | `f(x, y)` | one tree; the function named first, a recursive call reads forwards. `x.f(y)` reads two ways, `f(x, y)` or `(x.f)(y)`, so it is refused in every door and names both, with no fix (ROADMAP R27). Corpus: 0, 0 | parser | B0028 | autofix (the pipe) |
| `{:a => 1}` | `{a: 1}` | one tree; reads as a field. Corpus: 0 (244 rockets with other keys stay) | parser | B0029 | autofix |
| `def f`, `fn … end` | `def f()`, `() -> …`, `fn() … end` | one tree; the definition says it takes nothing | parser | B0030 | autofix |
| `not(x)`, `and(a, b)`, `mod(a, b)`, `equal?(a, b)`, `list(…)`, `define(x, v)`, `0 - x`, `≠ ≤ ≥ × ÷ − ≡` | `not x`, `a and b`, `a % b`, `a == b`, `[…]`, `x = v`, `-x`, the ASCII operator | one tree; readability: the operator a reader can type | parser | B0031 | autofix |
| `[1, 2,]`, `f(a,)`, `{a: 1,}`, `def f(a,)` | no trailing comma | was a parse error; now read and dropped, because models write it | parser | B0032 | autofix |
| `1000000`, `1_000`, `1e3`, `0.000000001`, `1.5e307` written out, a raw control or invisible character in a string | `1_000_000`, `1000`, `1000.0`, `1.0e-9`, `1.5e307`, `"\u{1b}"` | readability: six or more digits grouped by threes; a Float from 1e-7 up to 1e21 is its decimal, and one past either end keeps its exponent, where ECMAScript's `Number::toString` keeps it, since its decimal pads zeros past the 17 digits an f64 holds (`1.5e307` was 308 columns of digits, past the formatter's width); a character a reader cannot see is never in source (the formatter used to write a raw ESC byte). Corpus: 153 integers of 6+ digits, 6 raw control characters, 35 Floats past either end of the decimal range in 7 bidamas (2026-11-20) | formatter | B0033 | autofix |
| `not (a == b)`, `not (a != b)` | `a != b`, `a == b` | readability: one comparison; identical by okite D0002. Corpus: 9 | parser (builds `not=`) | B0034 | autofix |
| `{name: name}`, `{:name => name}` | `{name:}` | a label with no value takes the variable of the same name, so a map built from locals names each one once; `{name:, size: 3}` mixes with explicit values. Corpus: 201 entries in 33 files of blue (2026-10-22), 46 files rewritten | parser (reads `{name:}`, notes the long form) | B0046, B0029 | autofix |
| `"#{a}\n#{b}"`, `"done\n"`, `"\n"`: a `\n` escape in a string | `join_lines([a, b])`, `unlines(["done"])`, `line_break` | readability: a line break is seen, not counted in escapes; `join_lines` renders each element as interpolation does, so the text is the same (a differential of the old and new binaries, 2026-10-27, byte-identical). A string inside `quote` is data and keeps its escape; `@doc` example text is not rewritten. Corpus: 95 files of blue rewritten (2026-10-27) | parser (one tree) | B0065 | autofix |
| `get(m, :k)`, `get(m, "k")`, `nth(i, xs)`, `nth(0, xs)` | `m[:k]`, `m["k"]`, `xs[i]`, `xs[0]` | universal notation (principle 1, amended): indexing is read without a lookup. One tree: a keyword or string literal key is `get`, any other key `nth`, so a missing key and a position past either end are nil as before. `m.k` is not used for `get`: measured 2026-10-27, `blue-field` raises on a missing field (`errors.rs` `field`), `get` answers nil. A computed map key stays `get(m, k)`. Every bidama's tests byte-identical before and after (77 of 78; tsuiseki differs only in span timestamps and ids). Corpus: 101 files rewritten | parser (one tree) | B0066 | autofix |
| `nil?(x)`, `x == nil`, `nil == x`; `nil != x` | `x.nil?`; `x != nil` | readability: the test reads as a question put to the value, and one spelling replaces three. `x != nil` and `not x.nil?` stay: the opposite test is its own tree, and `nil != x` is read and written `x != nil`, the subject first as in `x.nil?` (2026-11-25; corpus: 1 site, in okite). Each form answers the same on every input class (`blue eval`, 2026-10-23), a map holding a `nil?` key among them (2026-11-25, ROADMAP R14): `.nil?` is never a field, and that key is read `m["nil?"]` or `m[:nil?]`. Corpus: 7 `nil?`, the `== nil` tests of every bidama | parser (builds the field read), resolution (`nil?(x)`) | B0047 | autofix |
| `test "n", {target: f, satisfies: %i[nist_cm_7 nist_ac_6]}` | `test "n", {satisfies: %i[nist_ac_6 nist_cm_7], target: f}` | one tree: a declaration is a set of controls and one target, so the parser builds one order, and the test's `def_hash` and `blue query` see one shape. The map is the options' own literal (a call takes no bare entries without `**`, spec row `maps.spread.call.entries_need_a_spread`), as `virtualize(cap, {using: …})` takes settings. Corpus: 0 (new, 2026-10-30) | parser (builds the order) | B0068 | autofix |
| `if c … else nil end`, an empty `else`; the same `else` of a `case` whose arms compare values | `if c … end`, a `case` with no `else` | an `if` that fails, or a `case` no arm matches, is already nil. Corpus: 85 | parser (drops the branch) | B0035 | autofix (kept when the `else` holds a comment, or is the rest of arms that test a shape, `when rect?` or `when circle(r)`, which B0081 counts) |
| `car`, `cdr`, `next`, `modulo`, `rem`, `bool?`, `comp`, `foldl`, `some?(x)`, `error_kind(e)`, `error_message(e)` | `first`, `rest`, `rest`, `a % b`, `a % b`, `boolean?`, `compose`, `reduce`, `x != nil`, `e.kind`, `e.message` | readability: the name a reader without Lisp knows; `some?` reads as "some element". Each pair measured equal on every input class (`blue eval`, 2026-10-19). Corpus: 2 `car`, 12 `cdr`, 34 `modulo`, 13 `foldl`, 2 `bool?`, 7 `nil?` | resolution | B0036 | autofix; writes `blue::first` where a listed import shadows the bare name |
| `when(c, x, …)`, `comment(…)`, `lambda(…)` | `if c … end`, a `#` line, `(x) -> …` or `fn(x) … end` | one spelling per form: REFERENCE's Forms table already named each as another form's spelling, yet all three survived `blue fmt` side by side with it (audit surface-11). Corpus: 1 `when(`, 1 `comment(`, both spec rows that cover the builtin (2026-11-30) | resolution (`when`, `comment`), parser (`lambda`) | B0036, B0103, B0006 | autofix for `when`; `comment` names the `#` line, since only the author knows where a note belongs; `lambda(…)` is refused naming the arrow |
| `throw(error(k, m))`, `throw(x)`, `try(x, catch(e(), h))`, `begin … end` as a whole `def` body, `rescue :type-mismatch` | `raise(k, m)`, `raise(x)`, `x rescue h` or `begin … rescue e … end`, the clauses on the `def`, `rescue :type_mismatch` | readability: one step to raise, a block that reads like Ruby's, the error a readable record. A kind is snake case, because a keyword cannot hold `-`: the catch binds every runtime fault under its snake-case kind, and the hyphenated spelling the runtime once printed (`rescue :type-mismatch` parsed as `rescue :type` and a body `-mismatch`) is read as one kind when its parts touch. Corpus: 92 `throw(error(`, 178 `throw(`, 212 `try(`, 0 hyphenated kinds (2026-11-25) | resolution (`throw`), parser (`try`, `begin`, the hyphenated kind) | B0037 | autofix |
| `apply(f, a, xs)` with `f` a name | `f(a, *xs)` | one tree; the call keeps its shape. Corpus: 41 | parser, formatter | B0042 | autofix |
| `(x) -> f(x)` with `f` a `def` of the file taking exactly those parameters | `f` | one function, the shorter name; `fn … end` on one line is B0024 | check stage | B0044 | autofix |
| `to_s(to_s(x))`, `string(trim(x))`, `to_int(to_int!(x))`, `to_float(sqrt(x))`, `trim(trim(x))`, `to_s("a")`: a conversion whose argument is a builtin call that already returns the kind it leaves alone, or a literal of that kind | the argument itself | the chain does nothing; one table, `blue_lang_check::chains::RULES`, read by the check stage, the formatter and the evaluator, each row carrying an okite law (D0013). `to_int(to_int(x))`, `to_float(to_float(x))` and `upcase(downcase(x))` stay: they change values. A local or definition named like the builtin is never rewritten | check stage, evaluator | B0045 | autofix |
| `if getenv("X_MAIN", "") == "1" … f … end` | `def main()`, called by `blue run` | one entry-point convention; no environment variable. Corpus: 8 | check stage | B0041 | autofix where the guard calls one zero-parameter function used nowhere else; refused otherwise |
| `ro_resolve_argv`, `ro_patch_argv`, `ro_main` in a program | `resolve_argv`, `patch_argv`, `main` | the file is the namespace; a prefix repeats it. Corpus: the nix programs and the `gen/` generators | check stage | B0043 | autofix where no stripped name is already used in the file or reserved; refused otherwise (a bidama's prefix is B0013/B0014) |
| `rescue e` with an empty or `nil` handler | `rescue _` and `nil`, or `x rescue nil` | silence must be visible | check stage | B0038 | refused |
| two tests with one name | distinct names | a failure must say which test | check stage | B0039 | refused |
| `retryCount` | `retry_count` | readability: one case for names. Corpus: 1 | check stage | B0040 | refused (a name is its callers' too) |
| whitespace, indentation, width 80, blank lines, redundant parentheses, a call whose one argument is a literal broken over lines | `blue fmt`'s layout | one layout; a short call stays on its line | formatter | B0024 | autofix |
| a script's line 1 with `--allow filesystem,process`, `--allow host process` or `--allow=kernel-bpf` | `--allow filesystem --allow process`, `--allow host --allow process`, `--allow kernel_bpf` | one grammar: line 1 is read as `blue` reads its own command line, one capability per `--allow`, in the spelling every door reads (`blue run --help` lists them); a list is never read as a list: a door that formats the file rewrites a writable one first, and a read-only file and `./FILE` are refused until it is rewritten (SAFETY.md §6, "listed"). A word from `#` on is a comment, as `env -S` reads it, and is kept as written; a word blue cannot spell (`--allow :`, `--allow --quiet`) is kept as written too, and a door that reads line 1 refuses it. Fleet: 5 scripts carried a list, 4 space lists in televisao and 1 comma list in blackmatter-claude (2026-11-25) | formatter (`blue_lang_syntax::shebang`) | B0024 | autofix |
| `name()` for a zero-parameter function | `name` | (shipped in v0.0.74) | resolution | B0023 | autofix |
| a `use` out of order, twice, or unread | sorted, once, read | (shipped) | check stage | B0015, B0016 | list sort and `use` form order: autofix; unused: refused |
| a bare name reached only through a bidama another `use` loaded; `retsu::first` with no `use("retsu")` | `use("retsu", %i[first last])` added in package order; `use("retsu")` added | the file says what it reads | check stage | B0012, B0010 | autofix in a script (a bidama's Bluefile `needs` is the author's) |
| `blue::name` where the bare name is the builtin | `name` | (shipped) | resolution | B0018 | autofix |
| a `#` comment block documenting a `def`; a heredoc indented, with trailing spaces or edge blank lines; a blank line between `@doc` and its `def` | `@doc """` … `"""` at column 0 directly above the `def`; `@moduledoc` as the file's first form | documentation is a typed child of the definition, not a comment: it is in the tree, in `def_hash`, and its `expr #=> value` lines run as tests. The text is data (no escapes, no interpolation); its indentation is presentation, stripped at lex time. Corpus: 0 `@doc` before 2026-10-24 | parser (lexes the heredoc, builds `blue-doc`), formatter | B0024; B0056 lifts the `#` line | autofix |

## New forms these rules write

- **Logic words**: `and`, `or`, `not` are reserved. `not` binds as `!` did
  (tightly), and a negation that is an operand of a comparison or arithmetic is
  written `(not a) == b`.
- **Errors**: `raise(:kind, "message")`, `raise(:kind, "message", {data: d, cause: e})`,
  `raise(e)`. `x rescue fallback` binds loosest of all, below `|>`. A block:
  `begin … rescue :a, :b as e … rescue e … ensure … end`; a `def` takes the same
  clauses directly. An uncaught error prints `kind: message`, every cause, and
  the stack, and exits 1. The error value's fields: `e.kind`, `e.message`,
  `e.data`, `e.cause`, `e.trace` (the raise site, `file:line`); `"#{e}"` is
  `kind: message (at file:line)`.
- **Declared records**: `record point(x, y: Int)` at a file's top level is the
  one spelling of a named structure; `struct` and `class` before a name are parse
  errors naming it. By name is the map a call already takes, `point({x: 1, y: 2})`,
  and an update is the spread a call already takes, `point(**p, x: 3)`, so the
  form adds no second call spelling (okite D0017, B0079).
- **Declared unions**: `union shape = circle(r: Float) | rect(w: Float, h: Float)`
  at a file's top level is the one spelling of a closed set of records; each arm
  is a record, and `shape?` is true for any arm. A short one is one line; one
  past the width puts each arm on its own line, every arm after the first
  starting `| `. A `case` over its arms names every arm or has an `else` (B0081).
- **Records**: `x.name` without parentheses reads a field: a map's keyword or
  string key, a keyed list (`exec_capture`'s `[[:status, n], …]`, a parsed JSON
  object), or an error's field. A missing field raises naming the fields there
  are; `m[:k]` reads a field that may be absent.
- **Splat**: `f(a, *xs)`, the list last.
- **Entry point**: `def main()`, called by `blue run` and by nothing else.
- **Test declarations**: `test "n", {satisfies: [:nist_ac_6], target: parse_token}`
  lowers to `(deftest "n" (blue-test-meta (hash-map :satisfies (list
  :nist_ac_6) :target parse_token)) body)`: the map literal's own tree under
  a head only the harness binds, so the declaration is data the harness, the
  check stage and `blue query` read, and the target is a reference the
  resolver names (`%root/parse_token`) and never calls. A control is a
  catalog keyword (`blue_lang_check::controls::oscal_id`, B0069).
- **Breach assertions**: `assert_panics expr` lowers to `(blue-assert-panics
  'expr (lambda () expr))`, `assert`'s shape plus the function the harness
  moves into a child held to a pure frame. One spelling: `assert_panics(expr)`
  is the same tree, its parentheses only grouping (B0024).
- **Libraries**: `deeta::json_at(doc, "spec.items.0.name")`, nil when any step
  is absent; `saishikou::retrying({times: 3, wait_ms: 500, on: [:timeout]}, () -> fetch(url))`.

## Considered and not made rules

| forms | decision | why |
|---|---|---|
| `"a" + x` vs interpolation | no second form | `+` is numbers only; `"a#{x}"` is the one spelling |
| `concat(a, b)` vs `"#{a}#{b}"` | both stay | different trees (222 calls); a literal `#{` is written `"#\u{7b}"`, as the formatter prints it (B0033) |
| `:sym` vs `"sym"` | both stay | different values |
| `x == true` vs `x` | both stay | different meanings under truthiness (2,479 in tests) |
| `eq?` vs `==`, `null?` vs `empty?`, `length` vs `count`, `some` vs `any?` | both stay | different answers on some input (`eq?` is identity; `null?("")`; `length(nil)` raises; `some` answers nil) |
| `count(x) == 0` vs `empty?(x)` | both stay | `count` raises where `empty?` answers; a rewrite would change a failure into a value |
| `if not c a else b end` vs `if c b else a end` | both stay | branch order is the author's emphasis, and swapping it moves comments |
| pipelines | call form | the tree does not remember the spelling; a pipeline rendering for long data-first chains needs a shape detector and is a formatter version bump |
| `def f()` vs `def f` | `def f()` | the definition says it takes nothing; only the call is bare |
| unused locals and parameters | B0002 stays a warning | renaming in flight would rename a parameter the author is about to use |
| `do`/braces blocks, `;` | one form already | refused by the parser with the canonical spelling named |
| `return` | a guard `return` only | the parser lowers a guard `return` to `if`/`else` and refuses any other place (B0080, [`GUARD-RETURN.md`](GUARD-RETURN.md)) |
| a typed `raise :kind, "m"` keyword form | `raise(…)` call | blue has no paren-less calls; one call grammar |
| Result values and a `?` operator | `?` on a kyohi result or a umu option | a fault stays a raise; a refusal is a kyohi result and an absence a umu option, and `x = f(y)?` returns a refusal or a none through a guard `return` ([`ABSENCE.md`](ABSENCE.md) §0, [`GUARD-RETURN.md`](GUARD-RETURN.md)) |
| retry as syntax (`retry`) | a bidama, `saishikou` | a bounded helper says its bound; a keyword hides a loop |
| a warning for rescuing a kind nothing raises | not built | no analysis can know which kinds a call raises |
| `test "n" satisfies: …` without braces, or `@satisfies` above a test | the map after a comma | a call takes no bare entries without `**`, and an attribute is a second form to read for one test; the map is the literal the house already passes settings in |
| a block `assert_panics … end` | `assert_panics expr` | `assert`'s shape; several statements are a function, called |
