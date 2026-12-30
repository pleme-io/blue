---
kind: explanation
summary: how blue compiles, where each layer saves time, and the blueshift dial that makes context pay for itself
---
# How blue compiles, and why it is fast

**At stake:** blue is short and untyped by default, so it should compile faster than Go. It
did not: a change to the Rust core made a land take 30 to 40 minutes, and plantao's prompt
hook spent 196 of 215 ms re-checking a program that had not changed (2026-12-08). The time
was never in blue. It was in work blue repeated. This page is the map of where that work is
removed, layer by layer, and the one rule that keeps it removed.

```mermaid
flowchart TB
  subgraph N["Layer 1 · nix: which derivations rebuild"]
    S0["stage0: checks and hooks run on a pinned released blue"]
    CI["core-inputs: the core reads only crates/, spec/rows, Cargo files"]
    BD["one derivation per bidama"]
  end
  subgraph P["Layer 2 · process: which stages rerun"]
    PO["check-once: a whole program cached by its inputs"]
    FC["per-form check cache: one entry per top-level form"]
  end
  subgraph D["Layer 3 · definition: what each form pays"]
    DIAL["the blueshift dial: dynamic → annotated → checked → restricted"]
  end
  N --> P --> D
```

## 1. The pipeline (the one order)

**parse → resolve → check → erase → run**, owned by `blue-lang-runtime::pipeline`, never
assembled by a caller ([agents.md](agents.md), "The pipeline is the architecture"). What a
def owes is judged at check, and a proof may take code out of what is compiled
([OBLIGATION-ENGINES.md](OBLIGATION-ENGINES.md) §10). Erase
also fuses, folds and indexes when the program allows it. Stage costs are in
[PERFORMANCE.md](PERFORMANCE.md) §1.2; read them with `blue run --timings`.

| Stage | Cost on plantao's `inbox.b`, 1,663 lines (ms) |
|---|---|
| resolve | 39 |
| check | 69 |
| erase | 87 |
| total | 215 |

## 2. Layer 1 — nix: rebuild only what a change reaches

| Lever | What it saves | State |
|---|---|---|
| stage0 | a Rust change rebuilds no pure-blue check; a `.b` change builds no Rust | ✅ `flake.nix` `checkCoreFor`, lock `checks-on-stage0` |
| hook on stage0 | a push or `git land` starts no core build | ✅ `.githooks/blue`, lock `hooks-on-check-blue` |
| core-inputs | a `.b` file, a pin or a generated table outside `crates/` never enters the core | ✅ `flake.nix` `core-inputs` |
| stage0 for bidama repos | a bidama's checks never build blue's Rust | ✅ `nix/project.nix`, `nix/ship-tier.json` `checks.project`, lock `project-checks-on-stage0` |
| CLI programs out of the core | an edit to `blue status` and its kin builds no Rust | ✅ `bidamas/zenbu/cli/`, lock `core-inputs` (red on any `.b` under `crates/`) |
| Rust-lines ratchet | the core only shrinks: a rise fails, a fall over 100 lines is banked | ✅ `checks.rust-lines`, `blue gen/rust-lines.b record` |
| interface cutoff | a body edit that keeps a typed interface re-checks one file and stops | ❌ [BUILD-ASSURANCE.md](BUILD-ASSURANCE.md) §2a |

Rules: [agents.md](agents.md), "Blue builds blue".

## 3. Layer 2 — process: never check the same thing twice

| Lever | Key | State |
|---|---|---|
| per-form check cache | binary identity + the form's tree digest | ✅ `crates/blue-lang-runtime/src/check_cache.rs`, `BLUE_CHECK_CACHE` |
| check-once | binary identity, settings, every source text and where each `use` resolved | ✅ `crates/blue-lang-runtime/src/program_cache.rs`, `BLUE_PROGRAM_CACHE=off`; plantao inbox.b 229.8 ms → 42.5 ms on a hit |
| faster hit | the 83 loader questions replayed (24 ms) and the tree decode (20 ms) of a hit | ❌ target 15 ms: one `LoadPath::first_match` per root, a binary tree codec |
| resolve once per run | one resolution shared by check and erase | ❌ [PERFORMANCE.md](PERFORMANCE.md) §3.5 |
| shared bidama analysis | a bidama's checked result read from its derivation | ❌ [PERFORMANCE.md](PERFORMANCE.md) §3.6 |

