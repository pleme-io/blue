---
kind: reference
summary: "the traps that cost the most when writing blue, each with its examples: the detail behind the agent guide's trap list"
---

# TRAPS — the traps that cost the most

Parent: [the agent guide](agents.md), which lists these traps by name.

A trap that says what an expression is, or that it raises, states a runtime
fact: the markdown-laws check holds it to the spec row whose program is that
expression, and conformance runs the row on every evaluator.

- **`nil` is not `[]`, and not a list** (okite D0004, D0010). `nil == []` is
  false, `list?(nil)` is false and `length(nil)` raises. Use retsu's `size`,
  `first`, `rest`, `is_empty`, which accept both. The built-in `first([])`
  raises; retsu's answers nil.
- **`/` never truncates.** `7 / 2` is 3.5, while `6 / 2` stays the Int 3.
  Integer division is `floor(a / b)`. `%` is Euclidean: `-7 % 3` is 2.
- **`==` is structural** (`equal?`): strings, lists and maps compare by
  content, and `4 == 4.0`. `<` takes numbers only; order text with
  `compare(a, b)`.
- **Argument order is Lisp's.** `map(f, xs)`, `filter(f, xs)`,
  `reduce(f, init, xs)`, `take(n, xs)`, but `join(xs, sep)` and
  `split(s, sep)`. A pipe `xs |> f(a)` is read as `f(xs, a)` and written
  that way (B0028), so `xs |> map(f)` is `map(xs, f)` and fails.
- **Brevity is the house style.** A lambda that only forwards its parameters to a `def` of the file is that name (`map(describe, vs)`, B0044, machine-fixed); say it in the fewest tokens that parse to the same tree.
- **No blocks; brackets index.** Write `map((x) -> x * 2, xs)` (inline, one expression), or a broken `fn(x) … end` over several lines; `fn … end` is never on one line, and blue compiles only canonical source. Never
  `xs.map { |x| … }` or `do … end`. `xs[0]` is `nth(0, xs)` and `m[:k]` is `get(m, :k)` (B0066); a key held in a variable is read with `get(m, key)`, since `m[key]` reads a position.
- **Errors are raised and rescued.** `raise(:not_found, "no repo #{name}")`
  raises; `raise(:k, "m", {data: d, cause: e})` attaches data and the error
  it wraps; `raise(e)` raises one again. `x rescue fallback` is the fallback
  when `x` raises. It cannot tell a failure from a value that is nil:
  `json_parse(text) rescue nil` is nil both for text that is not JSON and for
  the document `null`, so where null is a valid document, rescue the error
  itself. A block catches by kind and binds the error:
  `begin … rescue :timeout, :refused as e … rescue e … ensure … end`, and a
  `def` takes the same clauses directly. The error reads as a record:
  `e.kind`, `e.message`, `e.data`, `e.cause`, `e.trace`. A catch-all that
  ignores the error is written `rescue _` (B0038). Retry a flaky step with
  `saishikou::retrying({times: 3, wait_ms: 500}, () -> fetch(url))`.
  A failure travels in one of three channels: an absence (a umu option,
  where a lookup still answers nil), a refusal a caller branches on (a kyohi
  result, `kyohi::ok(v)` or `kyohi::refused(r)`, read with `?`) and a fault
  (a raise). [`docs/ABSENCE.md`](ABSENCE.md) §0 states the model.
- **A named structure is `record point(x, y)`,** at a file's top level:
  `point(1, 2)` or `point({x: 1, y: 2})` constructs one, `point?(v)` tells it
  from any other map, `p.x` reads a field and `point(**p, x: 3)` is an updated
  copy. A missing or unknown field stops at the check stage (B0079), or raises
  `:record` naming it when only the run can see it. A record is a map carrying
  its name: `==` includes the name, `to_s` prints the call, and JSON carries
  name and fields as `"$record": "point(x,y)"`, which `json_read` restores. A
  map whose keys stop matching that, after `assoc` adds one, is a plain map
  (okite D0017).
