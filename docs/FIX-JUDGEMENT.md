---
kind: explanation
summary: "which suggested fixes `blue check --fix` may decide itself: a fix is applied when a proof holds on that file, the criteria choose between fixes proved equal, and a missing fact stays with the author (2026-12-29)"
---

# Fix judgement: when `--fix` decides

🟢 **BUILT**, ruled 2026-12-29 (§9). Read at `ca875017` (v0.0.313), rebased on `65484929`: still 100 rules, 45 + 55. Up: [DIAGNOSTICS.md](DIAGNOSTICS.md) · Across:
[OBLIGATION-ENGINES.md](OBLIGATION-ENGINES.md) (who pays a claim, who checks it), [BIDAMA-COHESION.md](BIDAMA-COHESION.md)
(one word per meaning), [MODEL-EFFICIENCY.md](MODEL-EFFICIENCY.md) (token cost).

```mermaid
flowchart LR
  f["a finding"] --> c["candidates<br/>each fixer writes them"]
  c --> n{"on the<br/>never list?"}
  n -->|yes| s["🟡 a suggestion"]
  n -->|no| p{"which are<br/>proved on this file?"}
  p -->|none| s
  p -->|"one, or several that<br/>mean the same"| r["criteria pick one"]
  p -->|"several that<br/>mean different things"| o["criteria order them"]
  o --> s
  r --> k["check again:<br/>no new finding, same tests"]
  k -->|holds| a["🟢 --fix writes it<br/>and prints why"]
  k -->|fails| s
```

| | |
|---|---|
| At stake | 55 of 100 rules only suggest. `--fix` skips a rename that is safe as firmly as a guess that is not |
| The move | decide per finding, not per rule: a proof on this file, never a score, makes a fix right |
| The criteria | choose between fixes already proved to mean the same; between different meanings they only order the list |
| The line | a missing fact comes from what the author wrote, with its source named, or the code stays red |
| The bar | 0 wrong among applied fixes, on faults seeded where the original is known |

## 1. One case, before and after

Two findings of one rule, B0040. Today `--fix` leaves both.

| | `retryCount`, local to one function | `addOne`, public in a bidama |
|---|---|---|
| Who can see the name | that function | any repository |
| Same program after the rename | ✅ provable here | ❌ a caller elsewhere breaks |
| `--fix` after this plan | 🟢 renames it, says "same program: 4 uses, all in `f`" | 🟡 suggests it, says "callers outside this file are not known" |

## 2. The four proofs

A proof is an obligation the fix owes. The fixer is an author; the check that follows is the judge
([OBLIGATION-ENGINES.md](OBLIGATION-ENGINES.md) §1).

