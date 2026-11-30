<!-- Rendered by hon from docs/agents.md, Bluefile.lock. Edit the sources, then run `nix run .#regen`. -->

# blue — the agent guide

**Cohesion (operator; ROADMAP R21 in [ROADMAP.md](docs/ROADMAP.md)).** The feature freeze of 2026-11-25 was lifted on 2026-11-30: feature tracks run beside the cohesion waves of [COHESION.md](docs/COHESION.md), which continue until its §8 exit criteria hold. A new meaning lands only through the concept merge of COHESION.md §10.2: no word has it yet (`blue arika word`, `blue arika like`), and it becomes a row in the one table that owns its concern, never a second table.

No `pending-shikumi:` — M2 closed 2026-09-29. `BlueConfig`
(`crates/blue-lang-cli/src/config.rs`) implements `shikumi::TieredConfig` with
eight bounds and resources, each with a shipped overridable default: `solver_max_steps`,
`max_expr_depth`, the execution budget as `max_call_depth` and
`max_steps` (depth defaults to tatara-lisp-eval's `DEFAULT_MAX_DEPTH`, steps to
unbounded, since a default step bound would end runs that work today), and
live bytes as `max_alloc_bytes` (unbounded, for `blue run` and `blue test`)
and `guest_max_alloc_bytes` (1 GiB, for sessions, live evaluation, project
rules and Bluefiles; `crates/blue-lang-runtime/src/memory.rs`), all applied to every
interpreter through `blue_lang_runtime::set_execution_bounds`, and
`flash_bytes_per_second`, the rate the host holds one wire's Flash channel to
(16 KiB/s, applied through `blue_lang_runtime::wire::set_flash_rate`), and
`schedulers`, the threads `blue run` runs processes on when the project
declares none (1, applied through `blue_lang_proc::node::set_schedulers`).
`flake.nix` carries the module trio that deploys them, and `blue config <tier>`
is the operator surface.

The M1 waiver this replaced, and why two of its three knobs are settled against configuration, is in [LESSONS.md](docs/LESSONS.md), "Bounds, never preferences".

pending-tela: not a frontend app; blue hosts the frontend framework that
retargets Tela (`docs/FRONTEND-PLAN.md`). No `pending-urdume:` — blue is a language
workspace, not a Rust service.

A general-purpose language: a Ruby/Elixir surface, a tatara-lisp AST, macros
as term rewriting on that AST, and a Rust runtime. Crates are `blue-lang-*`
(bare `blue` is squatted on crates.io); source extension is `.b`.

This page has two parts. **Writing blue programs** is for anyone who writes
blue. **Changing blue itself** is for implementers of the parser, the runtime
and the nix engine. `AGENTS.md` and `CLAUDE.md` are both rendered from this
page and the `Bluefile`.

## Build and test

These commands come from the Bluefile. Run them from the repository root.

| Command | What it does |
|---|---|
| `nix flake check` | every check the Bluefile declares, and the gates every blue project gets |
| `nix run .#regen` | rewrites every generated file in place |
| `blue lock .` | rewrites `Bluefile.lock` after an edit to the `Bluefile` |
| `blue test abi/run.b` | `checks.abi-conformance` |
| `blue test gen/quality.b` | `checks.catalog-quality` |
| `blue test nix/chart-gate.b` | `checks.chart-gate` |
| `blue test gen/consumers.b` | `checks.consumers` |
| `blue test gen/core-models.b` | `checks.core-models` |
| `blue test gen/docs.b` | `checks.docs` |
| `blue test gen/heni-gate.b` | `checks.heni-mutations` |
| `blue test gen/kernel-compile.b` | `checks.kernel-compile` |
| `blue test gen/kernel-new.b` | `checks.kernel-new` |
| `blue test kernel/run.b` | `checks.kernel-run` |
| `blue test gen/land.b` | `checks.land` |
| `blue test gen/markdown-laws.b` | `checks.markdown-laws` |
| `blue test gen/merge.b` | `checks.merge-driver` |
| `blue test eval/score_test.b` | `checks.model-eval` |
| `blue test gen/mutation-census.b` | `checks.mutation-census` |
| `blue test gen/okite-laws.b` | `checks.okite-laws` |
| `blue test gen/prepush.b` | `checks.prepush` |
| `blue test rules/conventions.b` | `checks.project-rules` |
| `blue test gen/proof.b` | `checks.proof` |
| `blue test gen/purity.b` | `checks.purity-ledger` |
| `blue test gen/regen_test.b` | `checks.regen-untracked` |
| `blue test gen/release.b` | `checks.release` |
| `blue test gen/split.b` | `checks.split` |
| `blue test gen/test-beside.b` | `checks.test-beside-judge` |
| `blue test gen/verb-graph.b` | `checks.verb-graph` |
| `blue test nix/vm-run.b` | `checks.vm-run` |
| `blue test gen/ci.b` | `checks.workflows` |
| `blue test kernel/x86_llvm.b` | `checks.x86-isa-llvm` |

