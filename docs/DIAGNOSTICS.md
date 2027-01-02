---
kind: reference
summary: what the check stage reports, every rule code, and the machine-readable shape of a diagnostic
---

# Diagnostics

What blue's check stage reports, and the machine-readable shape of it.

Every rule lives in one registry, `blue_lang_check::RULES`
(`crates/blue-lang-check/src/rules.rs`). The check stage runs on every door —
`blue run`, `blue test`, `blue check`, the language server and every bidama
build — so an error-severity rule is a program that does not run or build.
`blue explain CODE` prints a rule's explanation and an example that violates
it; `blue explain --list` lists them.

## Codes

| code | slug | severity | law |
|---|---|---|---|
| B0001 | unbound-name | error | every name a program uses is bound: a local, a parameter, a definition, an imported bidama's definition, or a builtin |
| B0002 | unused-binding | warning | a local binding is read at least once, or its name starts with `_` |
| B0003 | return-type-mismatch | error | a typed definition's body produces the type its signature declares |
| B0004 | operand-type-mismatch | error | an operator inside a typed definition receives operands of the type it takes |
| B0005 | argument-type-mismatch | error | a call to a typed definition passes arguments of the declared parameter types |
| B0006 | syntax-error | error | a file parses |
| B0007 | malformed-waiver | error | a waiver names a known, waivable code, gives a reason, and holds until a day not yet past: `@waive B0002, "<reason>"` |
| B0008 | unused-waiver | error | a waiver suppresses at least one diagnostic |
| B0009 | ambiguous-name | error | a name resolves to one definition: no two namespaces in the same resolution tier define it |
| B0010 | qualifier-not-imported | error | a qualified name's level is one the file `use`s or one below it: `retsu::first` needs `use("retsu")` |
| B0011 | no-such-definition | error | a qualified name, or a name a `use` lists, is a definition of that level |
| B0012 | implicit-reference | error | a bare name that is another bidama's definition is one the file lists: `use("retsu", [:first])`, or written `retsu::first` |
| B0013 | prefixed-definition | error | a bidama's definition does not spell its bidama: `def parse` in `moji`, never `def moji_parse` |
| B0014 | mangled-namespace | error | a bidama does not prefix nine in ten of its definitions with one short `x_` |
| B0015 | non-canonical-import | error | a file's `use` forms come first, one per package, sorted by package, each list sorted |
| B0016 | unused-import | error | every `use` is reached by something in the file, and every name it lists is read |
| B0017 | duplicate-definition | error | a namespace defines a function or macro once |
| B0018 | redundant-qualifier | error | a qualifier changes what its name means: not a bidama's own definition, not a listed name, not a builtin already reached bare |
| B0019 | needs-mismatch | error | the bidamas a bidama `use`s are exactly the `needs` its Bluefile.lock records |
| B0020 | package-as-value | error | a bidama's name is written as a qualifier, `retsu::first(xs)`, never as a value |
| B0021 | legacy-name | error | a renamed or moved definition is called by its new name; the old name is a bridge that closes at the next minor version |
| B0022 | legacy-misuse | error | a `legacy_names` declaration is one of each form per bidama, dates from a version the bidama has reached, names no name twice, and moves a name only to a definition a loaded bidama holds |
| B0023 | bare-nullary-call | error | a call to a function that takes no parameters is written bare: `now_ms`, never `now_ms()` |
| B0024 | layout | error | a file is laid out as `blue fmt` writes it: indentation, line breaks at 80 columns, blank lines and parentheses |
| B0025 | logical-words | error | logic is written in words: `a and b`, `a or b`, `not x`, never `&&`, `\|\|`, `!` |
| B0026 | unless | error | a negated condition is written `if not c`, never `unless c` |
| B0027 | elsif | error | an `else` whose whole body is an `if` is written `elsif` |
| B0028 | call-form | error | a call is written `f(x, y)`: `x \|> f(y)` is rewritten to it, and `x.f(y)` is refused because it reads two ways |
| B0029 | keyword-key | error | a map key that is a keyword is written `name: value`, never `:name => value` |
| B0030 | parameter-list | error | a definition and a lambda write their parameter list, even an empty one: `def f()`, `() -> …`, `fn() … end` |
| B0031 | operator-spelling | error | an operator or literal is written as itself, never as the call it lowers to or a typographic alias |
| B0032 | trailing-comma | error | no comma before a closing bracket |
| B0033 | literal-spelling | error | a literal is written as `blue fmt` writes its value: digits of six or more grouped `1_000_000`, an invisible character escaped `\u{1b}` |
| B0034 | negated-comparison | error | a negated equality is written with the other operator: `a != b`, never `not (a == b)` |
| B0035 | else-nil | error | an `if`, or a `case` whose arms compare values, has no `else` whose body is empty or `nil` |
| B0036 | builtin-synonym | error | a builtin with two names is called by its readable one: `first` not `car`, `rest` not `cdr` or `next`, `a % b` not `modulo`/`rem`, `boolean?` not `bool?`, `compose` not `comp`, `reduce` not `foldl`, `x != nil` not `some?(x)`, `e.kind`/`e.message` not `error_kind`/`error_message`, `if c … end` not `when(c, …)` |
| B0037 | error-spelling | error | an error is raised with `raise` and caught with `rescue` by its snake_case kind: never `throw(error(…))`, `try(…, catch(…))` or `rescue :type-mismatch` |
| B0038 | swallowed-error | error | a `rescue` that catches every error and does nothing names the error `_` |
| B0039 | duplicate-test-name | error | the tests of a file have distinct names |
| B0040 | identifier-case | error | a function, parameter or local is named in lower snake_case (`retry_count`, never `retryCount`); a top-level constant may be UPPER_SNAKE |
| B0041 | main-guard | error | a program's entry point is `def main()`, which `blue run` calls; never a top-level `if getenv("X_MAIN", "") == "1"` guard |
| B0042 | splat | error | a list passed as a call's last arguments is written `f(a, *xs)`, never `apply(f, a, xs)` with `f` a name |
| B0043 | prefixed-program | error | a program does not prefix every definition with one short `x_`: the file is the namespace |
| B0044 | eta-reduction | error | a function that only forwards its parameters to a named function is that name: `map(describe, vs)`, never `map((v) -> describe(v), vs)` |
| B0045 | redundant-conversion | warning | a conversion is not applied to a value it leaves alone: `to_s(to_s(x))` is `to_s(x)`, never the longer chain |
| B0046 | map-pun | error | a map entry whose value is the variable of the same name is written `{name:}`, never `{name: name}` |
| B0047 | nil-test | error | a nil test is written `x.nil?`, never `nil?(x)`, `x == nil` or `nil == x`, and its negation `x != nil`, never `nil != x` |
| B0048 | undeclared-field-read | error | a fragment ref is read only for the fields its fragment declares; a parent never reads a child's field |
| B0049 | fragment-not-composed | error | a view's operation is the union of the fragments of the components it renders: a ref passed to a component comes from a selection that spreads its fragment, and every spread names a declared fragment |
| B0050 | field-not-in-schema | error | every fragment's type and field, and every `labels` enum and key, is in the frontend's schema |
| B0051 | enum-mirror | error | a literal list never mirrors an enum of the schema; display text is keyed by the enum with `labels` |
| B0052 | query-text | error | a view holds no GraphQL operation text; its operation is composed from fragments and sent by hash |
| B0053 | discarded-value | error | the value of a word that only returns a value is read: `assoc`, `append`, `to_s` and their kin are never a statement |
| B0056 | undocumented-definition | error | a bidama's public definition has a `@doc` whose first sentence starts with its name |
| B0057 | doc-without-example | error | a `@doc` holds at least one example, an indented `expr #=> value` line |
| B0058 | undocumented-bidama | error | a bidama's file opens with a `@moduledoc` holding its purpose and one whole example |
| B0059 | placeholder-doc | error | a `@doc` or `@moduledoc` says something: no empty text and no placeholder (`TODO`, `TBD`, `...`) |
| B0060 | restated-doc | error | a `@doc` never restates a type, a signature or a contract field: blue derives them |
| B0061 | undeclared-option | error | a function's option keys are a closed set: a call passes only keys the function reads, and a `checked(opts, [...])` list declares every key the function reads |
| B0062 | argument-kind | error | a value whose kind is known is never passed where a builtin, or the parameter it flows to, takes another kind |
| B0063 | nullary-as-function | error | a zero-argument definition passed where a function is taken is written `() -> name`; a bare zero-argument name is a call |
| B0064 | unformatted-producer | error | a program that writes a `.b` file writes it with `write_program`, which formats it; a producer owns the form of what it emits |
| B0065 | newline-escape | error | text of several lines is written as its lines: `join_lines([a, b])`, `unlines([a, b])` when it ends in a newline, `line_break` alone; never a `\n` escape in a string |
| B0066 | index | error | a key or position is read with brackets: `m[:k]` for `get(m, :k)`, `xs[i]` for `nth(i, xs)` |
| B0067 | name-as-string | error | a name a builtin reads as text is a keyword, not a string: `error(:kind, m)`, `json_get(doc, :field)`, `json_get_or(doc, :field, d)` |
| B0068 | test-declaration-order | error | a test's declaration is written `satisfies`, `target`, `kind`, `allow`, `fakes`, each list sorted: `{satisfies: %i[nist_ac_6 nist_cm_7], target: f}` |
| B0069 | test-declaration | error | a test satisfies controls the catalog table names (`:nist_ac_6` is NIST_SP_800_53R5_AC_6), targets a definition of the program and allows only host capabilities blue names |
| B0070 | reimplemented-word | warning | a definition of 12 or more nodes is not a catalogue word's shape: it uses the word, or waives this rule with its reason |
| B0071 | evaluator-name | error | a definition is not named for a word the evaluator answers first: a word syntax lowers to (`list`, `concat`, `apply`, `equal?`, `mod`, `join_lines`, `unlines`, `line_break`) or a special form |
| B0072 | call-arity | error | a call to a definition passes a number of arguments that definition takes |
| B0073 | computed-use | error | a `use` names its path as a literal, so the loader and the check stage read it before the program runs |
| B0074 | moved-package | error | a bidama that moved into another bidama's tree is used by its new path; the old name is a bridge that closes at the root's next minor version |
| B0076 | non-canonical-reference | error | a qualified name is written by the full path of the level that defines it, so one definition has one spelling and `rg` finds every caller |
| B0077 | non-canonical-use | error | an import is written `use("a/b")` or `use("a/b", [:x])`: one level, its path as a slash string |
| B0078 | redundant-use | error | a file imports a tree once: a `use` that lists nothing, of a level below another `use` of the file, adds nothing |
| B0079 | record-fields | error | a call of a record's constructor gives every field and no other, a literal in a typed field has that type, and a typed definition reads only fields its record declares |
| B0080 | return-position | error | a `return` ends a branch of an `if` or `case` that is a statement of a def body, where it is rewritten into if/else |
| B0081 | union-arms | error | a `case` whose `when` arms test a union's records names every arm of that union, or has an `else` |
| B0082 | strict-signature | error | in a `blueshift(:strict)` file every top-level function is typed: its signature annotates a parameter or its return |
| B0083 | untested-effect-point | error | a definition that names a host builtin outside the ambient set (network, process, entropy and the other non-ambient capabilities) is reached by a test of its own file declared `kind: :integration` |
| B0084 | untested-seam-point | error | a definition that calls an imported word whose reach names a non-ambient host builtin is reached by a test of its own file declared `kind: :integration` |
| B0085 | untested-rendering | error | the program of a Bluefile `generate` row holds a test declared `kind: :rendering` |
| B0086 | untested-service | error | the program of a Bluefile `service(...)` row holds a test declared `kind: :e2e` |
| B0087 | untested-binding | error | a service whose row binds a `cache` or a `schema` holds a test of its program declared `kind: :contract` |
| B0088 | assertionless-test | error | a test of a bidama reaches an assertion: an `assert`, an `assert_panics` or a `tesuto::snapshot` |
| B0089 | tautological-assertion | error | a test of a bidama asserts something the code could fail: never a bare literal, never one expression compared with itself |
| B0090 | untargeted-definition | error | each definition of a bidama is named by a test of its file: called, referenced, or its `target:` |
| B0091 | unexpected-raise | error | each tag a definition of a bidama raises is named by a test of its file, the way a test expects it |
| B0092 | unstaged-check | error | the program of a Bluefile `check` row is gated at a declared stage: its row names `stage:` (`:push`, `:ci`, `:post_merge` or `:release`) |
| B0093 | unsliced-assertion | error | each assertion of a test of a bidama reads code: its backward slice, through the test's own bindings, reaches a definition or a builtin, not only literals |
| B0094 | unbuilt-variant | error | each arm of a union a bidama declares is constructed by a test of its file |
| B0095 | optional-shape-untested | error | a definition with optional parameters that the tests of its file call is called with every optional argument given and with one left out |
| B0096 | flag-one-state | error | a definition that reads an `enable` or `enabled` field is tested with the flag both true and false |
| B0097 | fake-without-seam | error | a test that declares `fakes:` reaches a point a fake stands in for: an effect point, or a seam whose imported word reaches the host |
| B0098 | raw-environment-read | error | a bidama reads a setting through its settei core model, never `getenv` or `env_required` of a literal name |
| B0099 | undeclared-access | error | the program of a `service(...)` row runs under the `access` that row declares, never the default |
| B0100 | exclusive-waivers | error | a form never waives both codes of a ratified exclusive relation: one of the two covers nothing |
| B0101 | undeclared-suspension | error | in a restricted file, a definition that can reach a suspension point is declared with `suspends(f)` |
| B0102 | captured-rebind | error | a name a closure reads is not defined again after the closure is made |
| B0103 | comment-form | error | a note is a `#` comment, never a call to `comment` |
| B0104 | undocumented-program | error | a definition of a program that is kept has a `@doc` |