A cache hit is the same check, not a skipped one. It is valid only when every input that fed
the check is identical. Anything less is a stale answer that looks green.

A per-form hit is not free: its key needs the form lowered and hashed, and on cheap forms the
key costs what the check would. 12,000 untyped definitions, one check, warm store:

| Check cache | check | erase | check + erase |
|---|---|---|---|
| on, every form a hit | 345 ms | 75 ms | 420 ms |
| off | 235 ms | 178 ms | 413 ms |

Read stages as a sum: with the cache on, lowering moves from erase into check, so check alone
looks 47% slower while the run is unchanged. The cache pays on forms whose check costs more
than their key: typed forms, the saturation passes. Its key path is now one hash call per
form and no list per tree step (1,124 → 1,072 ms total); locks:
`a_tree_digest_is_the_one_stored_keys_were_made_with` (stored keys stay valid),
`a_path_reaches_the_node_the_child_lists_name_and_nothing_past_them`.

## 4. Layer 3 — the blueshift dial: pay only for what is shifted

Each **definition** sits on a rung, and its rung sets both its compile cost and its run
speed (operator, 2026-12-09: *"an iterative slow down where max contextualness is max
speed"*).

| Rung of one definition | It pays at compile time | It buys at run time |
|---|---|---|
| `dynamic` | parse, resolve, erase | the walker |
| `annotated` | + reading its types | + known shapes |
| `checked` | + its type check | + checks removed, slots |
| `restricted` | + declared, content-addressed inputs | + the compiled postures (VM, native) |

The rules:

1. **Cost is per definition.** A typed definition pays for its own check. An untyped one
   beside it in the same file pays nothing for it. A file never pays for its strictest form.
2. **Two curves, both monotone.** Each step of context adds one step of compile cost and
   buys one step of run speed and one step of rebuild cutoff
   ([BUILD-ASSURANCE.md](BUILD-ASSURANCE.md) §2a).
3. **Shifting changes where code runs, never what it means** ([BACKENDS-ABI.md](BACKENDS-ABI.md)
   §8). Every lever is a setting with an off switch (`BLUE_FOLD`, `BLUE_NATIVE`,
   `BLUE_DOOR`, …); none is a rewrite.

State: the rungs are typed and reported (`blue shift FILE`). Rule 1 is measured on a file
of 300 definitions (check stage, best of 7, 2026-12-09):

| Typed of 300 | Before | After |
|---|---|---|
| 0 | 25.0 ms | 25.1 ms |
| 1 | 30.3 ms ❌ | 25.5 ms ✅ |
| 30 | 30.6 ms | 26.2 ms |
| 300 | 34.4 ms | 34.2 ms |

The first typed definition walked every untyped one at the boundary; now the boundary walks
only a form that names a typed definition (lock:
`an_untyped_definition_that_names_no_typed_one_costs_the_boundary_nothing`).

Cost is also linear in file size. Three stages were quadratic, each a scan from the start
of the file per definition; each is now an index built once (best of 3, 2026-12-09):

| Definitions | Before | After |
|---|---|---|
| 300 | 61 ms | 51 ms |
| 1200 | 369 ms | 181 ms |
| 3000 | 1610 ms ❌ | 464 ms ✅ |

Locks: `formatting_grows_linearly_with_the_number_of_definitions`,
`locating_many_spans_in_one_file_scans_its_text_once`,
`a_bare_call_two_forwards_share_unfolds_to_neither`.

An unchanged file also skips its layout pass. `blue run` lays out a file with name
resolution, which is a full check; the verdict "already canonical" is now kept in the
program cache beside the dependency answers it rests on, and a changed dependency
re-runs it (`BLUE_PROGRAM_CACHE=off` turns it off). Warm run of 3000 definitions:
320 ms ❌ before, 78 ms ✅ after (lock:
`a_canonical_layout_is_recalled_until_a_dependency_answers_differently`).

A large file is recalled too. The store holds at most 16 MB in one bucket and drops a larger
entry without an error, so a program whose stored form passed 16 MB (about 5000 definitions)
was compiled again on every run, and each run paid to encode an entry it never kept. Its
trees are now kept in parts of about 4 MB; a program of one part keeps it beside its entry,
so a small file reads one file as before (warm, median of 9 or 25, 2026-12-10):

| Definitions | Before | After |
|---|---|---|
| 300 | 11.3 ms | 11.3 ms |
| 3000 | 79 ms | 75 ms |
| 12000 | 801 ms ❌ | 381 ms ✅ |

Lock: `a_program_larger_than_one_buckets_share_is_recalled_and_a_lost_part_is_rewritten`.

A recall then loads those parts together, one thread each, since each part's checksum is
verified as it loads: 12,000 definitions 372 to 329 ms, 3000 77 to 71 ms, 300 unchanged
(warm, median of 11; lock: `a_recall_loads_the_parts_of_a_large_program_together`).

A recall reads each tree from a compact binary form, not JSON. The JSON form built a value
per node, parsed it and dropped it, and that was the largest cost of a warm run. The binary
form is a tag, a span and the payload, about a quarter of the bytes, so the store also
reads and checksums less (warm wall time, median of 9, 2026-12-10):

| Definitions | Before | After |
|---|---|---|
| 300 | 28.1 ms | 23.5 ms ✅ |
| 3000 | 174.5 ms | 141.2 ms ✅ |
| 12000 | 721.8 ms | 579.7 ms ✅ |

An eval-heavy program is unchanged (263 ms). Format v3, so v2 entries are ignored.
Lock: `a_stored_tree_reads_back_as_it_was_written_in_a_quarter_of_its_json`.

A warm run also skips the memo's plan. Once the memo store holds any result, every run
asked which of its definitions the store could answer, and to know their hashes it hashed
and walked the whole program again. Those hashes are a fact of the program, so they are
now kept beside its cache entry (`program_cache::derived`) and read back on a recall
(warm wall time, median of 9, 2026-12-10):

| Definitions | Before | After |
|---|---|---|
| 300 | 25.2 ms | 22.6 ms ✅ |
| 3000 | 133.2 ms | 104.1 ms ✅ |
| 12000 | 567.0 ms | 441.7 ms ✅ |

Lock: `a_value_derived_from_a_kept_program_is_derived_once_and_read_on_every_recall`.

An edit no longer costs a second slow run. A run whose evaluation took 20 ms or more is
marked slow, and the next run records it through the memo on the tree-walker. On the VM,
evaluation was timed with compilation inside it, so a file of many definitions was marked
slow for compiling, not for running, and the run after every edit paid for a recording
that found nothing to keep. Compiling for the VM is now its own stage (`compile` in
`--timings`), and only running counts (3000 definitions, one function edited, median of 5,
2026-12-10):

| Run | Before | After |
|---|---|---|
| the edit | 569 ms | 532 ms |
| the run after it | 308 ms ❌ | 99 ms ✅ |
| steady | 105 ms | 98 ms |

Lock: `compiling_for_the_vm_is_not_evaluation`.

A slow program's recording run asks the store once. The run that records a slow program
settles its text only when the store holds no costly result for any of its definitions,
and it asked that once per definition: each question listed the store's directories
again. The store is now opened once for every question in a run, for settling and for
rule COMPILE-TIME R8 alike (12,000 definitions plus a 300,000-element map, one line edited, median of
4, 2026-12-10):

| Run | Before | After |
|---|---|---|
| the edit | 2453 ms | 2468 ms |
| the run that records | 1269 ms ❌ | 561 ms ✅ |
| steady | 501 ms | 499 ms |

Lock: `settling_asks_the_store_once_for_every_definition`.

A canonical entry is rendered once on its way in. `blue run` admits its entry through the
formatter, then asks the layout pass whether name resolution spells anything differently
(a bare nullary call, a synonym, a script prefix). When nothing changes, the layout pass
rendered the same text a second time. It now reuses the formatter's last result for that
text, so an edit renders the file once (median of 5, 2026-12-10):

| Run | Before | After |
|---|---|---|
| edit, 3000 definitions | 519 ms | 452 ms ✅ |
| edit, 12,000 definitions and a map | 2495 ms | 2162 ms ✅ |
| cold, 12,000 definitions | 3028 ms | 1892 ms ✅ |
| cold, `k300` | 81 ms | 70 ms ✅ |
| steady, every workload | unchanged | unchanged |

Locks: `a_canonical_entry_is_rendered_once_on_its_way_in` and
`the_layout_of_an_entry_as_written_is_its_tree_rendered`, which holds the new layout to the
old one over the spec corpus and four respelled entries.

The layout pass resolves names; it does not check. To lay an entry out as resolved, the
pass needs the entry's name resolution and the diagnostics its waivers silence, and it ran
the whole check stage for them: rules, contracts, lowering, hashing and the reuse census.
An entry with no `# waive` comment has no waived diagnostic, so the pass now parses and
resolves it against the same name table and runs no rule; an entry with a waiver is checked
as before (median of 5, 2026-12-10):

| Run | Before | After |
|---|---|---|
| edit, 3000 definitions | 441 ms | 341 ms ✅ |
| edit, 12,000 definitions and a map | 2144 ms | 1740 ms ✅ |
| cold, 12,000 definitions | 1834 ms | 1447 ms ✅ |
| cold, `k300` | 76 ms | 53 ms ✅ |
| steady, every workload | unchanged | unchanged |

Locks: `an_entry_that_waives_nothing_is_laid_out_without_the_check_stage`, and the layout
corpus lock, now over `spec/` and `gen/` and a waived entry.

The memo store opens only the buckets it holds. COMPILE-TIME R8 asks the store, for every pure definition,
whether it holds a costly result, and each question opened that definition's bucket file: a
warm run of 12,000 definitions tried 12,000 files against a store holding one. The store now
lists its directory and its shared roots once (`Store::held`), and a bucket it does not hold
answers no without a read (median of 9, store holding one bucket, 2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 12,000 definitions | 435 ms | 419 ms ✅ |
| warm, 3000 definitions | 104 ms | 99 ms ✅ |
| warm, `evalbench` | 263 ms | 257 ms ✅ |

Lock: `a_store_reads_only_the_buckets_it_holds` (200 questions, 1 read).

The VM's name pool interns in constant time (tatara-lisp 0.4.28). Compiling a program for the
VM interned every global name through a scan of the names already interned, so a program of N
globals cost N squared comparisons: three quarters of the warm compile of 12,000 definitions.
tatara-lisp-eval 0.4.28 indexes the pool by name, and blue requires it (median of 9,
2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 12,000 definitions | 424 ms | 314 ms ✅ |
| warm, 3000 definitions | 96 ms | 91 ms ✅ |
| `k300`, `evalbench` | unchanged | unchanged |

Lock: tatara-lisp-eval's `interning_many_distinct_names_is_linear` (100,000 names under 2 s),
and blue's floor `tatara-lisp-eval = "0.4.28"`.

A kept program keeps its door. `blue run` chose between the VM and the walker by walking every
form of the program for the constructs the conformance columns disagree on, on every run: a
third of a warm run of 12,000 definitions once the name pool was fixed. The door is now kept
with the program (`door::choose_kept`, the program cache's `door` row): the door, and every
name the walk asked the interpreter about with its answer. A recall asks those names again
and takes the kept door only when every answer is the same, so a run that binds other words
walks again (median of 9, door receipts identical, 2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 12,000 definitions | 337 ms | 274 ms ✅ |
| warm, 3000 definitions | 98 ms | 83 ms ✅ |
| `k300`, `evalbench` | unchanged | unchanged |

Lock: `a_kept_program_chooses_its_door_once_while_the_names_it_asked_answer_the_same` (red when
the door is never kept: two walks; red when the answers are not asked again: the kept VM door
where the walker is chosen).

The VM door runs the program it holds. `eval_on_vm` deep-copied every erased form of the program
on every run, only to append the `main` call before expansion. Expansion is form by form, so the
program now expands in place and the `main` call after it; the copy is made only to place a fault
(median of 9, outputs identical, 2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 12,000 definitions | 263 ms | 253 ms ✅ |
| warm, 3000 definitions | 79.5 ms | 78.3 ms |
| `k300`, `evalbench` | unchanged | unchanged |

Lock: `the_vm_door_runs_a_program_without_copying_it` (red with an eager copy: 1 copy against 0).

`blue run` leaves its program for the exit. A run freed every tree of its program (the parsed,
lowered and erased forms) just before the process exited, where the exit reclaims them anyway.
`blue run` now turns `pipeline::leave_trees` on for its thread, and the program is left unfreed
at the end of the run. The interpreter is still dropped, since its drop removes scratch
directories and closes clients. Every host that runs more than once in a process (`watch`,
`replay`, `test`, sessions) keeps freeing. Off: `BLUE_LEAVE=off` (median of 9, outputs identical
on and off, 2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 12,000 definitions | 256 ms | 235 ms ✅ |
| warm, 3000 definitions | 76.7 ms | 71.0 ms ✅ |
| `k300`, `evalbench` | unchanged | unchanged |

Lock: `a_run_that_leaves_its_trees_frees_less_than_one_that_does_not` (red when the trees are
freed anyway: both runs free 4,074,638 bytes).

The VM shares its compiled bodies. tatara-lisp-eval 0.4.29 holds each compiled function of a
chunk once, behind a shared pointer: a run, the closures it makes and a parked process take the
same body, where 0.4.28 copied the whole body into every closure and every run (median of 9,
outputs identical, 2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 12,000 definitions | 228.7 ms | 200.1 ms ✅ |
| warm, 3000 definitions | 68.2 ms | 62.1 ms ✅ |
| `k300`, `evalbench`, typed `fib(27)` | unchanged | unchanged |

Lock: tatara-lisp-eval's `a_run_and_its_closures_share_the_compiled_bodies_of_the_chunk` and the
version floor in `Cargo.toml`.

An installed `blue` is one process. nix installed `blue` as a `makeBinaryWrapper`: a small
program that appended `BLUE_DIST`, `BLUE_CACHE_SHARED` and `PATH`, then started the real binary,
so every run paid two process starts. The installed `bin/blue` is now the binary itself, and it
reads the same suffixes from `share/blue/launch` beside it, with the wrapper's rule (a value
already in the list moves to its end). A core that does not read the file (the pinned stage0)
keeps the wrapper. Off: `BLUE_LAUNCH=off` reads no file (median of 28, outputs and `BLUE_DIST`
identical, 2026-12-10):

| Run | Before | After |
|---|---|---|
| `blue --version` | 9.1 ms | 7.0 ms ✅ |
| `blue run` of an empty program | 13.6 ms | 11.6 ms ✅ |
| `blue run` of typed `fib(27)` on the native tier | 15.2 ms | 13.2 ms ✅ |

Lock: `an_installed_blue_reads_its_launch_file_in_one_process` (red when `main` reads no file:
`unset` against `/from/launch`), and `a_suffix_appends_as_make_binary_wrapper_does`.
A run parses its entry once for its declarations, or not at all. `blue run` parsed the whole
entry a second time before every run, only to find its top-level `definput` declarations, even
when the pipeline then recalled the program from the cache with no parse. A declaration is the
word `definput` itself, so `inputs::declared_in` parses only a source that names it (median of
9, outputs and the parse-error message identical, 2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 60,000 definitions | 958 ms | 463 ms ✅ |
| warm, 12,000 definitions | 201 ms | 102 ms ✅ |
| warm, 3000 definitions | 62.4 ms | 37.8 ms ✅ |
| warm, `k300` | 17.8 ms | 14.8 ms ✅ |
| cold, 12,000 definitions | 1486 ms | 1446 ms ✅ |

Lock: `a_program_that_never_names_definput_is_not_parsed_for_declarations` (red when every source
is parsed: 1 scan against 0).

The formatter finds each documented form once. `doc::redocument` puts a file's `@doc` text back
on its formatted forms, and it searched every documented form for each form it placed: n²
comparisons, 3.6 billion for 60,000 definitions, run by the format gate on every edited file.
It now indexes the documented forms by span, the first match winning as before (median, outputs
identical, cold with `BLUE_PROGRAM_CACHE=off`, 2026-12-10):

| Run | Before | After |
|---|---|---|
| cold, 60,000 definitions | 10.3 s | 8.7 s ✅ |
| cold, 12,000 definitions | 1487 ms | 1373 ms ✅ |
| cold, 3000 definitions | 359 ms | 351 ms ✅ |
| warm runs | unchanged | unchanged |

Lock: `redocument_finds_each_wrapper_once_however_many_forms_there_are` (red with the search: 74,950
comparisons against 300 for 300 forms).

The check cache finds a result it has not yet written in one probe. Results waiting for the
store sat in one list per file, and each lookup scanned that list: n² comparisons for a file of n
definitions, in the check stage of every cold run. The cache now indexes the waiting results by
key; the list, and the order the store writes it in, is unchanged (median, outputs identical, cold
with `BLUE_PROGRAM_CACHE=off`, 2026-12-10):

| Run | Before | After |
|---|---|---|
| cold, 60,000 definitions | 8825 ms | 7771 ms ✅ |
| cold, check stage, 60,000 definitions | 3282 ms | 2912 ms ✅ |
| cold, 200,000 definitions, check stage | about 60 s | 9.2 s ✅ |
| 12,000 definitions and warm runs | unchanged | unchanged |

Lock: `a_pending_result_is_found_in_one_probe_however_many_share_its_bucket` (red with the scan:
125,250 probes against 500).

A large program is kept by the program cache. The store holds each bucket file to 16 MB and skips
an entry that does not fit, without an error. The cache cut every tree into 8 chunks whatever its
size, and the program record carried the whole source text, so from about 130,000 definitions a
chunk or the record was skipped and every run was cold. Now no stored piece is larger than 4 MB: a
chunk over that is split at a form boundary, and a record over it is stored as pieces beside the
chunks. A program that fit before keeps the same layout bytes (median, outputs identical,
2026-12-10):

| Run | Before | After |
|---|---|---|
| warm, 200,000 definitions | 14.0 s (never recalled) | 1.53 s ✅ |
| 3000 to 64,000 definitions, warm and cold | unchanged | unchanged |

Locks: `a_chunk_larger_than_a_part_is_stored_in_pieces_that_each_fit_and_read_back_whole` and
`a_program_larger_than_one_stored_entry_is_kept_in_pieces_and_recalled` (the test store refuses
an entry over 16 MB, as the real one does; red with either split removed), and
`a_program_whose_chunks_fit_keeps_the_layout_bytes_it_had`.

A large file keeps its check results. The check cache kept every result of a file in one bucket,
and the store holds a bucket file to 16 MB, so past about 35,000 definitions a file's results were
skipped and checked again on every run. A file's results now go in buckets of 2048 definitions;
the first bucket keeps the key it had, so a file of up to 2048 definitions is stored as before
(median, outputs identical, cold with `BLUE_PROGRAM_CACHE=off`, 2026-12-10):

| Run | Before | After |
|---|---|---|
| 64,000 definitions | 8134 ms (check 2490) | 7613 ms (check 2025) ✅ |
| 200,000 definitions | 27.5 s (check 8.9 s) | 24.7 s (check 6.4 s) ✅ |
| 3000 and 12,000 definitions, real bidamas | unchanged | unchanged |

Lock: `a_large_file_spreads_its_check_results_over_buckets_of_bounded_size` (red with one bucket per
file: 10,002 results in one bucket).

The memo asks its rules once per run. Before a run, the memo names the definitions it would
answer from the store, and for every definition it asked rules COMPILE-TIME R8 and COMPILE-TIME R14 whether they fire,
each answer reading the rules' off switches from the environment again. The answer depends only
on whether the store holds a costly result and whether the program is slow, so it is now asked
once for each of the two cases (median, outputs identical, warm, 2026-12-11):

| Run | Before | After |
|---|---|---|
| 64,000 definitions | 493 ms | 461 ms ✅ |
| 12,000 definitions | 107.1 ms | 103.8 ms ✅ |
| 3000 definitions | 38.8 ms | 37.8 ms ✅ |
| evalbench, k300 | unchanged | unchanged |

Lock: `the_memo_asks_its_rules_once_per_run_however_many_definitions_it_names` (red when each
definition asks: 1002 asks against 2).

The VM compiles a program in place when no form names a macro. Before compiling, the VM door
ran macro expansion over the whole program, which rebuilds every tree even when no macro
applies, and then dropped the copy. When no top-level form defines a macro and no list outside
a quote is headed by a macro name, expansion returns the forms as they are, so the door now
compiles them in place; any other program expands as before (median, outputs identical, warm,
2026-12-11):

| Run | Before | After |
|---|---|---|
| 64,000 definitions | 466 ms | 390 ms ✅ |
| 12,000 definitions | 101.8 ms | 88.2 ms ✅ |
| 3000 definitions | 37.6 ms | 34.7 ms ✅ |
| evalbench, k300 | unchanged | unchanged |

Locks: `the_vm_door_compiles_a_program_that_names_no_macro_without_expanding_it` (red when the
door always expands) and `expansion_is_skipped_only_when_no_form_could_change`.

The formatter lexes a source once. A cold run checks that its entry is canonical by formatting
it, and the formatter lexed the source five times: for its tokens, its comments, its doc texts,
its hidden comments, and the doc texts of the output, which equal the source's when the output
is the source. It now lexes the source once and reads all four from those tokens (median, outputs
identical, cold, 2026-12-11):

| Run | Before | After |
|---|---|---|
| 12,000 definitions | 1398 ms | 1312 ms ✅ |
| 3000 definitions | 343 ms | 326 ms ✅ |
| k300 | 52.3 ms | 50.0 ms ✅ |
| warm runs, evalbench | unchanged | unchanged |

Lock: `a_canonical_source_is_lexed_once_to_format_it` (red with the doc texts lexed apart: 4
lexes against 2, one of them the interpolation the hidden-comment walk reads).

Two trees are compared without building S-expressions. The canonical check compares the parse of
the entry with its resolved tree twice, and did it by turning both trees into `Sexp` values and
comparing those. `blue_lang_syntax::same_form` walks the two trees together and allocates nothing;
it answers what comparing the `Sexp` values answers (median, outputs identical, cold,
2026-12-11):

| Run | Before | After |
|---|---|---|
| 12,000 definitions | 1338 ms | 1304 ms ✅ |
| 3000 definitions | 332.2 ms | 324.5 ms ✅ |
| k300 | 52.6 ms | 51.4 ms ✅ |

Lock: `same_form_agrees_with_comparing_sexps_and_builds_nothing` (red when it builds the
S-expressions).

Measured and dropped (round 31): resolving the canonical layout through the check cache instead of
afresh. The cache lookups cost what resolving one-line definitions costs: 1288.6 against 1286.7 ms.

A bare name is resolved through the tiers once. The name walker resolved each reference in
`reference_at`, then again in `record` through `ns_target`, and a one-argument call a third time
in `chain_call` through `bare_builtin`. `reference_at` now resolves once and hands the target to
`record_as`, and `chain_call` reads the target the reference just recorded (median, outputs
identical, `blue check` cold with the check cache off, 2026-12-11):

| Run | Before | After |
|---|---|---|
| gen/land.b | 905 ms | 860 ms ✅ |
| gen/docs.b | 415 ms | 378 ms ✅ |
| lin3000, lin12000, k300, evalbench | unchanged | unchanged |

Lock: `each_bare_reference_is_resolved_through_the_tiers_once` (red with `chain_call` asking
again: 201 resolutions for 101 references).

A head's kind is read from the scopes once per walk. The name walker asks, for every call head,
whether the name is a special form, a macro or a value, and `NameTable::head_kind` answered by
looking the name up in every scope the program loaded. The table does not change while a program
is walked, so the walker keeps each head's answer (median, outputs identical, cold with the
program and check caches off, 2026-12-11):

| Run | Before | After |
|---|---|---|
| `blue check gen/docs.b` | 383 ms | 311 ms ✅ |
| `blue check gen/land.b` | 859 ms | 796 ms ✅ |
| lin3000 | 310.5 ms | 301.1 ms ✅ |
| lin12000 | 1232 ms | 1201 ms ✅ |
| k300, evalbench | unchanged | unchanged |

Lock: `a_head_kind_is_read_from_the_scopes_once_per_walk` (red without the memo).

A name's flat target is worked out once per walk. Every reference records where the flat world
bound it, and `NameTable::flat_target` answered by scanning every scope for an open bridge. The
walker keeps each name's answer, as it keeps head kinds (median, outputs identical, cold with the
program and check caches off, 2026-12-11):

| Run | Before | After |
|---|---|---|
| `blue check gen/docs.b` | 312.8 ms | 278.6 ms ✅ |
| `blue check gen/land.b` | 802.1 ms | 781.6 ms ✅ |
| lin3000, lin12000 | 300.7, 1198 ms | 295.6, 1178 ms |

Lock: `a_flat_target_is_worked_out_once_per_name_per_walk` (red without the memo).

A file's `use` closure is built once per top-level form. A reference to another bidama's
definition asks whether the file's imports reach that bidama (B0012), and
`NameTable::use_closure` rebuilt the transitive set of every bidama the file uses for each such
reference. The walker keeps the set for the form it walks (median, outputs identical, cold with
the program and check caches off, 2026-12-11):

| Run | Before | After |
|---|---|---|
| `blue check gen/land.b` | 782.9 ms | 754.2 ms ✅ |
| `blue check gen/docs.b` | 286.3 ms | 276.5 ms ✅ |
| lin3000, lin12000, k300 | unchanged | unchanged |

Lock: `a_files_use_closure_is_built_once_per_form` (red without the memo).

A name's shadows and its bare facts are read once per walk. Every reference lists the tiers a
name's definitions sit in, to record which ones its winner shadows, and asks the table twice
whether its targets are nullary. The walker keeps the shadows per top-level form and name, and the
nullary and canonically-bare answers per target (median, outputs identical, cold with the program
and check caches off, 2026-12-11):

| Run | Before | After |
|---|---|---|
| `blue check gen/docs.b` | 272.8 ms | 264.5 ms ✅ |
| `blue check gen/land.b`, lin3000, lin12000, k300 | unchanged | unchanged |

Lock: `a_names_shadows_and_bare_facts_are_read_once_per_walk` (red without the shadows memo).

Readers of one text share its documented parse. The parser keeps the documented parse of the
last texts it read, and handed each reader its own deep copy: on the way in, and again for the
doctests and the redocumenting that only look at the forms. The kept parse is now shared, those
two readers borrow it, and only a reader that lowers the forms copies them (median, outputs
identical, cold, 2026-12-11):

| Run | Before | After |
|---|---|---|
| 12,000 definitions | 1224 ms | 1193 ms ✅ |
| 3000 definitions | 293.8 ms | 287.1 ms ✅ |
| k300 | 47.1 ms | 46.1 ms ✅ |
| `blue check gen/land.b`, `gen/docs.b` | unchanged | unchanged |

Lock: `readers_of_one_text_share_its_documented_parse` (red with doctests copying the parse).

A named definition compiles from borrowed parts. tatara-lisp-eval 0.4.30 compiles a `define`
from its parameter list and body as they stand, where 0.4.29 built a whole lambda form for each
definition first, copying its body, and copied the parameters again (median of 9, outputs
identical, 2026-12-11):

| Run | Before | After |
|---|---|---|
| warm, 12,000 definitions | 88.1 ms | 79.6 ms ✅ |
| warm, 3000 definitions | 35.2 ms | 32.6 ms ✅ |
| cold runs, `k300`, `evalbench`, `blue check gen/land.b` | unchanged | unchanged |

Lock: tatara-lisp-eval's `a_named_definition_compiles_with_no_more_allocation_than_its_lambda`
and the version floor in `Cargo.toml`.

The speed suite that measures and ratchets both curves on real bidamas,
per rung and per backend, is the next track.

## 5. Where to go next

| For | Read |
|---|---|
| measured numbers and speed rules | [PERFORMANCE.md](PERFORMANCE.md) |
| what typing proves and what it saves in a build | [BUILD-ASSURANCE.md](BUILD-ASSURANCE.md) |
| Rust's and Lua's compile-time gains in blue | [COMPILE-TIME.md](COMPILE-TIME.md) |
| the plan to blue all the way down | [PURE-BLUE.md](PURE-BLUE.md) |
| backends as shift targets | [BACKENDS-ABI.md](BACKENDS-ABI.md) §8 |