- **`x.name` reads a field; it is not a call.** It reads a map's key, a
  keyed list (`exec_capture(...)` gives `cap.status`, `cap.stdout`), a
  parsed JSON object (`doc.spec`) or an error's field, and raises naming the
  fields there are when it is absent; `m[:k]` reads one that may be
  absent. Nested JSON that may be missing: `deeta::json_at(doc,
  "spec.items.0.name")`, nil when any step is absent. A call with arguments
  is written `f(x, y)`, and a function held in a field is called
  `(x.f)(y)`. `x.f(y)` reads two ways, so every door refuses it (B0028) and
  names both. `x.nil?` is the nil test on every value, never a
  field: a map's `nil?` key is read `m["nil?"]` or `m[:nil?]`.
- **The entry point is `def main()`.** `blue run FILE` calls it after the
  file's top level; `blue test`, `blue check` and `use` never do, so a file
  is a program and a library at once. No `X_MAIN` variable (B0041).
- **Each bidama is a namespace.** Reach another bidama's definition
  qualified, `kueri::join(a, b)` after `use("kueri")`, or list it,
  `use("retsu", %i[first size])`, then call `first(xs)` bare. Nothing else
  is visible: a name another bidama defines, reached bare without a list, is
  an error (B0012), and `blue migrate FILE` adds the lists. When that name is
  also a builtin, the builtin answers; B0012 then fires only for the
  flat-era names a bidama lists in `legacy_names` (docs/NAMESPACES.md). A bare name is a
  local, else your bidama's own definition, else a listed one, else a
  builtin; `blue::first` names the builtin past a same-named definition. A
  listed name can replace a builtin for your file only: kazu's `max(a, b)`
  takes two numbers, and shuugou's `remove(xs, v)` reverses the built-in's
  order (REFERENCE.md marks each). **Do not prefix** your names (`kz_count`
  is an error, B0013/B0014): callers write `kazu::count`.
- **A map walks in one key order.** `get(m, k)` reads it and `assoc(m, k, v)`
  extends it; `map_entries({b: 2, a: 1})` is `[[:a, 1], [:b, 2]]`: every entry,
  ordered by key and total over every key kind, the order jisho's `keys`,
  `values` and `entries` read. An object `json_parse` gives is a
  `[key, value]` pair list, not a map: read it with `json_get` or deeta, or
  parse with `json_read`, which gives maps.
- **A function with no parameters is called bare** (B0023, `blue explain
  B0023`): `now_ms`, `argv`, `kueri::count_all`, never `now_ms()`. `blue fmt
  --write` rewrites the old spelling and the check stage refuses it. Pass
  such a function as a value with `() -> now_ms`. A local or parameter of
  the same name is its value, never a call. Effects run where the name is
  written: the built-in ones are listed in
  [`docs/REFERENCE.md`](REFERENCE.md), "Called where written bare". Find
  a definition's callers through the resolver (`blue ast --resolved --json
  FILE` lists every reference, `"position": "call"` or `"value"`, and the
  language server's references), never by searching for `name(`: a bare
  call has no parentheses.
- **Output is `write_stdout`.** `println` prints strings with their quotes.
- **Logic is words.** `if ready and not failed`; `&&`, `||` and `!` are read
  and written as `and`, `or` and `not` (B0025). `not` binds tightly:
  `not a == b` is `(not a) == b`, and blue writes the parentheses; the
  comparison you meant is `a != b`.
- **A list spread as arguments is a splat**: `max(*xs)`, `exec_capture(cmd,
  *argv)`; `apply(f, xs)` with `f` a name is written that way (B0042).
- **Names with `-` do not exist in blue.** tatara-lisp's kebab-case words are
  unreachable. A keyword may end in `?` or `!` (`[:pair?]`), as a name may.
- **Deep recursion is refused, not aborted.** A call deeper than the
  call-depth budget (`max_call_depth`) raises an error that `rescue` catches
  (spec rows `fn.deep_recursion` and `fn.deep_recursion.catchable`). Prefer
  `map`, `filter` and `reduce` over hand-written recursion on long lists, and
  `sort_keyed(key, xs)` for sorting.