The registry is the source of truth: `gen/diagnostics.b` renders this table
from `blue reference`, which reads `RULES`, into this page, whose prose lives
in `gen/diagnostics.md`. Edit that source and run `nix run .#regen`;
`generated-diagnostics-fresh` fails when this page is stale, and a test fails
when a row differs from the registry.

## Ratchets: how a rule becomes an error

A rule the corpus does not yet satisfy is registered with `ratchet: Some(n)`:
it is computed on every program and its findings are counted, not enforced.
`blue census [ROOT]` counts them over every `.b` file under ROOT, and
`checks.namespace-census` fails unless each count equals its row's ratchet
exactly, so every change to a count is a reviewed edit of the number. The
commit that brings a count to zero sets the row to `Some(0)`, and from then
on the rule is an error on every door. `blue census --findings` lists each
finding.

## Obligations: evidence the toolchain forces

An obligation says: when blue sees a structure, a piece of evidence must
exist. Every obligation is one row of `blue_lang_check::obligations`
(`crates/blue-lang-check/src/obligations.rs`), with its evidence, its
detector, its refusal and the profile that owes it. A row whose refusal is a
code is a rule of the registry above, enforced on every door from the moment
the structure is written. Existing debt is one `# waive CODE: reason` per
site; `held` is how many the corpus carries, and `blue census` fails unless
it measures exactly that number, so new debt and paid debt are both reviewed
edits. A `design` row is registered and not yet forced; `blocked` says why.
A program that registers a structure blue must hold (the core model's knobs,
capabilities, effects, errors, observability, lifecycle) adds a row here.