| Proof | It holds when | Tier |
|---|---|---|
| **same** | the resolved program is the same tree, apart from names nothing outside the file can see | checked |
| **only** | the choices are a closed set (schema fields, option keys, a union's arms) and evidence rules out all but one | checked |
| **told** | a test or `@doc` example the author wrote passes with this candidate and with no other | tested |
| **fact** | the missing value is written by the author elsewhere; the fix names the file and line | tested |

- **An open set never gives "only".** A misspelled name may be a definition not written yet. One near name is not a proof, so B0001 needs **told**.
- **A test decides only when it tells candidates apart.** It passes with one and fails with each other one. A test that passes with all of them decides nothing, and so does any test of a file whose tests were red before the fix.
- **Faults that hide the tests from each other are told together.** No test runs on a copy that still has an unknown name, so two misspelled names block each other. Every combination of their fixes is tried, 64 at most. One is applied when the tests pass with it alone, and each fix in it has a test that fails without it.
- **"Same" is never shown by tests.** It is the same definition reached, the same expanded form, or an engine's proof.
- **Every proof ends the same way:** the file is read and checked again, no finding is new, and the tests give the results they gave.
- **The proof runs on a copy in memory.** The file is written once, after it.
- **Tests run with no host access**, under a step budget. An `:integration`, `:e2e` or `allow:` test never runs because someone typed `--fix`. If only such a test could tell, there is no proof.

## 3. The criteria, one table in blue

One list, `CRITERIA`, beside the fixers in `bidamas/zenbu/cli`. Rust carries candidates in and the choice out, and holds no weight.

| Order | Criterion | Measured by | Better |
|---|---|---|---|
| 0 | a gap | a stand-in or a red scaffold for you to fill | none |
| 1 | architectural integrity | new findings, new imports, new access | 0; more than 0 is out |
| 2 | ontology | names added for a meaning another word already holds (same shape, `blue arika like`) | fewer |
| 3 | reuse | definitions added where one exists | fewer |
| 4 | token cost | tokens of blue's own lexer, after minus before | fewer |
| 5 | place in the file | byte offset | first; it only makes the order total |

- **Repeatability is a law, not a row.** It cannot rank two fixes; both must have it. Same input gives the same choice, and a second `--fix` changes nothing.
- **No weights.** Each candidate is measured as a list and `junjo::sort_lists` orders the lists.
- **Only locked inputs.** Reuse reads the packages `Bluefile.lock` pins, never a catalogue that changes under the file.
- **Every choice prints its reason:** the proof, its evidence, and the first criterion that separated it from the next one.

**What blue already has** (searched 2026-12-29 with `blue arika word` and by reading):

| Need | Held by | Verdict |
|---|---|---|
| order lists by first difference | `junjo::sort_lists`, `compare_lists` | ✅ reuse |
| find a definition of the same shape | `blue arika like` | ✅ reuse |
| seed a fault and count what is caught | `heni`; `tests/shared/broken.rs` for syntax | ✅ reuse the shape |
| nearest name | `nearest` in `repair.b`, weighted by hand | ⚠️ becomes a measured list |
| rank by criteria | nothing: `junni::score` ranks text, `gaisou::decide` ranks mined relations | ➕ one word, in `repair.b`'s package |

## 4. The 55 rules

Counted from `blue explain --list --json` of v0.0.313: 55 `maybe-incorrect`, 45 `machine-applicable`.
🟢 applied when its proof holds · 🟡 left, with ranked choices or a question · 🔴 never applied.

### 4.1 Applied when its proof holds: 28

Without the proof each of them is a ranked choice, or a question.

| Rule | Proof | It is applied when |
|---|---|---|
| 🟢 B0001 unbound-name | `told` | a test tells the near names apart |
| 🟢 B0003 return-type-mismatch | `told` | a test tells the new annotation from the converted value |
| 🟢 B0004 operand-type-mismatch | `told` | a test tells the new type from the converted operand |
| 🟢 B0005 argument-type-mismatch | `told` | one candidate leaves no error, and a test fails without it |
| 🟢 B0006 syntax-error | `told` | two or more ways close it, and a test passes with one alone |
| 🟢 B0009 ambiguous-name | `told` | a test tells the two definitions apart |
| 🟢 B0011 no-such-definition | `told` | a test tells the names of the level apart |
| 🟢 B0017 duplicate-definition | `same` | nothing calls the first definition before the second replaces it |
| 🟢 B0020 package-as-value | `told` | the import is used elsewhere, and a test passes with one name of the level alone |
| 🟢 B0039 duplicate-test-name | `same` | always: a title is no name |
| 🟢 B0040 identifier-case | `same` | the name is not one other files read |
| 🟢 B0043 prefixed-program | `same` | the program is a file nothing imports |
| 🟢 B0050 field-not-in-schema | `only` | one field of the type alone is one slip away |
| 🟢 B0053 discarded-value | `told` | a test tells the bound value from the deleted line |
| 🟢 B0061 undeclared-option | `only` | one key the function reads alone is one slip away |
| 🟢 B0063 nullary-as-function | `only` | the function does nothing with the parameter but call it |
| 🟢 B0064 unformatted-producer | `only` | the text is written there and parses |
| 🟢 B0071 evaluator-name | `same` | bare calls keep the builtin |
| 🟢 B0073 computed-use | `only` | the path is bound once, above, to a text |
| 🟢 B0080 return-position | `told` | a test tells the value here from leaving the function |
| 🟢 B0082 strict-signature | `only` | every parameter is typed and the body reads only words of a fixed type; never `dyn` |
| 🟢 B0088 assertionless-test | `fact` | an example says what the last call answers |
| 🟢 B0089 tautological-assertion | `fact` | an example says what the call answers |
| 🟢 B0090 untargeted-definition | `fact` | the definition has an example |
| 🟢 B0091 unexpected-raise | `fact` | an example shows the refusal |
| 🟢 B0095 optional-shape-untested | `fact` | an example gives the arguments no test does |
| 🟢 B0096 flag-one-state | `fact` | an example shows the state no test does |
| 🟢 B0097 fake-without-seam | `only` | always: the test reaches no point a fake stands in for |

`crates/blue-lang-cli/tests/settle.rs` holds a program for each: the rule's own witness, or a row of `PROVED`. `settle_shapes.txt` beside it holds, for
each rule no seeded fault reaches, five programs of different shape with the program they were, and at least one
that must be left as it is.

**What each proof was seen on** (0 wrong in every run):

| Applied rules | Seen on programs people wrote | Seen on seeded faults, witnesses and shapes |
|---|---|---|
| B0090, B0091 | ✅ 2,234 and 6 fixes in a copy of 1,262 programs | ✅ |
| the other 26 | ➖ no fix in that copy: its programs already pass these rules, or no proof held | ✅ |

88 of the 1,262 were not read in that run. 77 import a bidama that is not in the copy. The other 11 pin a source that
was not on the machine: `blue check` fetches it, the test does not. Judged after the fetch, they had 0 fixes and 0 wrong.

### 4.2 Left to the person: 23

| Rule | Group | Why no proof carries it |
|---|---|---|
| 🟡 B0013 prefixed-definition | `pick` | it renames what other files can call |
| 🟡 B0014 mangled-namespace | `pick` | it renames what other files can call |
| 🟡 B0022 legacy-misuse | `pick` | which version renamed it is a fact |
| 🟡 B0041 main-guard | `pick` | who runs the file with the variable unset is not in the file |
| 🟡 B0048 undeclared-field-read | `pick` | a field to declare and a misspelled one look the same |
| 🟡 B0051 enum-mirror | `pick` | it adds an import, and the texts of the labels are the author's |
| 🟡 B0052 query-text | `pick` | it adds an import |
| 🟡 B0056 undocumented-definition | `fact` | what the definition is for |
| 🟡 B0057 doc-without-example | `fact` | an answer; a test that already asserts one is a sure fix today |
| 🟡 B0058 undocumented-bidama | `fact` | what the bidama is for |
| 🟡 B0059 placeholder-doc | `fact` | what the doc should say |
| 🟡 B0062 argument-kind | `fact` | the value the call meant |
| 🟡 B0072 call-arity | `fact` | the missing argument; `nil` is a stand-in no proof takes |
| 🟡 B0079 record-fields | `fact` | the missing field; `nil` is a stand-in no proof takes |
| 🟡 B0081 union-arms | `fact` | what the missing arm answers |
| 🟡 B0083 untested-effect-point | `fact` | what the host answers |
| 🟡 B0084 untested-seam-point | `fact` | what the other side answers |
| 🟡 B0085 untested-rendering | `fact` | what comes out |
| 🟡 B0086 untested-service | `fact` | what comes out |
| 🟡 B0087 untested-binding | `fact` | what comes out |
| 🟡 B0093 unsliced-assertion | `fact` | which call the assertion is about |
| 🟡 B0094 unbuilt-variant | `pick` | the test its example gives is already written for B0090; no program reaches B0094 alone, so it has no proof of its own |
| 🟡 B0098 raw-environment-read | `pick` | it adds an import |

### 4.3 Never applied: 4

| Rule | Why |
|---|---|
| 🔴 B0007 malformed-waiver | a waiver says why a person accepts a fault |
| 🔴 B0069 test-declaration | it claims a security control |
| 🔴 B0099 undeclared-access | it grants access |
| 🔴 B0100 exclusive-waivers | a waiver says why a person accepts a fault |

**A test made from an example proves nothing new.** `blue test` already runs the example. So a fix of
B0088 to B0096 says its source, and the test pays the rule, not a second piece of evidence.

**Today's answer is never a source.** A fix that runs the code and writes down what it said would lock a bug in.

## 5. Never applied by `--fix`

One list in blue, `NEVER`, read before any proof.

| | Why |
|---|---|
| B0099 | it grants access |
| B0069 | it claims a security control |
| B0082 with `dyn` | it removes the check the file asked for |
| any waiver, written or deleted (B0007, B0100) | it says why a person accepts a fault. B0008, which deletes a waiver that covers nothing, is machine-applicable today and stays so |
| a deletion of code that runs | B0053's deletion is offered, never applied |

## 6. The judges

Each is seen red once, on a fault planted in the judge's own subject.

| Judge | Says no when |
|---|---|
| tests hold | a corpus file's test result changes after an applied fix |
| settled | a second `--fix` changes a byte |
| shapes | a rule no seed reaches is not right on five programs, or writes where no proof holds |
| seeded faults | one applied fix is not the original. It counts right, wrong and left to the person, per rule |
| repeatable | two runs, or two orders of the same candidates, choose differently |
| reasons | an applied fix prints no proof, or names a source line that does not hold the fact |
| never | a fix on the `NEVER` list is applied, or a signature of `dyn`, though its fixer claims a proof |

**0 wrong is a sample, not a law.** 0 wrong in *n* seeded faults means a true rate up to about 3 in *n*, at
95% confidence. A rule seeded fewer than 300 times prints its *n* beside its 0.

## 7. Doors and cost

| Door | What it does |
|---|---|
| `blue check` | runs no proof; the line says `--fix` writes a suggestion only once proved |
| `blue check --format json` | unchanged: the two values of `applicability` |
| `blue check --fix`, the editor's "fix all" by name | one function (`blue_lang_mondou::settle`): candidates, proof, choice, write |
| `blue check --fix`, at the end | one list of what is left: pick one, needs a fact from you, never applied |
| `blue check --pick ID FILE` | applies one choice of that list |
| typing, and the menu a cursor opens | run no proof |

**What refuses the file is settled first.** A finding a rule only counts can be the shadow of a fault: with a
call misspelled in a test, the definition looks untested. Such findings wait until the file checks; the
output says how many wait. The first seeded run added two tests this way (2 of 43 applied fixes), and
`a_counted_finding_waits_for_what_refuses_the_file` holds the repair.

**What one run costs.** A fix is tried on a copy of the file, and a copy costs what the file is long. Fixes the
tests only have to agree with share one run of the tests; a fix a test must decide runs them for each candidate.

| File, release build | Fixes tried | Whole `check --fix` | Was |
|---|---|---|---|
| 214 KB, no fault | 0 | 1.0 s | 1.5 s |
| 214 KB, 40 misspelled calls | 18 | 7.5 s | 23.9 s |
| 488 KB, 399 tests, one misspelled call a test decides | 2 | 9.6 s | 10.8 s |
| 488 KB, 40 misspelled calls | 8 | 11.3 s | 81.3 s |
| 488 KB, 40 untested definitions with an example | 8 | 21.9 s, 8 applied, 32 named as untried | 57.2 s, 40 applied |

A run tries 4,000,000 bytes of copies in all, at least 4 fixes and at most 256; `--proofs N` names another number. What is past the limit stays a suggestion, and the output counts it: `not tried in this run`, or
`"left":"untried"` in JSON.

**What the program prints is dropped.** A proof runs the file's tests, and the answer of `--fix` is on the same
stdout. So the top level, the tests and the processes they start write to nothing while a proof runs.
`what_the_program_prints_is_not_in_the_answer` holds it: the corpus run found two files whose prints sat inside the JSON.

## 8. Units, in order

| | Unit | Done when |
|---|---|---|
| J0 | the proof on a copy, `NEVER`, `CRITERIA`, the reasons, and the six judges | each judge has been red; no rule decides yet |
| J1 | the 12 provable | seeded faults: 0 wrong applied |
| J2 | the missing facts, from examples and tests | as J1; every source line is checked |
| J3 | the choices, "only" before "told" | as J1 |

## 9. Rulings (2026-12-29)

| # | Question | Ruling |
|---|---|---|
| Q1 | Several candidates mean the same. Do the criteria pick and apply? | ✅ yes, when "the same" has a ground: the same definition reached, the same expanded form, or an engine's proof. Tests that pass are not a ground: then it is a ranked choice for the person |
| Q2 | Rename a public name of a published package? | ❌ no, unless every caller is in this repository and moves in the same run; the `legacy_names` row stays too |
| Q3 | Delete the waiver B0100 names? | ❌ no: offered, never applied |
| Q4 | Run the file's host-free tests? | ✅ yes, under the step budget, on the copy in memory. A declared flag turns it off, and the output says when tests decided |

## Wrong suggestions of v0.0.313 and v0.0.314, repaired here

v0.0.313 (measured) and v0.0.314 (inferred: the code of both rules is byte for byte the same) offer these two in `blue check --format json`, which an editor reads, marked `maybe-incorrect`. Their `--fix` writes neither.

| Rule | It offers | Right |
|---|---|---|
| B0043 | `ro_euro_text` becomes `eutext`: the prefix is cut wherever it stands | `euro_text` |
| B0053 | `drop(n, xs)` or `take(n, xs)` as a statement: `n = drop(n, xs)` | `xs = drop(n, xs)` |

## Known failures, and what was not checked

Read on `91cb449c`, on Linux x86_64, crate by crate with two test threads. "Main" is a clean `65484929`, the commit this work sits on, run with the same command.
**Measured** means a run showed it. **Inferred** means it was read in the code or in a log.

### Every red

| | Red | Cause | Main |
|---|---|---|---|
| 1 | `blue-lang-wasm`, `held::tests::one_ask_leaves_nothing_for_the_next` | 🔴 **a fault in the product.** A program kept open remembers what one question wrote with `set!` or into a top-level `cell`, and the next question reads it (measured on main; the `cell` by a new test that is not in this work). The fork each question runs on refuses direct writes, but a function defined in the program still holds the unsealed variables (inferred, from the evaluator's code) | ❌ red too |
| 2 | `blue-lang-wasm`, `program::tests::a_host_word_is_a_breach_and_a_held_run_refuses_it_before_it_runs` | a stale test: it writes `now()`, which B0023 refuses, so the program never reaches the host (measured, from the message) | ❌ red too |
| 3 | `blue-lang-runtime`, `a_witness_sees_the_sys_words_as_the_host_s_only_where_the_build_lacks_them` | the build: alone, the crate has no `host` feature, and a second copy of the runtime binds the words (inferred, the reason `nix/rust-tests-off.nix` gives). With `threshold`, as the gate builds it, it passes (measured) | ❌ red too |
| 4 | `blue-lang-runtime`, `provide::tests::a_scoped_provider_binds_every_name_of_its_capability_under_its_alias_and_leaves_the_bare_name_to_the_frame` | red only when `runtime`, `wasm` and `cli` are built together (measured): `threshold_deal` is not bound. The build has `host` and no `threshold` (inferred) | ❌ red too |
| 5 | `every_bidama_passes_its_own_tests`: 10 problems in `fuuin` | the build has no `threshold`: 1 of 11 tests passes without it, 11 of 11 with it (measured) | ❌ red too, the same lines |
| 6 | the same test: 1 problem in `kakehashi/tehai`, "a run end to end, with a machine that cannot answer" | the test takes the loopback address for a machine that is down, so the host decides the result. With an `ssh` that answers: 134 of 135. With an `ssh` that refuses: 135 of 135 (measured, at the pinned `2d77a5a`) | ❌ red too, the same two lines |

All six fail on main with the same message, so this work does not cause them. What became of them:

| | Now | By |
|---|---|---|
| 1, 2 | 🔴 not repaired here | the repair is on branch `held/asks-apart` and waits for the leak below: it loads some programs again for each question, and a program that leaks would then keep a whole copy for each |
| 3, 4, 5 | ➖ as before | the build, not the product |
| 6 | ✅ repaired | the lock pins `f6d468c` |

Reds 5 and 6 were run with fresh
builds of both commits, on the bidamas that blue's lock pins. Red 6 is repaired in the bidama's own repository
([`f6d468c`](https://github.com/pleme-io/bidama-kakehashi/commit/f6d468c)), and the lock pins that revision.

### What no check runs

| | Not run by the checks of a landing | What we know |
|---|---|---|
| 🔴 | the tests of `blue-lang-wasm`, all of them | the checks build its module and never run its tests. The gate leaves them to CI's `cargo test`, and that step is off (`nix/ship-tier.json` says `"tests": "nix"`). So reds 1 and 2 stay invisible in a green landing. The checks that run them are on branch `held/asks-apart`, with the repair |
| ➖ | `blue-lang-pkg`: `every_bidama_passes_its_own_tests` | off for its cost. Run here: reds 5 and 6 |
| ➖ | `blue-lang-runtime`: red 3 | off by name |
| ➖ | `blue-lang-cli`, 9 tests on every system: `a_program_slow_only_by_cheap_calls_records_once_then_runs_without_the_store`, `one_program_in_the_cli_and_in_a_page_served_by_blue_gives_one_receipt`, and the 7 on line one of a script | off by name, 8 for the build sandbox and 1 for wall-clock time. All 9 passed in our run (on `63d864eb`, the same product code) |
| ➖ | `blue-lang-cli`, 3 tests on macOS: the ones on ctrl-c | off on macOS only, where they fail in the build sandbox. On Linux the gate runs them, and they passed in our run |
| 🔴 | `purity-ledger` (`gen/purity.b`) | red on `167b61e7` (measured): 17 crates hold more hand-written Rust bytes than recorded, and 2 have no row. In quarantine since 2026-12-07 (`nix/check-tiers.nix`), so no landing runs it. |
| 🔴 | `mutation-census` (`gen/mutation-census.b`) | red on `167b61e7` (measured): it wants 500 blue files to read and finds 296, since the bidamas moved to their own repositories. In quarantine too |

The list and its reasons: `nix/rust-tests-off.nix`. This work adds no row to it and takes none out.

### What was not checked about this work

- **Real code showed two rules.** Only B0090 and B0091 were applied in the copy of 1,262 programs. The other 26 were seen on planted faults only: seeded ones, witnesses and written shapes.
- **77 of the 1,262 files are unread:** they import a bidama that is not in the copy. 11 more were read in a later run: 18 findings, 0 applied.
- **34 findings there were not tried** (the limit of one run), and **157 wait for a later run**, because the file does not check yet.
- **Clippy did not check this change.** An extra run with every warning an error stopped in `blue-lang-syntax`, a crate this work does not touch, on two errors.
- **Tests behind a feature were not in our crate runs.** They used no features; the gate builds `blue-lang-cli` with `threshold` and `heapless`, and `blue-lang-runtime` with `threshold`. `tests/synod.rs` is one that only the gate runs.
- **macOS was not run.** Every number here is from Linux.

### What the released versions get wrong, and this work repairs

⚠️ **v0.0.313 and v0.0.314 suggest a wrong fix for B0043 and for B0053.** Their `--fix` writes neither, but an editor offers them.
The table is in "Wrong suggestions of v0.0.313 and v0.0.314, repaired here".

### What a run keeps in memory

🔴 **v0.0.315 and earlier keep a whole program in memory after a run when one function of it has one of these shapes.** Not repaired here.
Measured on macOS, on a program of 400 small definitions, by the peak memory of many runs in one process
(`blue test --rerun`). The first, second and last row, and a map under a top-level name, were run on a build of `973efe37`; the other
top-level shapes on an older build. That build pins `tatara-lisp-eval` 0.4.33, as v0.0.313 to v0.0.315 do, so for those three it is
inferred from the same evaluator.

| | Shape | Kept for each run |
|---|---|---|
| 🔴 | a local function, and a lambda handed to another blue function in the last call: `owner = (i) -> i + 1`, then `flat_map(xs, (s) -> [owner(s)])` | about 700 to 880 KB |
| 🔴 | a map or a cell of functions inside a function | about 700 KB |
| 🔴 | a map, a list or a cell of functions under a top-level name, or `partial`, `memoize` or `compose` there | about 310 to 350 KB |
| ✅ | the same call, but not the last one | no growth seen |

It grows inside one run too: about 1.2 KB for each call of the first shape. The evaluator (`tatara-lisp`) frees a scope only when it
can prove that nothing reaches it, and in these shapes the proof fails or is never tried again. In `gen/split.b` the function
is `names_rows`.

### What `--fix` leaves, on purpose

- 🟡 **23 rules** stay with the person, with ranked choices or one question (§4.2).
- 🔴 **4 rules** are never applied, whatever the proof: B0007, B0069, B0099, B0100 (§4.3). B0082 never writes `dyn`.
- **0 wrong is a sample, not a law** (§6). Two samples, and "wrong" is not the same in both:

| Sample | Wrong means | Read | Applied | Wrong | Left to the person |
|---|---|---|---|---|---|
| a copy of 1,262 programs, as people wrote them (on `63d864eb`; `91cb449c` changes one test file and this document) | a test that passed no longer does, or a second run changes the file. This does not compare a fix with what the author meant | 1,174 | 2,240 | 0 | 14,307 |
| faults seeded in this checkout's own programs, one at a time (on `91cb449c`) | the fixed program is not the original one, and no source line states the fact that was written | 73 | 279 | 0 | 313 |

**73 programs tested; 30 more files do not check on their own and were not tested.** The sample takes 103 of the
206 files, every second one. Of the 30, 25 are tables (24 in `spec/rows`, and `spec/gaps/gaps.b`) whose words `row`
and `gap` are not bound in the file itself. 5 are small bidamas in `spec/bidamas`: 4 refused by B0058, B0019 or B0083, and one whose import is not found.

The seeded faults, per rule. Each rule has fewer than 300, so its 0 is weak alone:

| Rule | Right | Wrong | Left | | Rule | Right | Wrong | Left |
|---|---|---|---|---|---|---|---|---|
| B0001 | 52 | 0 | 84 | | B0062 | 0 | 0 | 12 |
| B0006 | 11 | 0 | 134 | | B0072 | 0 | 0 | 31 |
| B0011 | 16 | 0 | 25 | | B0088 | 5 | 0 | 2 |
| B0017 | 83 | 0 | 4 | | B0089 | 5 | 0 | 0 |
| B0039 | 76 | 0 | 4 | | B0090 | 8 | 0 | 0 |
| B0040 | 3 | 0 | 17 | | B0097 | 17 | 0 | 0 |
| B0061 | 3 | 0 | 0 | | | | | |

B0062 and B0072 were never applied here, so this sample says nothing about their fixes.

## 10. Follow-ups, in order

| | What | Why it is not in yet |
|---|---|---|
| F1 | the joint copy: every fix a test must decide, judged together | below |
| F2 | what a run of a file's tests keeps in memory | found: the leak in "What a run keeps in memory". The 33 MB for each run on a file of 399 tests, measured before, are not yet tied to it |
| F3 | the editor's live evaluation gives its run no place to print either (`sink: None` in `crates/blue-lang-lsp/src/live.rs`) | read in the code, not seen to break the editor's protocol; it was so before this work |
| F4 | an "end this program" call in `tatara-lisp`, which frees the frames of a run that is over | the last part of the repair of the leak above; blue then calls it after each run, failed and stopped ones too |

**F1. Two typos hide each other.** One misspelled call in a file is applied when a test decides it. With a second
one in another function, the copy that repairs the first still does not check, so its tests cannot run, and
both are left:

| Faults in the file | Today |
|---|---|
| one typo, a test covers it | 🟢 applied |
| two typos in two functions, a test covers each | 🟡 both left |

The repair is one copy that holds the first choice of every such fix, then one copy for each other candidate.

- **Cost:** about 80 lines of Rust, and 1 + Σ(1 + alternatives) copies, each with a run of the tests. It needs a limit of its own.
- **Judge:** a seeded mode with two faults at once, 0 wrong applied. One fault at a time cannot show an error here.