Generated files, never edited by hand: the 40 paths `Bluefile.lock` names under `catalog` and each `generated` entry's `output`.

## Writing blue programs

blue looks like Ruby and Elixir and parses to a tatara-lisp tree that a Rust
runtime executes. There is one formatting and no configuration, and most
of the vocabulary lives in packages called bidamas.

### Start from an example

Copy the closest program in [`docs/EXAMPLES.md`](docs/EXAMPLES.md) and change
it. Every example there runs as a check, so it works as written. Then look up
names in [`docs/REFERENCE.md`](docs/REFERENCE.md) (built-ins, operators,
syntax) and [`bidamas/CATALOG.md`](bidamas/CATALOG.md) (every bidama
definition). Both are generated from the implementation and gated fresh.

Before you write a `def`, ask whether blue already has the word.
`blue arika word NAME` finds a word by name, old spelling or gloss.
`blue arika like FILE[:LINE]` names the word a draft already is: an exact
copy (T0), the same code (T1), or the same code through a wrapper (T2), with
its id and import line ([`docs/ARIKA.md`](docs/ARIKA.md), Phase 1). The
PreToolUse hook says the same before a `.b` write, and B0070
(`blue check --reuse`) says it after. `blue arika find "intent"` ranks words
by what they do, `blue arika uses WORD` names their callers, and
`blue arika ask untested-network` names the definitions that reach the
network with no test.

### A file is a program; a project is one command away

A script needs no structure. `blue new --script tool.b` writes one that opens
with `#!/usr/bin/env -S blue --allow environment` and is executable, so
both of these run it:

```text
blue tool.b a b        ./tool.b a b
```

It can `use` every standard bidama with no Bluefile and no `BLUE_PATH`: they
are compiled into `blue`. Run this way a script prints only what it writes, and
every argument after the file reaches `argv` as given. A subcommand wins over
a file of the same name; `blue ./test` runs the file.

**Safety first is the default posture.** A script states the host
capabilities it needs in its shebang, `#!/usr/bin/env -S blue --allow
filesystem`, one `--allow` each (`none`, `host`, or a capability in snake
case; `blue run --help` lists them), and a name outside them is refused
when the script runs as a program: `blue FILE`, `blue run FILE`, an
installed app and `./FILE` alike (`blue test`, `blue profile` and
`blue trace` do not read line 1 yet). A command-line `--allow` or a Bluefile
`allow` only narrows line 1. A script whose shebang names
no `--allow` reaches no host capability, unless a command-line `--allow` or
a Bluefile holds it.
`BLUE_SCRIPTS=ambient` stops `blue FILE` and `blue run FILE` reading line 1;
`./FILE` still passes its line 1's `--allow` words, and a command-line
`--allow` or a Bluefile `allow` still holds the run. Every
Rust guarantee, the blue gate that matches it and its off switch:
[`docs/SAFETY.md`](docs/SAFETY.md).

When a script outgrows one file, `blue new NAME` starts a project: a Bluefile
with `packages("bidamas")`, its lock, the stub `flake.nix`, the code and tests
in `bidamas/NAME/NAME.b`, and `main.b` calling it. `blue new --bidama NAME`
writes a package alone, inside a distribution's directory.

**A bidama is a leaf:** its own repository, its own lock pinning a released blue and its
dependencies, its own release cadence, gates and blast radius, like a Terragrunt unit. A
change rebuilds and re-tests only its dependents, and the dependency graph stays acyclic. A
new shared bidama starts as a new repository, never as a directory inside blue.