| obligation | when blue sees | evidence | detector | refusal | profile | held |
|---|---|---|---|---|---|---|
| reach/definition | a definition in a project with `packages` | unit | dynamic | checks.test-beside | default | 0 |
| reach/target | a public definition no test names directly (`target:` or a call in a test body) | unit | static | B0090 | default | 0 |
| reach/doctest | an `@doc` example | unit | dynamic | checks.bidama-test | default | 0 |
| reach/dead | a definition reachable from neither an entry point nor a test | unit | static | design: COVERAGE CV3: every definition of a bidama is public today (docs/STDLIB.md), so none is dead by construction; a dead private definition is decidable from the call graph once private definitions land | default | 0 |
| doc/definition | a public definition of a bidama | declared | static | B0056 | default | 0 |
| doc/example | a `@doc` | unit | static | B0057 | default | 0 |
| point/effect | a definition that names a network, process or other host builtin outside the ambient set (filesystem, environment, clock) | integration | static | B0083 | default | 90 |
| point/seam | a definition that calls an imported word which names such a builtin | integration | static | B0084 | default | 22 |
| point/rendering | the program of a Bluefile `generate` row | rendering | project | B0085 | default | 31 |
| point/service | the program of a Bluefile `service(...)` row | e2e | project | B0086 | service | 2 |
| point/binding | a `cache` or `schema` binding of a `service(...)` row | contract | project | B0087 | service | 1 |
| point/fake | a test that declares `fakes:` | integration | static | B0097 | default | 0 |
| flow/branch | an `if`, `unless`, ternary, `case` arm or guard | branch | dynamic | checks.test-beside | default | 0 |
| flow/early-return | a `?` early return | branch | dynamic | checks.test-beside | default | 0 |
| flow/loop | a loop or recursion that may run zero times | branch | dynamic | design: COVERAGE CV5: the arm recorder (`blue_lang_test::Arms`) probes each arm of a decision, not how many times a loop ran | strict | 0 |
| flow/condition | an `and` or `or` operand in a decision (MC/DC) | branch | dynamic | design: COVERAGE CV5: the arm recorder (`blue_lang_test::Arms`) probes each arm of a decision, not each `and` or `or` operand's outcome | strict | 0 |
| flow/boundary | a comparison with a literal in a branch | branch | dynamic | design: COVERAGE CV5: the arm recorder (`blue_lang_test::Arms`) probes each arm of a decision, not the values a comparison saw on each side of its literal | strict | 0 |
| error/raise | a `raise` site | branch | dynamic | checks.test-beside | default | 0 |
| error/expected | a raised tag | raise | static | B0091 | default | 0 |
| error/handler | a `rescue` handler | branch | dynamic | checks.test-beside | default | 0 |
| data/variant | an arm of a union a bidama declares | unit | static | B0094 | default | 0 |
| data/optional | a definition with optional parameters that the tests of its file call | branch | static | B0095 | default | 0 |
| config/flag | a definition that reads an `enable` or `enabled` field | branch | static | B0096 | default | 0 |
| strength/assertion | a test block of a bidama | assertion | static | B0088 | default | 0 |
| strength/tautology | an assertion that holds whatever the code does (`assert true`, `x == x`) | assertion | static | B0089 | default | 0 |
| strength/slice | an assertion whose backward slice, through the test's bindings, reaches only literals | assertion | static | B0093 | default | 0 |
| strength/checked | an executed statement no assertion's slice reads | assertion | dynamic | design: COVERAGE CV4 strict: checked coverage needs a dynamic data-flow slice in the recorder | strict | 0 |
| strength/deterministic | a test | assertion | dynamic | design: COVERAGE S6: `blue test --rerun N` finds a test whose verdict differs between runs (T8); no gate runs it by default, since a second run doubles a check until H3 rung 3 runs only what changed | default | 0 |
| strength/mutant | a mutation site in a strict package | mutation | dynamic | checks.heni-mutations | strict | 0 |
| structure/config | a definition of a bidama other than settei that reads a literal environment name | declared | static | B0098 | default | 0 |
| structure/core-model | a program that reads its settings off a record | declared | project | design: CORE-MODEL P14b: `checks.core-models` forces it for each program gen/core-models.b registers; a project gate that runs `unmodelled` over every program of every project | default | 0 |
| structure/capabilities | a project root with packages | declared | project | design: CORE-MODEL P15: a root with no `allow(...)` ceiling refused by `blue lock` | default | 0 |
| structure/effects | the program of a Bluefile `service(...)` row with no `access` | declared | project | B0099 | service | 0 |
| structure/refusals | a raised tag | declared | static | design: CORE-MODEL P16: a tag outside kyohi's ledger of kinds; the ledger is blue data, so the check stage needs it generated into a table it reads, as word shapes are, not copied by hand | default | 0 |
| structure/observability | a Bluefile `service(...)` row | declared | project | design: CORE-MODEL P17: a `service(...)` row has no observability field to declare a binding in; the field comes first | service | 0 |
| structure/supervision | a Bluefile `service(...)` row | declared | project | design: CORE-MODEL P17: a `service(...)` row has no supervision field to declare a policy in; the field comes first | service | 0 |
| pipeline/stage | the program of a Bluefile `check` row | declared | project | B0092 | default | 0 |
| pipeline/ci | a CI workflow file of blue's own | rendering | project | checks.workflows | default | 0 |
| pipeline/release | a release or delivery step of blue's own | rendering | project | checks.workflows | default | 0 |

