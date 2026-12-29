---
kind: explanation
summary: "which suggested fixes `blue check --fix` may decide itself: a fix is applied when a proof holds on that file, the criteria choose between fixes proved equal, and a missing fact stays with the author (design, 2026-12-29)"
---

# Fix judgement: when `--fix` decides

🟡 **DESIGN, ruled 2026-12-29 (§9), nothing built.** Read at `ca875017` (v0.0.313). Up: [DIAGNOSTICS.md](DIAGNOSTICS.md) · Across:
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
- **"Same" is never shown by tests.** It is the same definition reached, the same expanded form, or an engine's proof.
- **Every proof ends the same way:** the file is read and checked again, no finding is new, and the tests give the results they gave.
- **The proof runs on a copy in memory.** The file is written once, after it.
- **Tests run with no host access**, under a step budget. An `:integration`, `:e2e` or `allow:` test never runs because someone typed `--fix`. If only such a test could tell, there is no proof.

## 3. The criteria, one table in blue

One list, `CRITERIA`, beside the fixers in `bidamas/zenbu/cli`. Rust carries candidates in and the choice out, and holds no weight.

| Order | Criterion | Measured by | Better |
|---|---|---|---|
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
🟢 can be applied when its proof holds · 🟡 in part · 🔴 never applied.

### 4.1 Provable: 12

| Rule | Proof | Needs | Stays a suggestion when |
|---|---|---|---|
| 🟡 B0013 prefixed-definition | same | every use in the package moved; `legacy_names` row | the package is published: a caller elsewhere breaks until it is fixed |
| 🟡 B0014 mangled-namespace | same | as B0013 | as B0013 |
| 🟢 B0017 duplicate-definition | same | the first definition is never called before the second replaces it | top-level code between the two calls it |
| 🟡 B0022 legacy-misuse | same | two rows of one form merged, rows kept | the date is wrong: which version did the rename is a fact |
| 🟢 B0039 duplicate-test-name | same | a free title | the title is named elsewhere in the repository |
| 🟢 B0040 identifier-case | same | scope of the name; every use moved | the name is public in a bidama, or is read from a string |
| 🟢 B0043 prefixed-program | same | the file is a program, imported by nothing | another file loads it |
| 🟢 B0063 nullary-as-function | only | the callee only calls the parameter; the bare name's value is known not to be a function, so today's call always fails | that value's kind is not known |
| 🟡 B0064 unformatted-producer | only | the text written is a literal that parses, or a test writes it | the text may not parse, or a golden file holds the old bytes |
| 🟡 B0071 evaluator-name | same | bare calls keep the builtin, as they do today | a caller names it with its qualifier |
| 🟢 B0073 computed-use | same | the path is bound once, to a literal, above the `use` | it is bound twice, or computed |
| 🟢 B0097 fake-without-seam | same | the test gives the same result without `fakes:` | the test does not run without the host |

### 4.2 A real choice: 22

| Rule | Candidates | What can rule them out | Applied on |
|---|---|---|---|
| 🟡 B0001 unbound-name | near names in scope; a missing `use` | arity, types, a test | told |
| 🟡 B0003 return-type-mismatch | change the annotation; convert the value | typed callers, a test | told |
| 🟡 B0004 operand-type-mismatch | change the parameter's type; convert the operand | typed callers, a test | told |
| 🟡 B0005 argument-type-mismatch | convert the value; swap two arguments | only one order fits the types | told |
| 🟡 B0006 syntax-error | up to three ways to close | layout, no new finding, a test | told |
| 🔴 B0007 malformed-waiver | delete; complete it | nothing: a waiver is the author's | never |
| 🟡 B0009 ambiguous-name | one per import | arity, types, a test | told |
| 🟡 B0011 no-such-definition | the level's definitions | arity, types, a test | told |
| 🟡 B0020 package-as-value | the level's definitions | the level has one that fits | told |
| 🟡 B0041 main-guard | `main`; leave the guard | every known run sets the variable | only |
| 🟡 B0048 undeclared-field-read | declare the field; a near declared field | the schema type lacks it, or no declared field is near | told |
| 🟡 B0050 field-not-in-schema | the type's fields | closed set; types of the reads | only, told |
| 🟡 B0051 enum-mirror | the enums with these values | exactly one enum has exactly this set; the label texts are a fact | only |
| 🟡 B0052 query-text | the same operation, composed | the composed text prints the same operation | same |
| 🟡 B0053 discarded-value | bind it; delete the line | a test tells them apart | told |
| 🟡 B0061 undeclared-option | the keys the function reads | closed set; keys already passed; kinds | only, told |
| 🔴 B0069 test-declaration | the catalog's controls | nothing: it claims a control | never |
| 🟡 B0080 return-position | the value here; leave the outer function | a test tells them apart | told |
| 🟡 B0082 strict-signature | the inferred type; `-> dyn` | the inferred type is not `dyn` | only; `dyn` never |
| 🟡 B0098 raw-environment-read | a new model; a knob in the file's model | the package has one model; same default | same |
| 🔴 B0099 undeclared-access | the effects it reaches | nothing: it grants access | never |
| 🔴 B0100 exclusive-waivers | delete one of two | nothing: a waiver is the author's | never |