A bidama may be a tree: `use("thing/sub")` loads that level and everything
below it, each by its full path: `thing::sub::waka::x` (B0076).
[`docs/NAMESPACES.md`](docs/NAMESPACES.md#a-bidama-is-a-tree), "A bidama is a tree", has the whole
`use` family and the rules.

`use("pkg")` looks in order: the `packages` roots of the project the file
sits in (the nearest Bluefile above it that declares them) and the packages
root of each `source(name, url, dir)` it declares (the tree its
`Bluefile.lock` pins, once `blue lock` has fetched it), then the roots on
`BLUE_PATH` (your override), then `BLUE_DIST` (the installed distribution the
fleet's `blue` wrapper sets), then the distribution compiled into `blue`. The
project always wins; outside it, a copy whose version is outside the range the
file's `Bluefile.lock` records is skipped and named, never chosen.

### Commands

Every verb with its flags: [`docs/COMMANDS.md`](docs/COMMANDS.md).

| | |
|---|---|
| `blue file.b a b`, `blue run file.b` | run a program (`--allow CAP` holds it; `--receipts DIR`) |
| `blue test file.b` / `check` / `fmt` | test, every rule, the one formatting |
| `blue new NAME` / `watch` | a project, bidama or script; rerun on save |
| `blue eval` / `repl` / `serve` | a pure session, once, interactive, or JSON lines |
| `blue doc NAME` / `explain B0001` / `reference` | a word, a diagnostic code, the language |
| `blue ir FILE` | the checked program as the mid-level IR: modules, postures, typed SSA blocks, seam calls ([`docs/BACKENDS-PLAN.md`](docs/BACKENDS-PLAN.md)) |
| `blue query` / `verbs` | code queries; the verb graph |
| `blue profile` / `trace NAME` | calls and time; one function's calls |
| `blue replay` / `crash` / `receipt verify` | rerun a crash; dump, bisect, immunize; check a receipt |
| `blue bundle` / `image build` / `workload render` / `diff` / `registry render` | appliance, image, Kubernetes objects, drift, registry |

Sessions (`eval`, `repl`, `serve`) are pure: code that reaches the host
(`read_file`, `now_ms`, `exec_capture`, …) is refused as volatile unless the
session was started with `--allow host` (or `--allow filesystem`, and so on);
`--budget STEPS` bounds each evaluation.

A project adds its own check rules, written in blue: `rule("R0001",
"rules/x.b", "def_name")` in its Bluefile names a definition that receives each
top-level form as data and returns findings (`{at: path, message: "…", fix:
tree}`); `blue check` runs it under a pure frame and a step budget, and the
usual `# waive R0001: reason` applies. The shape, the frame and a worked rule:
[`docs/DIAGNOSTICS.md`](docs/DIAGNOSTICS.md), "Project rules"; blue's own are
in [`rules/`](rules).

`run` rewrites a non-canonical file in place before it compiles it, and says
`blue: formatted <file>`; `test` and `check` refuse one, naming
`blue fmt --write`. A checkout's bidamas override
the compiled-in ones from `BLUE_PATH`:
`BLUE_PATH=path/to/blue/bidamas blue test file.b`.

`blue test` is hermetic. It drops the inherited `GIT_DIR`, `GIT_WORK_TREE`
and their kin, so a fixture repository a test makes is its own, and it
refuses a write outside the temporary directory (`TMPDIR`). A file that a
Bluefile `check` names reads only the inputs that check declares, under
`GEN_ROOT`, as `nix flake check` runs it; `blue run` of a `generate` program,
and so `nix run .#regen`, does the same. A check that passes here passes in
the sandbox. The off switches are `BLUE_TEST_ENV=inherit`,
`BLUE_TEST_WRITES=anywhere` and `BLUE_INPUTS=checkout`; a `GEN_ROOT` you set
yourself wins. A test that writes a `.b` file writes it with `write_program`,
which formats it (B0064).

A test that cannot run here says why with `tesuto::skip_for(why)`. `blue test`
prints `SKIP name: why` and counts it apart from a pass; `BLUE_TEST_SKIP=refuse`
makes each skip a failure, for a host where every test must run. A test that
spawns blue opens with `tesuto::needs_blue(self_exe)`: an embedded host has no
blue CLI, and a trailing guard, `if self_exe != nil … end` in any spelling,
passed there with no assertion (blue's project rule R0003 rewrites it).

### One way to write each thing

blue reads every older or borrowed spelling and writes one: `a and b`, `not x`,
`if not c`, `f(x, y)`, `x.field`, `f(a, *xs)`, `raise(:kind, "why")`,
`x rescue fallback`, `def main()`. `blue fmt --write` and `blue check --fix`
rewrite a file to it and name each rule; `blue run` formats its entry in
place; `blue test` and `blue check` never write a file, and refuse naming the
command that fixes it. A loaded dependency compiles as written: its form is
its producer's ([`docs/COMPOUNDING.md`](docs/COMPOUNDING.md)). The rules are the table at the end of
[`docs/REFERENCE.md`](docs/REFERENCE.md) (generated from the registry the
check stage runs); why each spelling won is
[`docs/CANONICAL-FORMS.md`](docs/CANONICAL-FORMS.md). Write the canonical
spelling and nothing is rewritten.

The one spelling is the shortest that stays distinct, and each shorthand is
built from a longer form that also works, so writing the long form is never
wrong: the formatter shortens it. The same holds for the library: one verb per
meaning, and one bidama for each cross-cutting concern (errors and refusals in
`kyohi`, entries and switches in `kousei`, configuration in `settei`). Reach
for that bidama before writing the concern by hand.

Configuration is a core model: a record of knobs grouped by concern, each
`settei::knob(default, annotations)` with its type, bounds and doc.
`settei::settled(app, model)` resolves it: the defaults, then
`~/.config/<app>/<app>.yaml` (or `<APP>_CONFIG`), then `<APP>_<GROUP>__<KEY>`
in the environment, each value read by its knob's type and a bad one refused
for its key alone and warned. `settei::command(app, model, frame, f)` adds the
flags, help and `--explain KEY`. A program that must not start on a broken
setting calls `settei::settled(app, model, {mode: :enforce})`, and every
refusal stops it. Read the result by dotted path, `config.guard.branch`: a
misspelt path raises and names the fields that exist, where `config["branch"]`
returns nil. A program never reads its own settings with `getenv`.
`bidamas/kakehashi/kirikae` is the worked example.
`settei::read(app, defaults)` is the older record form: a plain record of
defaults, every fault refused at once.

Before you name a function, look for its verb: the graph rows in
`bidamas/mokuroku/graph/` (one file per space) and the contract for each verb in
`docs/verbs/contracts.tsv`. A verb that exists is called as `space::verb` with that
contract. A verb that is only a row is the work to do: build it to its contract. A
meaning with no row gets a row first (TSV, then `blue verbs import`), named in plain
English as `read`, `put`, `need` (raises) or `get` (nil), never a `_or` twin of a
raising verb; a default for an absence is `umu::value_or`.
The plan and the waves are `docs/VERB-ROADMAP.md`.

### The traps that cost the most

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
  (a raise). [`docs/ABSENCE.md`](docs/ABSENCE.md) §0 states the model.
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
  [`docs/REFERENCE.md`](docs/REFERENCE.md), "Called where written bare". Find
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

The rest of blue's semantics is Ruby's, except where
[`bidamas/okite/RULES.md`](bidamas/okite/RULES.md) says otherwise.

### Conventions

The formatter settles layout. For the rest, follow the examples: a predicate
you define ends in `?` (okite D0010), names in lower snake_case (B0040),
interpolation over `concat`, `use` forms first and sorted, each listing what
the file reads, and names without a prefix in a bidama (B0013/B0014) or a
program (B0043). Tests go in the same
file, named for the behaviour, with the empty input among the cases.

Tests live beside what they test, and the Bluefile is the pipeline
(`docs/TESTING.md`). A bidama definition no test reaches fails
`checks.test-beside` beyond its package's recorded debt; waive one with
`waive(name, why, until)` in `gen/test-beside.b`, never by deleting the gate.

### Kernel programs

Start at [the first kernel program](docs/tutorial/first-kernel-program.md).
[`docs/KERNEL.md`](docs/KERNEL.md) is the reference: the words, the ledger of what
ran where, and the rules for plo, the shared real kernel. Read its "Words an
agent reaches first" before you write one. The `kernel` skill holds the same
rules.

### More

- [`bidamas/AUTHORING.md`](bidamas/AUTHORING.md): writing and testing a
  bidama, and the measured traps not yet made rules.
- [`bidamas/NAMES.md`](bidamas/NAMES.md): how packages are named.
- [`spec/README.md`](spec/README.md): the conformance suite, one row per
  observable behaviour run on every evaluator; a row's program and expected
  result is the most exact statement of what blue does.
- [`llms.txt`](llms.txt): these files as an index.

## Changing blue itself

### Grow blue pattern-first

Before any capability is coded, fix its plan in writing: the reuse map (read from source; move,
never copy), the shape (adopt what existing implementations agree on), the idioms, and the
dependency order. **Blue bends to the pattern:** boilerplate in a blue program means blue is
missing a word, so add the form, macro or primitive. **The vocabulary carries the meaning**,
a hard goal: every line of a blue program reads in its domain's words, and the mechanics live
inside words. A line a domain reader cannot follow is a missing word; add the word.
**Fewest forms, most shared words, because that is what an LLM can cache:** a new form must
reduce the ways to say a thing (never a synonym), prefer a word over new syntax, and keep
names (canonical is never anonymous). A syntax change is kept only when a fixed task benchmark
shows it equal or better, and it ships as a mechanical rewrite of every blue program, each
definition proved equivalent (`def_hash`), so no two spellings coexist. The objective is the
lowest cost per passing task with quality held (first-try pass rate, held-out correctness and
editor accept rate may not fall); a lever that costs quality is refused. Blue is one language for
anything, written for three readers at once: easy on the human brain, easy for AI to write, and
easy for a human to debug even when AI wrote it; a change that helps one by hurting another is
refused. The
loop (plan, build, test, ancestry, DuckDB analysis, promote) is the `blue-development-cycle` skill.

### Speed: blue decides, Rust carries

Blue wins speed by doing less work: measure first (`blue run --timings`); each lever
is a default with a receipt and an off switch (`BLUE_MEMO`, `BLUE_FUSE`, `BLUE_FOLD`,
`BLUE_NATIVE` `=off`, `BLUE_DOOR=walker`). Rules: [PERFORMANCE.md](docs/PERFORMANCE.md)
§3.0.1, [FACTS.md](docs/FACTS.md) §2.

### One short way, built on the last

The FORM axis is the core of blue: each thing has one spelling, the
shortest that stays distinct from every other meaning. A new form or shorthand lowers to a form
that already exists (`x++` → `x += 1` → `x = x + 1`), and it ships whole or not at all: a
`Spelling` note and formatter arm, a `RULES` row with a witness and autofix, a
`CANONICAL-FORMS.md` row, spec rows, and an okite law per lowering link that the two spellings
agree on every input class. The library follows the same law: one verb per meaning, with one argument shape,
return shape and error behaviour in every space that has it (`docs/verbs/contracts.tsv`), larger
verbs built from smaller ones. A capability is done when its verbs are rows in the graph
(`blue verbs check`) and each has a unit test. One battery per cross-cutting concern,
extended rather than rewritten. A Rust program
runs blue through `blue-lang-host`.

Every break blue's evolution causes (a new rule, a retired word) ships its fixer, and the error
names the one command: a rule row with `fix: Machine` or a row in `evolution::GAPS`, a word with
its `legacy_names` row (a three-string row for a retired word). Form is the producer's: a
dependency compiles as written, a bidama build judges meaning only, and `blue test` and `blue
check` never write. The ledger and the receipts are `docs/COMPOUNDING.md`.

### Compose first: a reusable component is the unit of development

Every capability starts as the smallest reusable component, and a service is a declaration that
composes them. Declare entries with `kousei` (each checked, configured off, tuned or refused
alone); declare service behaviour as `shisei` postures (on by default, a blocking one defaults to
`audit`); take the request defence from `bougyo`. A second copy of a shape is a bug the
distribution refuses: `cargo test -p blue-lang-pkg --test distribution` fails when the count of
identical function shapes rises, so reuse the existing word.

### The pipeline is the architecture

**parse → check → erase → run.** The order is load-bearing and lives in
`blue-lang-runtime::pipeline`, not in each caller, because two of the four
orderings are silently wrong: *erase before check* turns the type checker off,
and *run before check* reports a type error after the side effects. Neither
fails loudly; both produce a green run on a program that should be rejected.

**Ask the pipeline for a result, never assemble the stages yourself.** A
caller that re-implements the order is one reordering away from disabling the
checker.

### Architecture rules are pipeline errors; lint is a view over them

**Every rule blue enforces is a row in `blue_lang_check::RULES` and runs in the
check stage**, so no entry point can skip it. A new rule is a new row with a
witness, never a separate checker; the one escape is `# waive CODE: reason`
above the definition. **Each bidama is a namespace**: reach another bidama's
definition qualified (`kueri::join`) or listed in `use`. The registry, name
resolution and project rules: [implementing.md](docs/implementing.md).

### Where to look

The crate that owns each intent (parser, formatter, check, runtime, proc,
pkg, mondou, LSP, host, CLI, verb graph) is the table in [implementing.md](docs/implementing.md), "Where to look".

### Rules this repo has learned the hard way

Each is a defect that shipped. The full text and receipts: [implementing.md](docs/implementing.md).

- `INFIX` is one table, and both directions read it: adding an operator is adding one row.
- The runtime has two layers and both are required: use `blue_lang_runtime::interpreter`.
- A parking primitive must not consume.
- A spawned function is turned back into code, never shared.
- A VM closure carries its chunk.
- A restart empties the mailbox.
- Restart intensity is checked on the child that exited, not on siblings a strategy sweeps up.
- A passing formatter law is not a right formatter, and a corpus is only as strong as its contents.
- A name blue lowers to must not be one tatara already binds.
- Comments are not in the tree, and must not be lost.
- Call the COMPOSED substrate installer (`install_full_stdlib_with`), never the layers by name.
- `==` is `equal?`, not `=`.
- A lowered name is either OWNED or DELEGATED, and the two invariants are opposite.
- A derived artifact needs a test that reads the artifact, not its source.
- Isolation is the SEAL, not the rebuild: `spawn` goes through `blue_lang_proc::forking`.
- A name has three arbiters, and an environment lookup sees one.
- One door to the formatter: show a user their file through `format_source_lossless`.
- A layout change is a change to every `.b` file: the reformatted corpus lands in the same commit.
- A name that reads like a guarantee is not one; ask an interpreter.
- Nix reads blue's evaluation of a Bluefile; it never re-derives it: run `blue lock <dir>` and commit both.
- A generated file is declared once, in the root `Bluefile`, and refreshed by its command (`nix run .#regen`).
- A description lives beside the table it describes, and a gate makes the omission red.
- The mark is a COLOUR shift, and its direction is meaning.

### Every behaviour is a spec row

A new builtin (`docs::NAMES`), form (`FORMS`), keyword, operator (`INFIX`),
rule code (`RULES`) or okite decision is red in `checks.conformance` until a
row in `spec/rows/` covers it. A row states what blue PROMISES; where the
implementation falls short it is `pending("<gap>")`, and it fails the run the
moment the gap closes, until the mark is removed. Evaluators must agree with
the tree-walker on every row. `spec/README.md` has the format.

### Testing discipline

Every gate has a **red run** on a deliberately broken input before it is
trusted. A gate derived from the thing it checks is a tautology, and a break
attempt that cannot violate the property proves nothing.

**CI guards `main`; land with `git land`** (`gen/land.b`). Every push runs the
fast `gen/prepush.b` gate (off: `BLUE_PREPUSH_OFF=1`; full: `BLUE_PREPUSH_FULL=1`).
**A new rule lands after its consumers are written in it** (`blue gen/consumers.b
sweep`, `fix REPO`). How each works: [implementing.md](docs/implementing.md), "Testing discipline".

### Dependencies

`tatara-lisp` and `tatara-lisp-eval` are **crates.io registry deps**, never path
or git deps: a git dep doubles the crate in every consumer and cannot be
published. Why, and the update order: [implementing.md](docs/implementing.md), "Dependencies".

### `Cargo.gen.lock` is committed, and that is a trade

The slim delta avoids eval-time IFD; `checks.gen-confirm` and `gen-spec.yml` keep it tied to
`Cargo.lock`. Regenerate it with `gen build .` AFTER any lock work and check the sha tie. Why,
the measured failure and the tier: [`docs/CARGO-GEN-LOCK.md`](docs/CARGO-GEN-LOCK.md).

### What is not built

The gap table is [implementing.md](docs/implementing.md), "What is not built". Each row
shows ✅ built, ⏳ in progress or ❌ not built, with the test or path that makes it
true. Do not build against a ❌ row without saying so.

## The book

Read the tutorials and how-to guides in order in [The blue Book](docs/BOOK.md). Every page, by kind, is listed in [llms.txt](llms.txt).