## Relations between obligations

Obligations are nodes of a graph; a relation is an edge between two codes
(docs/OBLIGATION-GRAPH.md). `blue obligations discover` mines edges from the
census, the consumer rows, the registry's debt history and the registry's own
text, and docs/OBLIGATION-DISCOVERY.md is its report. An edge does nothing
until a row of `blue_lang_check::relations` decides it: a ratified edge is a
compiler fact, a rejected one says why and is not proposed again, and an edge
or a kind configured off keeps its row while the check stage ignores it. Each
kind names the sources that may evidence it and what a ratified edge makes the
check stage do: `order` reports the implied code first, `note` names the
related code and its law in the help line, and a code refuses a waiver set
the edge makes impossible.

| kind | direction | sources | action | state | law |
|---|---|---|---|---|---|
| implies | one way | census, consumers | order | on | where a holds, b holds: every site that owes b also owes a, so paying a is the first step to paying b |
| co-occurs | both ways | census, consumers | note | on | a and b are owed on the same sites more often than chance: a shared root no obligation names |
| exclusive | both ways | registry, census | B0100 | on | a and b are never owed on one form, though chance expects them to be: one form cannot owe both, so a form that waives both waives one that covers nothing |
| trades | one way | history | note | on | a change that paid a's debt raised b's: fixing a tends to owe b next |
| fixed-together | both ways | history | note | on | a's debt and b's fell in the same changes: one fix pays both |

| a | kind | b | state | tier | evidence |
|---|---|---|---|---|---|
| B0090 | exclusive | B0095 | ratified | corroborated | census: 0 of 15236 forms owe both where chance expects 2; registry: B0095 hands a definition no test calls to B0090 |
| B0056 | exclusive | B0085 | rejected: population, not law: B0085 judges the first form of a generate program and B0056 a bidama's definition, so the zero says where each rule applies, not that one excludes the other | observed | census: 0 of 15236 forms owe both where chance expects 3 |
| B0085 | exclusive | B0090 | rejected: population, not law: B0085 judges the first form of a generate program and B0090 a bidama's definition, so the zero says where each rule applies, not that one excludes the other | observed | census: 0 of 15236 forms owe both where chance expects 6 |
| B0012 | trades | B0016 | ratified | observed | history: 18 of 86 changes paid B0012 and raised B0016 |
| B0015 | trades | B0016 | ratified | observed | history: 10 of 86 changes paid B0015 and raised B0016 |
| B0012 | fixed-together | B0015 | ratified | observed | history: 20 of 86 changes paid both |
| B0056 | fixed-together | B0057 | ratified | observed | history: 4 of 86 changes paid both |
| B0056 | fixed-together | B0058 | ratified | observed | history: 4 of 86 changes paid both |

## The reuse ratchet

`blue census --reuse [ROOT]` counts copies per package, against the hadome
baseline `ROOT/reuse.baseline` (`--baseline FILE` to name another). The tool
is `bidamas/zenbu/cli/reuse.b`, read from the distribution.