### 4.3 A missing fact: 21

| Rule | The fact | Where the author may have written it | Otherwise |
|---|---|---|---|
| 🔴 B0056 undocumented-definition | what it is for | nowhere a program can trust | red |
| 🟢 B0057 doc-without-example | an example | an assertion of a test in the file | red |
| 🔴 B0058 undocumented-bidama | what the bidama is for | the example only, from a definition's `@doc` | red |
| 🔴 B0059 placeholder-doc | what it says | nowhere | red |
| 🟡 B0062 argument-kind | the right value | a local of that kind, when a test tells | red |
| 🟡 B0072 call-arity | the missing argument | an example or test making the same call in full | red |
| 🟡 B0079 record-fields | the missing field | as B0072 | red |
| 🔴 B0081 union-arms | what the arm answers | nowhere; an `else` elsewhere is not a source | red |
| 🔴 B0083 untested-effect-point | what the host answers | nowhere: the test needs the host | red |
| 🔴 B0084 untested-seam-point | what the host answers | nowhere: the test needs the host | red |
| 🔴 B0085 untested-rendering | what comes out | nowhere | red |
| 🔴 B0086 untested-service | what comes out | nowhere | red |
| 🔴 B0087 untested-binding | what comes out | nowhere | red |
| 🟢 B0088 assertionless-test | the answer | the `@doc` example of the same call | red |
| 🟢 B0089 tautological-assertion | the answer | the `@doc` example of the same call | red |
| 🟢 B0090 untargeted-definition | the answer | the definition's own `@doc` example | red |
| 🟡 B0091 unexpected-raise | an input that is refused | a `@doc` example that shows the refusal | red |
| 🟡 B0093 unsliced-assertion | the call under test | an example with the same answer, when one only | red |
| 🟡 B0094 unbuilt-variant | the arm's fields | a `@doc` example that builds the arm | red |
| 🟡 B0095 optional-shape-untested | the answer with every argument | a `@doc` example with every argument | red |
| 🟡 B0096 flag-one-state | the answer in the other state | a `@doc` example of that state | red |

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
| seeded faults | one applied fix is not the original. It counts right, wrong and left to the person, per rule |
| repeatable | two runs, or two orders of the same candidates, choose differently |
| reasons | an applied fix prints no proof, or names a source line that does not hold the fact |
| never | a fix on the `NEVER` list is applied |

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
output says how many wait. The first seeded run added two tests this way (2 of 41 applied fixes), and
`a_counted_finding_waits_for_what_refuses_the_file` holds the repair.

One proof is at least one more check of the file and one run of its host-free tests. Not measured yet:
the first unit measures it on an ordinary file and on `gen/land.b`, then sets the budget for candidates
and steps. Over budget means a suggestion, said aloud.

## 8. Units, in order

| | Unit | Done when |
|---|---|---|
| J0 | the proof on a copy, `NEVER`, `CRITERIA`, the reasons, and the six judges | each judge has been red; no rule decides yet |
| J1 | §4.1, the 12 provable | seeded faults: 0 wrong applied |
| J2 | §4.3, facts from examples and tests | as J1; every source line is checked |
| J3 | §4.2, the choices, "only" before "told" | as J1 |

## 9. Rulings (2026-12-29)

| # | Question | Ruling |
|---|---|---|
| Q1 | Several candidates mean the same. Do the criteria pick and apply? | ✅ yes, when "the same" has a ground: the same definition reached, the same expanded form, or an engine's proof. Tests that pass are not a ground: then it is a ranked choice for the person |
| Q2 | Rename a public name of a published package? | ❌ no, unless every caller is in this repository and moves in the same run; the `legacy_names` row stays too |
| Q3 | Delete the waiver B0100 names? | ❌ no: offered, never applied |
| Q4 | Run the file's host-free tests? | ✅ yes, under the step budget, on the copy in memory. A declared flag turns it off, and the output says when tests decided |