A copy is a definition of 12 or more nodes (`Near::DEFAULT.min_size`) whose
`shape_hash` is another package's or file's. A row is `reuse-copy: SCOPE N`:
SCOPE is the package, or `%root:FILE` for a script.

| state | exit | what it does |
|---|---|---|
| no baseline | 0 | enforces nothing; prints the measure and the command that adopts it |
| a row held | 0 | |
| a row shrank | 0 | reported; `--record` banks it |
| a row is gone | 0 | advisory; `--record` drops it |
| a row grew, or a scope has no row | 1 | names the row and the copies inside it; every other row, and `run`, `test` and every build, go on |
| a file does not load | 0 | `blind: FILE: why`; counted as blind, never as zero |

`--record` writes the measured rows. It banks a fall with no argument; a raised
or new row is refused without `--receipt "<why>"`, which stays beside the rows
as a `# receipt:` line a reviewer reads. `--json` prints one document with the
rows that broke and each copy's home. `--facts` prints each measured definition
and exits 0. `checks.reuse-ratchet` (`lib.project`) runs the check on every
project, and `pleme-io/actions/blue-reuse` runs it in CI. A project adopts it
with one command, and the file it writes is the only thing that turns it on:

    blue census --reuse . --record --receipt "first measure"

`blue check --reuse FILE` prints each B0070 in one file, with the word to use
and its import line, and always exits 0. `blue check --reuse --hook` reads Claude
Code's PostToolUse JSON from stdin, takes `tool_input.file_path`, stays silent
unless it ends in `.b` and exists, and exits 0 on every failure of its own.

## The data laws (B0048–B0052)

The frontend's data laws are rows like every
other. A fragment declared with `danpen::fragment(:user_card, {on: "User",
fields: […]})` is the type `UserCard`; a parameter annotated with it holds a
fragment ref, and the typing ladder checks every read of it (B0048) and every
ref passed on to a component (B0049, whose fix adds the spread). The schema
enters through the project's Bluefile: `frontend(name, {views:, schema:})`
names the SDL, and the `generate(...)` whose inputs hold that SDL writes the
table the check reads (`danpen::render(sdl, :table)`), so
`checks.generated-<name>-fresh` keeps it current. A file under a frontend's
`views` is a view (B0052 applies); any other file of the project is checked
against the same table (B0050, B0051). A file with no frontend around it has
no table, and B0050–B0052 do not run for it. In nix a check program runs
alone in the store, so only `blue check`, the language server, `blue census`
and the corpus test read the table there.

`blue_lang_check::data_laws::Fragments` is the fragment and composition table
as data (each fragment's type, fields and spreads), for checks that build on
it.

## Name resolution order

A bare name resolves by tier, first match wins, deterministically
(`blue_lang_check::names::RESOLUTION_ORDER`): locals innermost first, then
the referencing file's own bidama (or, for a script, the file), then the
names the file lists in its `use` forms (`use("retsu", [:first])`), then
builtins (harness names, special forms, macros, values). A `use("x")` with no
list makes `x::name` reachable and no bare name; a bidama the file does not
`use` is not visible. Two namespaces in the tier that holds the name is B0009
(two lists naming it). A qualified name — `retsu::first`, or `blue::first`
for the builtin — bypasses the tiers and is exact.

The words the parser lowers its own syntax to (`blue_lang_syntax::LOWERED_HEADS`:
`list` for `[…]`, `concat` for interpolation, `not`, `and`, `or`, `mod`,
`equal?`, `not=`, `apply`) skip the own and listed tiers: a bare one is always
the builtin, so a bidama may define `list` and its literals still build lists.
Its own definition is reached qualified (`gitto::list`), and `B0018` does not
call that qualifier redundant. `get` is not among them: field access lowers to
`blue-field`, so a bidama may define `get` and use `x.name` freely.

The runtime evaluates the tree resolution produced: every definition keyed
`pkg/name` (`%root/name` for a script), every reference to it as that key, a
builtin bare. So the runtime binds exactly what the check resolved.

## Overrides, and `blue explain-name`

When a bare name is bound in one tier while a lower tier also holds it — a
bidama's own `count` over the builtin, a listed `first` over the builtin — the
higher tier wins; that is the order, not an error, since each tier is
something the author wrote. `blue check --format json` records each one in
the entry file as a line after the diagnostics:

| field | meaning |
|---|---|
| `kind` | `override` |
| `name` | the name as written |
| location fields | where the reference is |
| `tier` | the tier that won: `own` or `imported` |
| `namespace` | the winning namespace: a bidama's name, or `this file` |
| `shadowed` | each lower-tier candidate, as `{tier, namespace}` |

`blue explain-name NAME FILE:LINE` prints the whole path for one name at one
place: each tier, what it holds, and which wins.

## Waivers

The one escape hatch is a comment directly above a top-level definition:

```
# waive B0002: the callback shape is fixed
def on_event(event, ctx)
  event
end
```

It suppresses that code inside that definition and nowhere else. There is no
file-wide or global waiver. A waived diagnostic is still reported: `blue check`
counts it, and `--format json` lists it with its `waiver` set.

## `blue check` for people

Under a finding, `help` says why and `fix` says what its first fix does:

```text
f.b:1:17: error[B0006]: expected `,` or `)`, found `end`
  fix: close it with `)` (a suggestion: --fix writes it only once proved)
```

| The line ends in | Who writes it |
|---|---|
| `; run blue check --fix FILE` | blue: the fix keeps the meaning |
| `(a suggestion: --fix writes it only once proved)` | `--fix`, when a proof on your file shows it right; otherwise you |

**A slip is repaired where it was made.** When a closer, an `end`, a quote, a
comma or a `:` is missing, the layout says where: a bracket still open when a
line starts no deeper than its own line was closed at the end of the line
before. Each way to close it is read again before it is offered, so the first
fix gives a file that parses. `crates/blue-lang-pkg/tests/slips.rs` leaves one
token out of real programs and asks for the same program back. Where two
places give a program (`f(g(x, y)` is `f(g(x), y)` or `f(g(x, y))`) blue
offers up to three, the likeliest first.

**The editor offers the same fixes.** The language server takes its findings
and their fixes from the functions `blue check` prints from. It offers a fix
at the finding and on each line the fix edits, so a syntax error reported a
line below the missing mark is repaired from either line. A fix that is a
command, such as `nix run .#regen`, is shown and never run.

**A line half written is finished, and no other line is touched.** Cut a line
after any of its words and the lines below still close what they closed
before. The fix writes on the cut line the difference: the marks it opened and
nothing below closes, or what opens the marks the lines below close. Where the
line needs a value, it is `raise(:unwritten, "write the value")`, or the call
of a name that does not exist, `unwritten(`, so the file stays red until you
write it.
A type it cannot know is written `Unwritten`; blue takes any type name, so the
message of the fix is what asks you for the real one.

## `blue check --format json`

JSON Lines on stdout: one object per diagnostic per line, reported ones first,
then waived ones. The exit status is 1 when any error-severity diagnostic is
reported. The field names below are stable; `crates/blue-lang-cli/tests/check_json.rs`
pins the exact output and fails if a field here is undocumented.

| field | type | meaning |
|---|---|---|
| `code` | string | the rule, `B0001` |
| `slug` | string | the rule's kebab-case name, `unbound-name` |
| `severity` | string | `error` or `warning` |
| `message` | string | what is wrong, one line |
| `file` | string or null | the file the primary span is in (an imported bidama's own path when the fault is there) |
| `line`, `column` | number or null | start, 1-based; columns count characters, not bytes |
| `end_line`, `end_column` | number or null | end (exclusive), same units |
| `byte_start`, `byte_end` | number or null | the half-open byte range in `file` |
| `help` | string or null | one line on what to do |
| `related` | array | other places: each has the location fields above and a `message` |
| `fixes` | array | suggested repairs, best first |
| `law` | string or null | the rule's law in one line, as the Codes table gives it; `null` for a project rule |
| `witness` | string or null | a program that breaks the rule and nothing else, as `blue explain` shows it; `null` for a project rule |
| `waiver` | object or null | set when a waiver suppressed this diagnostic: `reason`, and the waiver's `line` |

Each entry of `fixes`:

| field | meaning |
|---|---|
| `message` | what the fix does, `replace with \`length\` (builtin)` |
| `applicability` | `machine-applicable` (preserves meaning; `--fix` applies it) or `maybe-incorrect` (a suggestion; `--fix` applies it only when a proof on this file holds) |
| `edits` | byte-range replacements applied together: the location fields, `original` (what the range must still contain, or the edit is refused) and `replacement` |
| `relock` | true when `Bluefile.lock` follows the fix: run `blue lock` after it; absent otherwise |
| `run` | the command a person runs in place of an edit, when the fault is in a generated file; absent otherwise |

A location is `null` throughout when it cannot be placed honestly (for
example, a span that is not a range in the named file).

**A diagnostic is a repair instruction.** With its `law`, its `witness` and
its first fix, a reader repairs the file from the JSON alone: apply the first
fix of each diagnostic, edit by edit, where `original` still stands. A rule
whose fix is the formatter's (B0024 to B0047 and their kin) and that carries
no edit of its own gets one machine-applicable fix, ``rewrite the file as
`blue fmt --write` writes it``: a single edit whose range is the whole file
(`blue_lang_check::fixes::complete_with_rewrite`). `blue check --fix` does not
take that edit; it formats the file itself.

**Every rule has a fix, and every message of it.**

| Law | Test (`crates/blue-lang-pkg/tests/`) |
|---|---|
| each rule's first fixes repair its own witness | `autofix.rs`: `every_rule_is_repaired_by_its_own_diagnostic` |
| each message has a witness, repaired by the fix its finding carries | `messages.rs`: `every_witness_is_repaired_by_its_own_finding` |
| one token left out of a real program is put back by the first fix | `slips.rs`: `the_first_fix_of_a_slip_gives_the_program_back` |
| a line half written, the lines below kept, is finished on that line alone | `slips.rs`: `the_first_fix_of_a_line_half_written_finishes_that_line` |
| an `end` written twice is deleted | `slips.rs`: `an_end_written_twice_is_deleted` |
| an `end` is not deleted while a bracket is open | `slips.rs`: `an_end_is_never_deleted_while_a_bracket_is_open` |
| the editor shows the findings `blue check` reports, and offers each of their fixes as an action that writes the same text | `blue-lang-lsp/tests/editor.rs`: `every_message_with_a_fix_offers_it_in_the_editor`, `a_broken_program_offers_its_fix_in_the_editor` |
| a message made anywhere in the source without a witness is refused | `messages.rs`: `every_message_blue_makes_has_a_witness` |

A rule's row cannot say it has no fix. Where only the author knows the answer
(a missing definition, a waiver's reason, what a test must say), the fix is
`maybe-incorrect`: it writes the code, leaves an example, a test or a
`raise(:unwritten, …)` red until a person fills it in, and `--fix` never
applies one that leaves such a gap. A generated schema table that does not read has no edit to make: its fix
carries `run`, the command that writes the table again. One check
asks the fixers written in blue at most 8 times, 256 findings at a time, so a
file with thousands of findings stays quick: the findings past 2,048 carry no
fix yet, and the check says on stderr how many are left. Repair the first ones
and check again. `a_diagnostic_s_json_alone_carries_its_law_its_witness_and_a_repair`
(`crates/blue-lang-cli/tests/check_json.rs`) does the same through `blue check
--format json` itself.

## `blue run --format json`

A runtime error as one JSON object on stdout, the same error `blue run` prints
as text: `stage` (`eval`), `severity`, `message` (names as the author writes
them), `file`, `line`, `column` (each `null` when it cannot be justified), and
`stack`, the blue call stack innermost first, each frame `function`, `file`,
`line`, `column`, or `builtin: true` for a builtin the runtime defines in
tatara-lisp. The last frame is `<top level>` when the whole stack was
recorded; `stack_depth` counts every frame unwound, recorded or not (a trace
keeps 256). Any other stage's error is `stage` (`parse`, `check`, `import`)
and `message`. `crates/blue-lang-cli/tests/observe.rs` pins the shape.

## `blue check --fix`

Applies every machine-applicable fix whose edits land in the named file and
still match their `original`, skips overlapping ones, then re-formats and
re-checks the file. Then it tries each suggestion (`maybe-incorrect`) on a copy
in memory and applies it when one of four proofs holds
([FIX-JUDGEMENT.md](FIX-JUDGEMENT.md)). It repeats until nothing changes.

| Proof | It holds when |
|---|---|
| `same` | every definition and test keeps its resolved tree, names aside, and no name, doc or kept old name that others read changes |
| `only` | the choices are a closed list and the check, or the program, refuses all but one |
| `told` | a test you wrote passes with this choice and fails with every other; when there is one choice, it fails on the file as it is |
| `fact` | the value is one you wrote elsewhere; the line is named |

No proof lets through a new finding, an import or an access the file did not
have, or a test that stops passing. Tests run with no host; `--no-tests` runs
none. `--proofs N` bounds how many suggestions are tried.

**What is left is one list**, in three groups:

| `left` | It waits for | What it carries |
|---|---|---|
| `pick` | a choice | `choices`, best first, each with an `id` and a `reason` |
| `fact` | something only you know | `question` |
| `never` | you, by hand | `why`: it grants access, claims a control or writes a waiver |

`blue check --pick ID FILE` applies one choice. An `id` names a fix of a finding
by what they say, not by a line number, so it holds while neither changes.
With `--format json` each entry is one object per line beside the diagnostics:
`left`, `id`, `code`, `file`, `line`, `column`, `message`, `counted` (the rule
counts here and does not refuse the file), `choices` (`id`, `message`,
`reason`, `edits` as in `fixes`), and `question` or `why`. While something refuses the
file, the findings a rule only counts are not judged: one line `{"untried", "later"}` says how many. Each fix a proof let
through is `applied` (its id), `code`, `message`, `proof`, `evidence` and `why`.

`blue check --fix --only CODE FILE` (repeatable) applies only those codes'
fixes, to the file as written: no re-format, no project-rule fix, no Bluefile
edit. A project pinned to an older blue takes one rule's fix from a newer blue
this way, then formats with its own (`blue fmt --write`).

## Project rules

A project adds its own check rules, written in blue, by naming them in its
Bluefile:

```
rule("R0001", "rules/conventions.b", "nil_predicate")
rule("R0002", "rules/conventions.b", "loud_call", "warning")
```

`rule(code, file, def[, severity])` names a definition in a blue file (relative
to the Bluefile). `blue check FILE` gathers the rules of every Bluefile in
FILE's directory and its ancestors, up to the directory holding `.git`, and
calls each one on every top-level form of FILE, beside the registry. A code
declared by two Bluefiles is refused.

**Codes.** A project code is one to four capital letters, never `B` alone,
then four digits (`R0001`, `KZ0003`). `B` + four digits is blue's registry, so
the two never meet. Severity is `error` (the default) or `warning`.

**The ABI.** The definition takes one argument, a top-level form as data (the
tree the parser wrote, as a macro sees its arguments: symbols, lists, and
`quote … end` as `(quasiquote x)`, with `unquote(y)` and `unquote_splice(ys)`
inside it as `(unquote y)` and `(unquote-splice ys)`), and returns a list of
findings. A finding is a map:

| key | | meaning |
|---|---|---|
| `at` | required | the path to the node, one child index per level; `[]` is the form itself |
| `message` | required | a string |
| `help` | optional | a string |
| `fix` | optional | a tree that replaces the node at `at`, usually built with `quote … unquote(x) … end` |

```
def nil_predicate(form)
  hits = filter((p) -> call?(last(p), "nil?", 1), nodes(form, []))
  map(
    fn(p)
      arg = last(p)[1]
      {
        at: first(p),
        message: "write `x.nil?`",
        fix: quote
          unquote(arg).nil?
        end
      }
    end,
    hits
  )
end
```

The code and severity are the Bluefile row's. A path, not a byte offset: the
rule sees only data, and `blue check` resolves the path against the form it
gave the rule, so the rule needs no access to the source (and can later run as
a wasm module). A fix is rendered by the
formatter and proved before `--fix` will apply it: the edited file is parsed
and must hold exactly the rule's tree at that path (the rendering is retried in
parentheses when an operator binds differently in place); otherwise it is
offered as `maybe-incorrect`.

**The frame.** A rule program, imported bidamas included, may name every
builtin except the host effects (process, filesystem, environment, clock,
network), printing, and `eval`, `require` and `provide`. A rule that names one
is refused before it runs. Each call runs under a step budget
(`blue_lang_runtime::project_rules::RULE_STEPS`).

**Failures.** A rule that does not load, reaches outside its frame, raises,
runs past its budget, or returns anything but a list of findings is reported
once, as an error under its code with the slug `rule-failure`, and is not run
on the file's remaining forms. The other rules still report.

**Waivers** use the one grammar: `# waive R0001: reason` above the definition.
The check stage that `blue run`, `blue test` and every build run does not run
project rules, so it leaves a project-code waiver alone; `blue check` reports
one that names no declared rule (B0007) or suppresses nothing (B0008).

**Output.** Findings are diagnostics in every format above: `file:line:col:
error[R0001]: message`, the same JSON object (the slug is the definition's
name, kebab-cased), the same `fixes`. `blue check` prints `project rules: N`
when any apply.

**In nix**, a project whose Bluefile declares rules gets
`checks.project-rules-hold`: `blue check` on every `.b` file of its packages and
every run, check and app program.

## `blue ast --resolved --json`

How every name in a file resolves, under both rules: the **flat** rule blue
ran before 2026-09-29 (one global environment; the definition evaluated last
wins, a builtin only when no program form defines the name) and the
**per-bidama namespaces** it runs (locals, then the file's own package, then
the names its `use` forms list, then builtins; a qualified name exactly). One JSON object on stdout.
`crates/blue-lang-cli/tests/ast_resolved.rs` pins the exact output and fails
if a field here is undocumented. A migration is proven on it: a program whose
`flat` and `ns` trees are equal means the same thing under either rule.

| field | meaning |
|---|---|
| `namespace` | the entry file's bidama (from the Bluefile beside it), or `null` for the root namespace |
| `flat` | the entry file's top-level forms, resolved under the flat rule: each definition renamed to its runtime key (`retsu/first`; `%root/f` for a script) and each reference to what the rule binds it to (a builtin stays bare) |
| `ns` | the same forms under per-bidama namespaces |
| `references` | every non-local reference in the entry file |
| `imports` | the entry file's `use` declarations: the location fields, `package`, and `names` (the list, empty for a whole-package `use`) |
| `first_line` | the first line of the entry file's first top-level form, or `null` |
| `definitions` | the entry file's top-level definitions: the location fields and `name` |
| `builtins` | every name the interpreter binds, sorted |
| `reserved` | the reserved words, which no definition can be named |

Each entry of `references` carries the location fields of `blue check` and:

| field | meaning |
|---|---|
| `top_level` | the index of the top-level form it is in |
| `written` | the symbol as the tree has it: `first`, or `retsu/first` for `retsu::first` |
| `opaque` | inside a macro call's arguments |
| `flat`, `ns` | what each rule binds it to |
| `locals` | the locals in scope where it is written, innermost first |
| `position` | `call` (the head of a call), `value` (anywhere else in code), `place` (the name `set!` rebinds) or `syntax` (a macro head, a template symbol) |
| `argc` | for a `call`, how many arguments it passes; `null` otherwise |
| `nullary` | what `ns` binds it to takes exactly zero parameters: a bare `value` reference is CALLED, and a `call` with `argc` 0 is B0023 |

This list is how a definition's callers are found: bare calls have no
parentheses, so searching the text for `name(` misses every one.

A binding (`flat`, `ns`) has:

| field | meaning |
|---|---|
| `kind` | `def` (a program definition), `builtin`, `local`, `ambiguous` (two imports list it) or `unbound` |
| `namespace` | the defining bidama for a `def`; `null` otherwise, and for the root namespace |
| `name` | the definition's or builtin's name |
| `key` | the symbol the resolved tree writes, or `null` when it keeps the written one |

## `blue query`

`blue query QUERY [PATH…]` lists every definition under the paths (files, or
directories of `.b` files; `.` when none) that satisfies a query: one line per
hit, `file:line:col: definition`, then what the pattern bound, then the chain
through which the definition reaches each capability a `reaches` clause names.
The engine answers it (`blue_lang_mondou::Engine::query`), each file loaded as
`blue check FILE` and the language server load it, so an editor or agent door
gets the same hits. A file whose imports do not load has no
resolved tree; it is named on stderr and the exit is 1.

A query is tatara-lisp data. Several clauses are their conjunction:

| clause | holds for a definition when |
|---|---|
| `(match PATTERN)` | a form of its resolved tree matches `PATTERN`; each matching form is a hit, with what the pattern bound |
| `(reaches CAP)` | it names a primitive of host capability `CAP` (`process`, `filesystem`, `environment`, `clock`, `network`; `host` for any), directly or through the definitions it references |
| `(annotated)`, `(unannotated)` | it is, or is not, a `def` whose signature carries a type; a record or a union is never annotated, even when its fields carry types |
| `(calls NAME)` | a reference in it resolves to `NAME`: `retsu/first` or `retsu::first` for a bidama's definition, `%root/f` for a script's own, `first` for the builtin |
| `(package NAME)` | it is defined in bidama `NAME` |
| `(longer-than N)` | its tree has more than `N` forms |
| `(kind K)` | it is a `function`, `macro`, `value`, `record` or `union` |
| `(and C …)`, `(or C …)`, `(not C)` | the connectives |

A pattern is tatara's `match` pattern, compiled by tatara's own matcher. A
quasipattern reads as the code it matches: `` `(retsu/first ,xs) `` is a call
to retsu's `first` with one argument, bound to `xs`; outside an unquote a
symbol matches itself, `,_` matches anything, a final `,@rest` matches the
remaining elements, and `,(? string? s)` runs a predicate (under a pure frame
and a step budget; a predicate naming a host primitive or `eval` is refused).
Patterns see the resolved tree, the `ns` tree of `blue ast --resolved --json`:
every reference is written as what it resolved to, so a call written `first`
after `use("retsu", [:first])` and one written `retsu::first` are both
`retsu/first`, and a local named `first` is neither. A function definition's
own `(name params…)` is not a call and is not searched.

`--json` prints one object per hit per line:

| field | meaning |
|---|---|
| `file`, `line`, `column` | where the matching form starts, or the definition when no pattern placed the hit |
| `definition` | the definition's name as written |
| `key` | its runtime key: `retsu/first`, `%root/f` |
| `kind` | `function`, `macro`, `value`, `record` or `union` |
| `bindings` | each name the pattern bound, and its value as tatara-lisp text |
| `reach` | each host capability the definition reaches, and one chain to it: the definitions it goes through, then the primitive |

A Bluefile names a query with `query(name, text)`, and `blue query NAME` runs
it from the project's directory or below:

```text
query("host_unannotated", "(reaches host) (unannotated)")
```

Over blue's own standard bidamas (2026-10-28, 255 files):

```text
$ blue query '(reaches filesystem)' bidamas
bidamas/isshou/anaritikusu/anaritikusu.b:2131:1: write_history  filesystem via write_file
bidamas/isshou/anaritikusu/anaritikusu.b:2488:1: example_append  filesystem via nisshi/el_append -> nisshi/write -> append_file
…
146 hit(s) in 255 file(s)

$ blue query '(match `(retsu/first ,xs))' bidamas/zumen
bidamas/koubou/zumen/zumen.b:147:14: layer_names  xs = l
1 hit(s) in 1 file(s)
```

`(annotated)` over the same corpus finds nothing: no bidama definition is
typed yet.
