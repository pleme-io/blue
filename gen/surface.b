use("retsu", [:flat_map])

@doc """
surface: Every command of blue, with what it takes.
"""
def surface()
  {
    about: "The blue language: a Ruby/Elixir surface on tatara-lisp and Rust.",
    commands: [
      {
        about: "Parse, type-check, erase, and execute a program",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "Supply a build input: `--input name=path`",
            id: "inputs",
            long: "input",
            long_help: join_lines(
              [
                "Supply a build input: `--input name=path`.",
                "",
                "The program must also `definput(name, \"b3:…\")`; the bytes are verified against that hash before any macro can read them. A mismatch is refused — see `blue_lang_runtime::inputs`."
              ]
            ),
            takes: "many",
            value_name: "NAME=PATH"
          },
          {
            help: "Hold the run to these host capabilities: host, none, process, filesystem, environment, terminal, clock, network, entropy, comm_flash, comm_scavenger, mpc_threshold, storage_append, audio_out, audio_in, display, kernel_bpf. Repeatable; each `--allow` names one. A host name the file writes outside them refuses the program before it runs; one reached through a bidama or a process is refused where it is called. A script's line 1 declares its own (`#!/usr/bin/env -S blue --allow filesystem`), and `--allow` and a Bluefile's `allow` only narrow them. A script that declares none, and that no Bluefile holds, runs with none. A file that is not a script runs with every capability, unless a Bluefile's `allow` holds it.",
            id: "allow",
            long: "allow",
            takes: "many",
            value_name: "CAPABILITY"
          },
          {
            help: "Write an execution receipt into DIR for the run and for each process when an incarnation ends: the definition's `def_hash`, the frame (granted, provided, withheld), the exit, and the host calls made through granted names. Each is canonical JSON named by the BLAKE3 hash of its bytes; `blue receipt verify` checks one",
            id: "receipts",
            long: "receipts",
            takes: "one",
            ty: "path",
            value_name: "DIR"
          },
          {
            help: "With `--receipts`, each receipt also counts the steps its run or incarnation spent: `blue-receipt` version 3. Off by default, since a count moves with the code blue emits and so renames the receipt; the call memo is off under it, so the count is the evaluation's",
            id: "receipt_steps",
            long: "receipt-steps",
            requires: ["receipts"],
            takes: "flag",
            value_name: "RECEIPT_STEPS"
          },
          {
            help: "With `--receipts`, record the run so `blue replay RECEIPT` runs it again: the run's receipt becomes `blue-receipt` version 6, naming the hashes of its inputs, its output and its tape, and beside it goes `<receipt hash>.run.json` with the source, the arguments and the tape of every host call's answer. A recorded run reads the virtual node clock and answers no call from the memo",
            id: "record",
            long: "record",
            requires: ["receipts"],
            takes: "flag",
            value_name: "RECORD"
          },
          {
            help: "Do not print the program's final value. An installed command's output is what it writes (`write_stdout`), not the value its last expression happens to leave; `mkBlueApp` passes this, so a blue executable on PATH never ends its output with a stray `nil`",
            id: "quiet",
            long: "quiet",
            short: "q",
            takes: "flag",
            value_name: "QUIET"
          },
          {
            help: "Print the final value as one line of blue literal (a string keeps its quotes, `2.0` its point), after anything the program writes",
            id: "literal",
            long: "literal",
            takes: "flag",
            value_name: "LITERAL"
          },
          {
            choices: %w[text json],
            default: ["text"],
            help: "`json` prints a runtime error as one JSON object on stdout, with its position and blue call stack",
            id: "format",
            long: "format",
            takes: "one",
            ty: "choice",
            value_name: "FORMAT"
          },
          {
            help: "Print the wall time of each pipeline stage to stderr after the run",
            id: "timings",
            long: "timings",
            takes: "flag",
            value_name: "TIMINGS"
          },
          {
            help: "Run every call, answering none from the memo `BLUE_MEMO` turns on",
            id: "no_memo",
            long: "no-memo",
            takes: "flag",
            value_name: "NO_MEMO"
          },
          {
            help: "Evaluate on the bytecode VM instead of the tree-walker: the whole program, its `main` call included, compiled to one chunk. Every stage before evaluation is the same; the memo is off. The same as `--door vm`",
            id: "vm",
            long: "vm",
            takes: "flag",
            value_name: "VM"
          },
          {
            choices: %w[auto walker vm heapless cranelift llvm native],
            help: "Which evaluator runs the program: `auto` (the default) takes the VM when every construct the program uses is agreed by the conformance columns and the walker otherwise; `walker` and `vm` name one; `heapless` runs on the walker and answers each call of a function the heapless posture admits from Cranelift-compiled native code (B7); `cranelift` runs on the walker and answers each call of a named function from Cranelift-compiled control flow that performs every operation through the running program (B4); `llvm` runs the same plan compiled by LLVM, loaded with `dlopen` from the libLLVM `BLUE_LIBLLVM` names, and runs every call on the walker when it is absent (B5), keeping each object it emits in the directory `BLUE_CODE_CACHE` names, where a later run links it instead of compiling; `native` runs each named function on LLVM, else on Cranelift, else on the walker. `BLUE_DOOR` sets it when the flag is absent, so `BLUE_DOOR=walker` turns the VM door off. The memo, `--record`, `--receipt-steps` and `blue watch` keep `auto` on the walker. With `--timings` the report names the door, and `--door-receipt FILE` writes which door ran and why",
            id: "door",
            long: "door",
            takes: "one",
            ty: "choice",
            value_name: "DOOR"
          },
          {
            help: "Write the run's door receipt to FILE: canonical JSON (`blue-door` version 1) naming the door that ran, why, and the constructs that decided it",
            id: "door_receipt",
            long: "door-receipt",
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "The program's own arguments, after the file (use `--` before any that start with a dash): what `argv()` returns. Before 2026-09-27 `run` refused any, so no blue program could take arguments",
            hyphen_values: true,
            id: "args",
            position: 2,
            takes: "many",
            trailing: true,
            value_name: "ARGS"
          }
        ],
        groups: [
          {
            args: %w[
              file
              inputs
              allow
              receipts
              receipt_steps
              record
              quiet
              literal
              format
              timings
              no_memo
              vm
              door
              door_receipt
              args
            ],
            id: "Run",
            multiple: true
          }
        ],
        name: "run"
      },
      {
        about: "Format a program. There is one formatting; this produces it",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "many",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "Report drift and exit non-zero instead of rewriting",
            id: "check",
            long: "check",
            takes: "flag",
            value_name: "CHECK"
          },
          {
            help: "Rewrite the file in place",
            id: "write",
            long: "write",
            takes: "flag",
            value_name: "WRITE"
          }
        ],
        groups: [{args: %w[file check write], id: "Fmt", multiple: true}],
        long_about: join_lines(
          [
            "Format a program. There is one formatting; this produces it.",
            "",
            "Several files may be named with `--check` or `--write`: each is reported, and the exit is non-zero if any drifted or was refused. That is what lets a gate hold a whole tree canonical in ONE command (`mkFmtCheck`, and `mkBidama`'s own build) rather than in a loop."
          ]
        ),
        name: "fmt"
      },
      {
        about: "Print the tatara-lisp form, annotations intact",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            id: "resolved",
            long: "resolved",
            takes: "flag",
            value_name: "RESOLVED"
          },
          {
            conflicts: ["resolved"],
            help: "Print the parsed tree as JSON, one node `[start, end, kind, payload]` per form with byte spans (a synthetic span is null): the oracle blue's own reader is held to (F1 of docs/PURE-BLUE.md)",
            id: "tree_json",
            long: "tree-json",
            takes: "flag",
            value_name: "TREE_JSON"
          },
          {
            id: "json",
            long: "json",
            requires: ["resolved"],
            takes: "flag",
            value_name: "JSON"
          },
          {
            id: "lines",
            long: "lines",
            requires: ["resolved"],
            takes: "flag",
            value_name: "LINES"
          },
          {
            id: "defs",
            long: "defs",
            requires: ["resolved"],
            takes: "flag",
            value_name: "DEFS"
          }
        ],
        groups: [
          {
            args: %w[file resolved tree_json json lines defs],
            id: "Ast",
            multiple: true
          }
        ],
        long_about: join_lines(
          [
            "Print the tatara-lisp form, annotations intact.",
            "",
            "`--resolved` prints the RESOLVED tree instead: every definition renamed to its runtime key (`retsu/first`, `%root/f` for a script) and every reference to what per-bidama namespaces bind it to (a builtin stays bare). `--json` adds, per reference, what today's flat rule and the namespace rule each bind it to — the data a migration is proven on. `--lines` wraps each statement of the resolved tree as `(%line LINE COLUMN form)`, what a compiler that names source lines reads. `--defs` prints, as JSON, each definition of the file with its `def_hash` and its slice: the resolved forms it reaches, each named after its own hash, what tier T3 compiles one derivation per hash from (`nix/native-defs.nix`)."
          ]
        ),
        name: "ast"
      },
      {
        about: "Print the tatara-lisp form after type erasure — what actually runs",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          }
        ],
        groups: [{args: ["file"], id: "Erase", multiple: true}],
        name: "erase"
      },
      {
        about: "Print the mid-level IR (docs/BACKENDS-PLAN.md, Phase 1): the checked program lowered to type-preserving SSA blocks — one module per package-or-file with its posture, record and union layouts, declared types, and a seam call at every posture/backend crossing (host words under a capability, calls into a module of another posture, the check stage's recorded boundary checks). Refuses a program with error-severity diagnostics, and names the first construct the IR does not model yet",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "Print the program's proof obligations instead of the modules: every partial operation the IR carries (Track V, V2 — the `proof(:audit)` posture's surface), one line per goal",
            id: "goals",
            long: "goals",
            takes: "flag",
            value_name: "GOALS"
          },
          {
            help: "Print the program's seam crossings instead of the modules (S6, docs/BACKENDS-ABI.md): every call that leaves its posture or reaches the host, with the path each argument and the result take across it: registers(N) for a fixed value of 16 bytes or less, slice(N B) for a larger fixed value, sized for a value sized at run time. One line per crossing",
            id: "cost",
            long: "cost",
            takes: "flag",
            value_name: "COST"
          }
        ],
        groups: [{args: %w[file goals cost], id: "Ir", multiple: true}],
        name: "ir"
      },
      {
        about: "The seam verbs over the ABI corpus (docs/BLUE-SEAM.md): `roundtrip` proves S1 (emit, verify, read back, compare, re-emit byte-stable) over every row of the value battery's receipt, and `battery` derives the deterministic fault rows and refuses every one with its typed refusal (S2). Each prints one JSON receipt and exits non-zero on a failure or an accepted fault",
        commands: [
          {
            about: "S1: marshal every corpus value through the seam — emit, verify, read back, compare structurally, and re-emit to compare bytes. The receipt is green only when every row round-trips and the canonical emission is byte-stable",
            args: [
              {
                help: "the value battery's receipt (rows with a wire column)",
                id: "values",
                position: 1,
                required: true,
                takes: "one",
                ty: "path",
                value_name: "VALUES_JSON"
              }
            ],
            groups: [{args: ["values"], id: "Roundtrip", multiple: true}],
            name: "roundtrip"
          },
          {
            about: "S2: derive the deterministic fault rows from the corpus buffers — bit flips at declared offsets (version byte, node pad, relative-offset high bit, length high bit), cyclic zero offsets, overlapping regions, misaligned targets, invalid UTF-8, trailing garbage — and refuse every one with its typed refusal. The receipt is green only when no row is accepted",
            args: [
              {
                help: "the value battery's receipt (rows with a wire column)",
                id: "values",
                position: 1,
                required: true,
                takes: "one",
                ty: "path",
                value_name: "VALUES_JSON"
              }
            ],
            groups: [{args: ["values"], id: "Battery", multiple: true}],
            name: "battery"
          }
        ],
        groups: [{args: [], id: "Seam", multiple: true}],
        name: "seam"
      },
      {
        about: "Check a program against every rule in the registry — unbound names, unused bindings, types, waivers — and report the typing analysis",
        args: [
          {
            id: "file",
            position: 1,
            required_unless: ["hook"],
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            conflicts: %w[fix only],
            help: "Print only each B0070 in FILE, with the word to use and its import line, one per line, and exit 0",
            id: "reuse",
            long: "reuse",
            takes: "flag",
            value_name: "REUSE"
          },
          {
            help: "With --reuse: read Claude Code's PostToolUse JSON from stdin instead of FILE, take tool_input.file_path, stay silent unless it ends in .b and exists, and always exit 0",
            id: "hook",
            long: "hook",
            requires: ["reuse"],
            takes: "flag",
            value_name: "HOOK"
          },
          {
            choices: %w[text json],
            default: ["text"],
            help: "`text` for people; `json` prints one JSON object per diagnostic per line on stdout (JSON Lines). The fields are documented in docs/DIAGNOSTICS.md and are stable",
            id: "format",
            long: "format",
            takes: "one",
            ty: "choice",
            value_name: "FORMAT"
          },
          {
            help: "Apply every machine-applicable fix to the file, and each suggestion a proof on a copy of the file shows right; re-format it, check again, and list what is left: a choice, a fact it needs from you, or a fix no tool applies",
            id: "fix",
            long: "fix",
            takes: "flag",
            value_name: "FIX"
          },
          {
            help: "With `--fix`: apply only these codes' machine fixes, to the file as written, with no re-format and no Bluefile edit. A project pinned to an older blue takes one rule's fix from this blue and formats with its own (`blue check --fix --only B0062 FILE`)",
            id: "only",
            long: "only",
            requires: ["fix"],
            takes: "many",
            value_name: "CODE"
          },
          {
            conflicts: %w[fix only],
            help: "Apply one suggestion, by the id `--fix` lists it under, and check again. A fix no tool applies is refused",
            id: "pick",
            long: "pick",
            takes: "one",
            value_name: "ID"
          },
          {
            help: "With `--fix`: run no test, so a choice only a test could make is left to you. The tests it runs reach no host",
            id: "no_tests",
            long: "no-tests",
            requires: ["fix"],
            takes: "flag",
            value_name: "NO_TESTS"
          },
          {
            help: "With `--fix`: how many suggestions are tried on a copy of the file before the rest are left. With no number, a long file gets fewer",
            id: "proofs",
            long: "proofs",
            takes: "one",
            ty: "usize",
            value_name: "N"
          },
          {
            help: "Check every definition again, reading and writing nothing in the check cache (BLUE_CHECK_CACHE=off does the same)",
            id: "no_cache",
            long: "no-cache",
            takes: "flag",
            value_name: "NO_CACHE"
          }
        ],
        groups: [
          {
            args: %w[file reuse hook format fix only no_cache],
            id: "Check",
            multiple: true
          }
        ],
        long_about: join_lines(
          [
            "Check a program against every rule in the registry — unbound names, unused bindings, types, waivers — and report the typing analysis.",
            "",
            "Like `test`, and unlike `run`, this writes nothing: a file that is not canonically formatted is reported by code, each spelling the formatter rewrites where it stands, and when there is none the layout once, as B0024 at its first differing line. `blue check --fix` or `blue fmt --write` writes them, and only `--fix` writes here (`blue explain B0024` names what every door does). A loaded dependency's form is its producer's (`BLUE_FORM`, docs/COMPOUNDING.md).",
            "",
            "Exits non-zero when any error-severity diagnostic remains. Test blocks are checked too. `blue explain CODE` says what a code means."
          ]
        ),
        name: "check"
      },
      {
        about: "Every definition under PATH (files, or directories of `.b` files; `.` when none) that satisfies QUERY, one line per hit: `file:line:col: definition  name = value…`",
        args: [
          {
            id: "query",
            position: 1,
            required: true,
            takes: "one",
            value_name: "QUERY"
          },
          {
            id: "paths",
            position: 2,
            takes: "many",
            ty: "path",
            value_name: "PATHS"
          },
          {
            help: "One JSON object per hit per line: file, line, column, definition, key, kind, bindings, reach",
            id: "json",
            long: "json",
            takes: "flag",
            value_name: "JSON"
          }
        ],
        groups: [{args: %w[query paths json], id: "Query", multiple: true}],
        long_about: join_lines(
          [
            "Every definition under PATH (files, or directories of `.b` files; `.` when none) that satisfies QUERY, one line per hit: `file:line:col: definition  name = value…`.",
            "",
            "QUERY is tatara-lisp data, or the name of a `query(name, …)` in the Bluefile of this directory or above. Several clauses are their conjunction: (match PATTERN) (reaches CAP) (annotated) (unannotated) (calls NAME) (package NAME) (longer-than N) (kind function|macro|value|record|union) (and …) (or …) (not C). CAP is `host` or one capability, as `blue run --allow` names it. A PATTERN is tatara's `match` pattern over the resolved tree `blue ast` prints, every reference written as what it resolved to: `(match `(retsu/first ,xs))` is every call to retsu's first, with its argument bound to xs. A file that cannot be resolved is named on stderr and the exit is 1."
          ]
        ),
        name: "query"
      },
      {
        about: "Make every reference each FILE makes to another bidama's definition explicit (`use(\"retsu\", [:first])`, and the bidama's `needs`), keeping a file only when its resolved tree is proven unchanged. The tool is the blue program `zenbu/cli/migrate.b` of the distribution",
        args: [
          {
            help: "FILE... to make explicit, or `--strip PREFIX BIDAMA CALLER...` to strip a bidama's hand-made prefix and rewrite its callers",
            hyphen_values: true,
            id: "files",
            position: 1,
            required: true,
            takes: "many",
            trailing: true,
            value_name: "FILES"
          }
        ],
        groups: [{args: ["files"], id: "Migrate", multiple: true}],
        name: "migrate"
      },
      {
        about: "Scaffold DIR as a bidama ported from Rust: a stub per drivable `pub fn` of TARGET, the rows the original returns (recorded by compiling a harness against it), and a test per word that is red until the stub's body agrees with every row. TARGET is `FILE.rs[::name]` (a module, compiled with rustc) or `CRATE_DIR[::module::name]` (a path dependency, built with cargo). The tool is the blue program `zenbu/cli/naturalize.b` of the distribution",
        args: [
          {
            id: "target",
            position: 1,
            required: true,
            takes: "one",
            value_name: "TARGET"
          },
          {
            id: "dir",
            position: 2,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "DIR"
          }
        ],
        groups: [{args: %w[target dir], id: "Naturalize", multiple: true}],
        name: "naturalize"
      },
      {
        about: "What NAME is: its signature, doc line, namespace, tier and an example, for a builtin, `pkg::name`, or a bare name across the builtins and every bidama on BLUE_PATH; a bidama's name lists the package. The tool is the blue program `zenbu/cli/doc.b` of the distribution",
        args: [
          {
            id: "name",
            position: 1,
            required_unless: ["rows"],
            takes: "one",
            value_name: "NAME"
          },
          {
            help: "Look NAME up as this file reaches it: its own definitions first, and each answer's tier is how the file reaches it",
            id: "file",
            long: "file",
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "One JSON object per answer",
            id: "json",
            long: "json",
            takes: "flag",
            value_name: "JSON"
          },
          {
            help: "The conformance rows compiled into this binary, as JSON; what `doc.b` reads a builtin's example from",
            hide: true,
            id: "rows",
            long: "rows",
            takes: "flag",
            value_name: "ROWS"
          },
          {
            help: "What blue derives about NAME, defined in FILE, as one JSON object: mondou's view (signature, rung, contract row, space, callers, refusals), which `doc.b` renders beside the `@doc`",
            hide: true,
            id: "derived",
            long: "derived",
            requires: ["file"],
            takes: "flag",
            value_name: "DERIVED"
          }
        ],
        groups: [
          {args: %w[name file json rows derived], id: "Doc", multiple: true}
        ],
        name: "doc"
      },
      {
        about: "The verb graph (`bidamas/mokuroku/graph`): `import` region or merged TSVs into its row files, `export` them back to TSV (the only writer of TSV), `check` its gates against the recorded baseline, `findings` of a TSV directory. The tool is the blue program `zenbu/cli/verbs.b` of the distribution",
        args: [
          {
            hyphen_values: true,
            id: "args",
            position: 1,
            required: true,
            takes: "many",
            trailing: true,
            value_name: "ARGS"
          }
        ],
        groups: [{args: ["args"], id: "Verbs", multiple: true}],
        name: "verbs"
      },
      {
        about: "Each definition of FILE with its predicted price, in steps and allocations, its lists taken to hold 1000 elements (S1 of docs/ENGINES.md). The price table is measured once per binary from probe programs and kept in the cache",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          }
        ],
        groups: [{args: ["file"], id: "Cost", multiple: true}],
        name: "cost"
      },
      {
        about: "The execution bounds FILE's run measures to (W5.2 of docs/FACTS.md): it runs once, counting steps and allocated bytes, and proposes `bounds({steps:, alloc_bytes:})` at ten times each. `--accept` writes the proposal into the project's Bluefile and locks it; nothing is written without it. The tool is the blue program `zenbu/cli/bounds.b` of the distribution",
        args: [
          {
            hyphen_values: true,
            id: "args",
            position: 1,
            required: true,
            takes: "many",
            trailing: true,
            value_name: "ARGS"
          }
        ],
        groups: [{args: ["args"], id: "Bounds", multiple: true}],
        name: "bounds"
      },
      {
        about: "Project health, the SDLC's `git status` (`docs/SDLC.md` §2 row S5): for DIR (`.` by default) every `generate` rendering is rebuilt into a temporary directory and compared byte for byte with the tracked file, every `.b` file is checked with its findings tallied per rule, the `test` blocks are counted and the suite run, and the lock is read for freshness and pinned sources. `--json` writes the same report as one JSON object. The exit status is the verdict: failure when a rendering is stale, missing or failed, the lock is stale or leaves a source unpinned or stray, a check finding is an error, or a test fails. The tool is the blue program `zenbu/cli/status.b` of the distribution",
        args: [
          {
            hyphen_values: true,
            id: "args",
            position: 1,
            takes: "many",
            trailing: true,
            value_name: "ARGS"
          }
        ],
        groups: [{args: ["args"], id: "Status", multiple: true}],
        name: "status"
      },
      {
        about: "How a bare NAME resolves at FILE:LINE: every tier of the resolution order, what each holds, and which wins",
        args: [
          {
            id: "name",
            position: 1,
            required: true,
            takes: "one",
            value_name: "NAME"
          },
          {
            help: "`path/to/file.b:LINE`",
            id: "at",
            position: 2,
            required: true,
            takes: "one",
            value_name: "AT"
          }
        ],
        groups: [{args: %w[name at], id: "ExplainName", multiple: true}],
        name: "explain-name"
      },
      {
        about: "Count, over every `.b` file under ROOT, each finding of every rule still being ratcheted in, and fail unless each count equals its registry row's `ratchet`. `--findings` lists them",
        args: [
          {
            default: ["."],
            id: "root",
            position: 1,
            takes: "one",
            ty: "path",
            value_name: "ROOT"
          },
          {
            id: "findings",
            long: "findings",
            takes: "flag",
            value_name: "FINDINGS"
          },
          {
            help: "Judge definition copies instead: every definition of 12 or more nodes whose shape_hash is another scope's, per package, against the hadome baseline. A grown or new row exits 1; a shrink passes; a gone row is advisory; an absent baseline enforces nothing. docs/DIAGNOSTICS.md, \"The reuse ratchet\"",
            id: "reuse",
            long: "reuse",
            takes: "flag",
            value_name: "REUSE"
          },
          {
            help: "With --reuse: the baseline file (default ROOT/reuse.baseline)",
            id: "baseline",
            long: "baseline",
            requires: ["reuse"],
            takes: "one",
            ty: "path",
            value_name: "BASELINE"
          },
          {
            help: "With --reuse: write the measured rows to the baseline. A raised or new row needs --receipt",
            id: "record",
            long: "record",
            requires: ["reuse"],
            takes: "flag",
            value_name: "RECORD"
          },
          {
            help: "With --record: why a row rises or is new, kept as a # line in the baseline",
            id: "receipt",
            long: "receipt",
            requires: ["record"],
            takes: "one",
            value_name: "RECEIPT"
          },
          {
            help: "With --reuse: one JSON document: rows that broke, every copy with its home, the denominators",
            id: "json",
            long: "json",
            requires: ["reuse"],
            takes: "flag",
            value_name: "JSON"
          },
          {
            help: "With --reuse: one JSON object per definition of 12 or more nodes, with its shape_hash, and exit 0",
            id: "facts",
            long: "facts",
            requires: ["reuse"],
            takes: "flag",
            value_name: "FACTS"
          },
          {
            conflicts: ["reuse"],
            help: "The owed-test baseline, one hadome row a ledger unit (`owed: RG.0f 4`), held exactly (default ROOT/owed.baseline). BLUE_LEDGER, a ledger.b, also refuses a unit the ledger does not hold. docs/OBLIGATION-ENGINES.md section 7",
            id: "owed",
            long: "owed",
            takes: "one",
            ty: "path",
            value_name: "OWED"
          }
        ],
        groups: [
          {
            args: %w[
              root
              findings
              reuse
              baseline
              record
              receipt
              json
              facts
              owed
            ],
            id: "Census",
            multiple: true
          }
        ],
        name: "census"
      },
      {
        about: "Explain a diagnostic code (`blue explain B0001`), or list them all",
        args: [
          {id: "code", position: 1, takes: "one", value_name: "CODE"},
          {
            help: "List every code with its severity and one-line law",
            id: "list",
            long: "list",
            takes: "flag",
            value_name: "LIST"
          },
          {
            help: "Print the ownership facts kuzushi reads from FILE, one per line (M2)",
            id: "memory",
            long: "memory",
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "With `--memory`, print each fact as a JSON hint placed at the local it is about: `{\"line\", \"column\", \"label\"}`, one per line, the form the language server serves as inlay hints",
            id: "hints",
            long: "hints",
            requires: ["memory"],
            takes: "flag",
            value_name: "HINTS"
          },
          {
            help: "Print the error kinds each definition of FILE can raise, its callees' included, worked out from the program; what could not be read is said",
            id: "raises",
            long: "raises",
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "With `--raises`, only the definitions that can raise KIND, and those that could not be read",
            id: "kind",
            long: "kind",
            requires: ["raises"],
            takes: "one",
            value_name: "KIND"
          },
          {
            help: "Print the rule as one JSON object: `before` is its witness, `after` the same program once the rule's own fix is applied, and `applicability` says whether `blue check --fix` applies it; a rule with no fix yet says `owed`. With `--list`, one object per line",
            id: "json",
            long: "json",
            takes: "flag",
            value_name: "JSON"
          }
        ],
        groups: [
          {
            args: %w[code list memory hints raises kind json],
            id: "Explain",
            multiple: true
          },
          {args: %w[code list memory raises], id: "which", required: true}
        ],
        name: "explain"
      },
      {
        about: "Check the file (as `blue check` does), then run its `test` blocks. A directory runs every `.b` file under it holding a `test` block, in parallel, and ends with one summary line. With `--stage`, a project directory runs instead the Bluefile `check` rows of that stage, in the lock's order",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "Run the `check` rows of the project in FILE whose row declares this stage: push, ci, post_merge or release",
            id: "stage",
            long: "stage",
            takes: "one",
            value_name: "STAGE"
          },
          {
            help: "With `--stage`, only the rows that declare this test kind",
            id: "kind",
            long: "kind",
            requires: ["stage"],
            takes: "one",
            value_name: "KIND"
          },
          {
            help: "Write the run as JUnit XML to FILE: a suite per file, a case per test",
            id: "junit",
            long: "junit",
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "Run only shard I of N of a directory's files (`--shard 2/4`): the shards of one tree are disjoint and together hold it",
            id: "shard",
            long: "shard",
            takes: "one",
            value_name: "I/N"
          },
          {
            default: ["1"],
            help: "Run the tests N times, the cache off after the first, and fail on a test whose verdict differs between runs: a flaky test",
            id: "rerun",
            long: "rerun",
            takes: "one",
            ty: "usize",
            value_name: "N"
          },
          {
            help: "Run only the tests whose name contains PATTERN",
            id: "filter",
            long: "filter",
            takes: "one",
            value_name: "PATTERN"
          },
          {
            help: "Count each definition's calls across the tests and list the definitions no test reached",
            id: "coverage",
            long: "coverage",
            takes: "flag",
            value_name: "COVERAGE"
          },
          {
            help: "Print coverage as one JSON object per file",
            id: "json",
            long: "json",
            requires: ["coverage"],
            takes: "flag",
            value_name: "JSON"
          },
          {
            help: "Run every call, answering none from the memo `BLUE_MEMO` turns on. Coverage always does",
            id: "no_memo",
            long: "no-memo",
            takes: "flag",
            value_name: "NO_MEMO"
          },
          {
            help: "Run every test, reporting none as cached from the test cache, which is on unless `BLUE_TEST_CACHE=off`, and check every form afresh. Coverage and facts always run every test",
            id: "no_cache",
            long: "no-cache",
            takes: "flag",
            value_name: "NO_CACHE"
          },
          {
            help: "Hold the tests to these host capabilities, as `blue run --allow` holds a program: host, none, process, filesystem, environment, terminal, clock, network, entropy, comm_flash, comm_scavenger, mpc_threshold, storage_append, audio_out, audio_in, display, kernel_bpf. Repeatable; each `--allow` names one. A host name a test reaches outside them is a capability breach, which fails that test; no `rescue` sees it. Without the flag the tests have every capability.",
            id: "allow",
            long: "allow",
            takes: "many",
            value_name: "CAPABILITY"
          },
          {
            help: "Write the run's facts for tameshi to FILE: the assertion tally, the steps and the frame. `blue-test-evidence.json` beside it names each test's controls, its target's `def_hash` and its own. `TAMESHI_FACTS` names FILE when the flag is not given",
            id: "facts",
            long: "facts",
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "Write to FILE the test cache's Merkle root over every passed key and, for each test reported cached, its key with an inclusion proof against that root",
            id: "proofs",
            long: "proofs",
            takes: "one",
            ty: "path",
            value_name: "FILE"
          }
        ],
        groups: [
          {
            args: %w[
              file
              stage
              kind
              junit
              shard
              rerun
              filter
              coverage
              json
              no_memo
              no_cache
              allow
              facts
              proofs
            ],
            id: "Test",
            multiple: true
          }
        ],
        name: "test"
      },
      {
        about: "Run a program and report every function it called: calls, inclusive and exclusive time, and what it allocated, most exclusive time first",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            default: ["20"],
            help: "How many functions to list",
            id: "top",
            long: "top",
            takes: "one",
            ty: "usize",
            value_name: "TOP"
          },
          {id: "json", long: "json", takes: "flag", value_name: "JSON"},
          {
            help: "Profile with every call run, none answered from the memo `BLUE_MEMO` turns on",
            id: "no_memo",
            long: "no-memo",
            takes: "flag",
            value_name: "NO_MEMO"
          },
          {
            help: "The program's own arguments, after the file",
            hyphen_values: true,
            id: "args",
            position: 2,
            takes: "many",
            trailing: true,
            value_name: "ARGS"
          }
        ],
        groups: [
          {args: %w[file top json no_memo args], id: "Profile", multiple: true}
        ],
        name: "profile"
      },
      {
        about: "Run a program and print each call of DEF with its arguments, and each exit with its value, to stderr",
        args: [
          {
            help: "The definition, as the program writes it: `f` or `retsu::first`",
            id: "def",
            position: 1,
            required: true,
            takes: "one",
            value_name: "DEF"
          },
          {
            id: "file",
            position: 2,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            default: ["200"],
            help: "Stop printing after this many lines (the count still runs)",
            id: "limit",
            long: "limit",
            takes: "one",
            ty: "usize",
            value_name: "LIMIT"
          },
          {
            help: "The program's own arguments, after the file",
            hyphen_values: true,
            id: "args",
            position: 3,
            takes: "many",
            trailing: true,
            value_name: "ARGS"
          }
        ],
        groups: [{args: %w[def file limit args], id: "Trace", multiple: true}],
        name: "trace"
      },
      {
        about: "Resolve a Bluefile's dependencies. Does not fetch",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          }
        ],
        groups: [{args: ["file"], id: "Deps", multiple: true}],
        name: "deps"
      },
      {
        about: "Report the posture a Bluefile's declared floor requires",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          }
        ],
        groups: [{args: ["file"], id: "Posture", multiple: true}],
        name: "posture"
      },
      {
        about: "Print a Bluefile's evaluated manifest, or confirm its lock is fresh",
        args: [
          {
            help: "Print the evaluated manifest as JSON — what `Bluefile.lock` records under `manifest`",
            id: "json",
            long: "json",
            takes: "flag",
            value_name: "JSON"
          },
          {
            help: "Exit non-zero unless the `Bluefile.lock` beside every named Bluefile is blue's evaluation of it. Offline",
            id: "confirm",
            long: "confirm",
            takes: "flag",
            value_name: "CONFIRM"
          },
          {
            id: "files",
            position: 1,
            required: true,
            takes: "many",
            ty: "path",
            value_name: "FILES"
          }
        ],
        groups: [
          {args: %w[json confirm files], id: "Bluefile", multiple: true},
          {args: %w[json confirm], id: "mode", required: true}
        ],
        name: "bluefile"
      },
      {
        about: "Evaluate each directory's Bluefile, pin every `source(...)` with `nix flake prefetch`, and write `Bluefile.lock` beside it",
        args: [
          {
            help: "Directories holding a Bluefile. The current one when none is named",
            id: "dirs",
            position: 1,
            takes: "many",
            ty: "path",
            value_name: "DIRS"
          },
          {
            help: "Keep each source the lock pins at the same URL at its locked revision, and pin only new or changed sources",
            id: "keep",
            long: "keep",
            takes: "flag",
            value_name: "KEEP"
          }
        ],
        groups: [{args: %w[dirs keep], id: "Lock", multiple: true}],
        name: "lock"
      },
      {
        about: "Seal FILE into an appliance payload: the program compiled (every `use` resolved, checked, erased) with the capability record its project's fresh `Bluefile.lock` verified, closed with its BLAKE3 digest. With `--runner`, OUT is the executable: the runner's bytes, then the payload. The appliance runs held to the record and takes no flags; a program outside a project, or a project that declares no `allow` or `virtualize`, runs pure",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "The sealed payload, or the executable with `--runner`",
            id: "output",
            long: "output",
            required: true,
            short: "o",
            takes: "one",
            ty: "path",
            value_name: "OUT"
          },
          {
            conflicts: ["sources"],
            help: "The `blue-appliance` runner to seal the payload onto",
            id: "runner",
            long: "runner",
            takes: "one",
            ty: "path",
            value_name: "RUNNER"
          },
          {
            help: "Write the program's sources in place of a payload: its text and the text of every bidama it reaches, as JSON an engine with no filesystem (the wasm module in a page) runs from",
            id: "sources",
            long: "sources",
            takes: "flag",
            value_name: "SOURCES"
          }
        ],
        groups: [
          {args: %w[file output runner sources], id: "Bundle", multiple: true}
        ],
        name: "bundle"
      },
      {
        about: "Run the language server, speaking LSP over stdin/stdout",
        name: "lsp"
      },
      {
        about: "Debug a recorded run, speaking the Debug Adapter Protocol over stdin/stdout. The `launch` request names the receipt of a run recorded with `blue run --receipts DIR --record`; every stop re-runs that record from its tape to the step asked for, so a step back is a replay to the step before, never an undo. A step is a call of a definition or its return. The program's own output goes to stderr",
        name: "debug"
      },
      {
        about: "Serve one evaluation session as JSON lines on stdin/stdout: the door an editor drives",
        args: [
          {
            help: "Let evaluation reach these host capabilities: host, none, process, filesystem, environment, terminal, clock, network, entropy, comm_flash, comm_scavenger, mpc_threshold, storage_append, audio_out, audio_in, display, kernel_bpf. Repeatable; each `--allow` names one. Without it, code that reaches the host is refused as volatile.",
            id: "allow",
            long: "allow",
            takes: "many",
            value_name: "CAPABILITY"
          },
          {
            help: "Steps a request may take before it is stopped as exhausted",
            id: "budget",
            long: "budget",
            takes: "one",
            ty: "usize",
            value_name: "STEPS"
          }
        ],
        groups: [{args: %w[allow budget], id: "SessionArgs", multiple: true}],
        name: "serve"
      },
      {
        about: "An evaluation session at the terminal",
        args: [
          {
            help: "Let evaluation reach these host capabilities: host, none, process, filesystem, environment, terminal, clock, network, entropy, comm_flash, comm_scavenger, mpc_threshold, storage_append, audio_out, audio_in, display, kernel_bpf. Repeatable; each `--allow` names one. Without it, code that reaches the host is refused as volatile.",
            id: "allow",
            long: "allow",
            takes: "many",
            value_name: "CAPABILITY"
          },
          {
            help: "Steps a request may take before it is stopped as exhausted",
            id: "budget",
            long: "budget",
            takes: "one",
            ty: "usize",
            value_name: "STEPS"
          }
        ],
        groups: [{args: %w[allow budget], id: "SessionArgs", multiple: true}],
        name: "repl"
      },
      {
        about: "Evaluate EXPR, or the top-level form at FILE:LINE:COL in that file's context, and print its value",
        args: [
          {
            id: "target",
            position: 1,
            required: true,
            takes: "one",
            value_name: "TARGET"
          },
          {
            help: "Let evaluation reach these host capabilities: host, none, process, filesystem, environment, terminal, clock, network, entropy, comm_flash, comm_scavenger, mpc_threshold, storage_append, audio_out, audio_in, display, kernel_bpf. Repeatable; each `--allow` names one. Without it, code that reaches the host is refused as volatile.",
            id: "allow",
            long: "allow",
            takes: "many",
            value_name: "CAPABILITY"
          },
          {
            help: "Steps a request may take before it is stopped as exhausted",
            id: "budget",
            long: "budget",
            takes: "one",
            ty: "usize",
            value_name: "STEPS"
          }
        ],
        groups: [
          {args: [], id: "Eval", multiple: true},
          {args: %w[allow budget], id: "SessionArgs", multiple: true}
        ],
        name: "eval"
      },
      {about: "Print blue's wordmark", name: "banner"},
      {
        about: "Print the command surface as a blue table",
        args: [
          {id: "golden", long: "golden", takes: "flag", value_name: "GOLDEN"}
        ],
        groups: [{args: ["golden"], id: "Surface", multiple: true}],
        hide: true,
        name: "surface"
      },
      {
        about: "Report the blueshift: how far this program is shifted, and what is shifting it",
        args: [
          {
            id: "file",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "FILE"
          },
          {
            help: "One JSON object: `rung` (or null with no declarations), `typed`, `total`, `analysed_nodes`, and `holding_back` with each factor's `kind`, `subject`, 1-based `line` and `detail`",
            id: "json",
            long: "json",
            takes: "flag",
            value_name: "JSON"
          },
          {
            help: "Per definition: its facts, the defaults they fire (memo, fusion, folding, the membership index, the native tier, stored results) and the fact a default that does not fire is missing",
            id: "defaults",
            long: "defaults",
            takes: "flag",
            value_name: "DEFAULTS"
          }
        ],
        groups: [{args: %w[file json defaults], id: "Shift", multiple: true}],
        name: "shift"
      },
      {
        about: "The morphology: what each posture grants, what it forfeits, which pairs are genuinely exclusive, and which language each shape corresponds to",
        name: "morph"
      },
      {
        about: "Print the language reference as JSON: operators, keywords, surface forms, Bluefile words, every bound name and every command, each read from the table the implementation runs on. `docs/REFERENCE.md` is rendered from it, and the README's commands and numbers",
        name: "reference"
      },
      {
        about: "Run a crashed process again from the trace its crash wrote, and say whether it crashed the same way. `blue run` writes traces to `BLUE_TRACE_DIR` (default: `blue-traces` in the temporary directory), a fatal exit's as a `.bluecrash`, which replays under its recorded hold. TRACE is a file or a crash hash (`b3:<hex>`, 8 digits at least) resolved in that directory",
        args: [
          {
            id: "trace",
            position: 1,
            required: true,
            takes: "one",
            value_name: "TRACE"
          }
        ],
        groups: [{args: ["trace"], id: "Replay", multiple: true}],
        name: "replay"
      },
      {
        about: "A crash trace, by its file or its crash hash: `dump` what it violated and where, `bisect` it to the fewest messages that still replay to it, `immunize` it into a test that locks the fix",
        commands: [
          {
            about: "What a crash violated and where: its class, the host name and capability a breach demanded, the breaching call's file, line and column, the hold, the exit and the mailbox",
            args: [
              {
                help: "A trace file, or a crash hash (`b3:<hex>`, 8 digits at least)",
                id: "crash",
                position: 1,
                required: true,
                takes: "one",
                value_name: "CRASH"
              },
              {id: "json", long: "json", takes: "flag", value_name: "JSON"}
            ],
            groups: [{args: %w[crash json], id: "Dump", multiple: true}],
            name: "dump"
          },
          {
            about: "The fewest messages the process took that still replay to the same crash, found by delta debugging against deterministic replay; the reduced trace is written beside the original under its own hash",
            args: [
              {
                id: "crash",
                position: 1,
                required: true,
                takes: "one",
                value_name: "CRASH"
              },
              {id: "json", long: "json", takes: "flag", value_name: "JSON"}
            ],
            groups: [{args: %w[crash json], id: "Bisect", multiple: true}],
            name: "bisect"
          },
          {
            about: "The crash's regression lock: a test that spawns the target, sends it the fewest messages that crashed it and asserts it took them, red until the target is fixed. Written into FILE, by default the file that defines the target",
            args: [
              {
                id: "crash",
                position: 1,
                required: true,
                takes: "one",
                value_name: "CRASH"
              },
              {
                id: "into",
                long: "into",
                takes: "one",
                ty: "path",
                value_name: "FILE"
              }
            ],
            groups: [{args: %w[crash into], id: "Immunize", multiple: true}],
            name: "immunize"
          }
        ],
        groups: [{args: [], id: "Crash", multiple: true}],
        name: "crash"
      },
      {
        about: "The obligation graph: list the registry, print the facts discovery reads, discover relations and candidate obligations, keep the history",
        commands: [
          {
            about: "Every obligation, relation kind and ratified relation, as the registry states them",
            args: [
              {
                help: "Print the rows as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              }
            ],
            groups: [{args: ["json"], id: "List", multiple: true}],
            name: "list"
          },
          {
            about: "The evidence discovery reads: one JSON line per registry row, the form denominator and every obligation site (finding or waiver) under ROOT. The same tree gives the same bytes",
            args: [
              {
                default: ["."],
                id: "root",
                position: 1,
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              },
              {
                help: "Read only these paths under ROOT (repeatable); every .b file under ROOT when none is given",
                id: "dirs",
                long: "in",
                takes: "many",
                value_name: "DIR"
              }
            ],
            groups: [{args: %w[root dirs], id: "Facts", multiple: true}],
            name: "facts"
          },
          {
            about: "Mine relations between obligations and candidate obligations from the facts of ROOT, the recorded history and the consumer rows, and print the discovery report; --check fails when the committed report differs",
            args: [
              {
                default: ["."],
                id: "root",
                position: 1,
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              },
              {
                help: "Read only these paths under ROOT (repeatable); every .b file under ROOT when none is given",
                id: "dirs",
                long: "in",
                takes: "many",
                value_name: "DIR"
              },
              {
                help: "Print the report as JSON instead of Markdown",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Compare the report with FILE and exit 1 when they differ",
                id: "check",
                long: "check",
                takes: "one",
                ty: "path",
                value_name: "FILE"
              }
            ],
            groups: [
              {args: %w[root dirs json check], id: "Discover", multiple: true}
            ],
            name: "discover"
          },
          {
            about: "Append the registry's debt per code to the history file when it moved since the last row, or with --backfill rebuild it from git; the history discovery reads for trades and fixes made together",
            args: [
              {
                default: ["gen/obligation-debt.tsv"],
                id: "file",
                position: 1,
                takes: "one",
                ty: "path",
                value_name: "FILE"
              },
              {
                help: "Rebuild the file from every commit of git's first-parent history that moved a ratchet or a held count",
                id: "backfill",
                long: "backfill",
                takes: "flag",
                value_name: "BACKFILL"
              }
            ],
            groups: [{args: %w[file backfill], id: "History", multiple: true}],
            name: "history"
          }
        ],
        groups: [{args: [], id: "Obligations", multiple: true}],
        name: "obligations"
      },
      {
        about: "arika, blue's word search: the word a draft already is (like), or a word by name (word)",
        commands: [
          {
            about: "The words a draft already is: each definition of FILE (or the one at FILE:LINE) matched to a blue word by def hash (T0), written shape (T1) and shape through a wrapper (T2), with the word's id and import line",
            args: [
              {
                id: "target",
                position: 1,
                required_unless: ["hook"],
                takes: "one",
                value_name: "FILE[:LINE]"
              },
              {
                help: "Print the facts as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                conflicts: ["json"],
                help: "Read Claude Code's PreToolUse JSON from stdin, lower the draft a Write, Edit or MultiEdit would leave in a .b file, print one advice line per word it already is, and always exit 0",
                id: "hook",
                long: "hook",
                takes: "flag",
                value_name: "HOOK"
              },
              {
                help: "Read each home word from the facts under this header (blue arika emit) instead of checking its package; facts whose root is not the header's are refused as blind",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              }
            ],
            groups: [
              {
                args: %w[target json hook snapshot facts],
                id: "Like",
                multiple: true
              }
            ],
            name: "like"
          },
          {
            about: "Find a blue word by NAME: its canonical spelling, an old spelling's new home, and catalogue glosses that mention NAME (T5)",
            args: [
              {
                id: "name",
                position: 1,
                required: true,
                takes: "one",
                value_name: "NAME"
              },
              {
                help: "Print the facts as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Search every word, old spelling and doc gloss of the facts under this header (blue arika emit) instead of WORD_SHAPES, the packages' sources and CATALOG.md; facts whose root is not the header's are refused as blind",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              }
            ],
            groups: [
              {args: %w[name json snapshot facts], id: "Word", multiple: true}
            ],
            name: "word"
          },
          {
            about: "Write the header SNAPSHOT.json for the bidamas under ROOT (each package's RFC 9162 unit_root and row count, and the snapshot_root over them) and, with --facts, the facts: every definition the engine sees as one JSON line (readable id, def_hash, shape hashes, gloss, file, line, legacy names). The same tree gives the same bytes",
            args: [
              {
                default: ["bidamas"],
                id: "roots",
                position: 1,
                takes: "many",
                ty: "path",
                value_name: "ROOTS"
              },
              {
                help: "Where to write the snapshot (default ROOT/SNAPSHOT.json)",
                id: "out",
                long: "out",
                takes: "one",
                ty: "path",
                value_name: "OUT"
              },
              {
                help: "Also write the facts, one row per line",
                id: "facts",
                long: "facts",
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              }
            ],
            groups: [{args: %w[roots out facts], id: "Emit", multiple: true}],
            name: "emit"
          },
          {
            about: "Blue words whose name, package or doc gloss match TEXT, ranked by BM25 (the junni words), from the facts",
            args: [
              {
                id: "text",
                position: 1,
                required: true,
                takes: "one",
                value_name: "TEXT"
              },
              {
                default: ["12"],
                id: "limit",
                long: "limit",
                takes: "one",
                ty: "usize",
                value_name: "LIMIT"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Find", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "find"
          },
          {
            about: "Every fact of one word, by pkg::name or readable id",
            args: [
              {
                id: "word",
                position: 1,
                required: true,
                takes: "one",
                value_name: "WORD"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Get", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "get"
          },
          {
            about: "The definitions that call a word, by pkg::name or readable id",
            args: [
              {
                id: "word",
                position: 1,
                required: true,
                takes: "one",
                value_name: "WORD"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Uses", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "uses"
          },
          {
            about: "Why a word exists and is shaped as it is: the reasons recorded for it (its @doc, the commits and docs/ROADMAP.md and docs/HORIZON.md lines that name it), what pins it (the tests that name it, its callers, the commit that first wrote it), each cited; `no recorded reason` when every source was read and none says why, blind when one could not be read",
            args: [
              {
                id: "word",
                position: 1,
                required: true,
                takes: "one",
                value_name: "WORD"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Why", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "why"
          },
          {
            about: "One bounded answer to write against a word: its id, kind, import line, doc, reach, the laws that hold it, its callers, its tests and what it calls, each list capped with its total, the whole at most 8192 bytes of JSON",
            args: [
              {
                id: "word",
                position: 1,
                required: true,
                takes: "one",
                value_name: "WORD"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Context", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "context"
          },
          {
            about: "Functions of MIN nodes or more that share one computed shape across words (T2 over the whole tree)",
            args: [
              {
                default: ["12"],
                id: "min",
                long: "min",
                takes: "one",
                ty: "usize",
                value_name: "MIN"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Groups", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "groups"
          },
          {
            about: "How PACKAGE's words moved since an older facts file: added, removed, and code or doc moved",
            args: [
              {
                id: "package",
                position: 1,
                required: true,
                takes: "one",
                value_name: "PACKAGE"
              },
              {
                help: "The older facts",
                id: "since",
                long: "since",
                required: true,
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Changed", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "changed"
          },
          {
            about: "Answer a named question over blue's knowledge graph (definitions, tests, docs and rules as khipu quads, asked through DuckDB): untested-CAPABILITY is every definition that reaches the capability and that no test or doc example names",
            args: [
              {
                id: "question",
                position: 1,
                required: true,
                takes: "one",
                value_name: "QUESTION"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Where to write the quad store (default: a file in the temp dir, removed after)",
                id: "store",
                long: "store",
                takes: "one",
                ty: "path",
                value_name: "FILE"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Ask", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "ask"
          },
          {
            about: "Ask every golden question of FILE (one `intent<TAB>word` per line, # comments) through find and name each whose word is no longer the top hit (G5)",
            args: [
              {
                id: "file",
                position: 1,
                required: true,
                takes: "one",
                ty: "path",
                value_name: "FILE"
              },
              {
                help: "Print the answer as one JSON object",
                id: "json",
                long: "json",
                takes: "flag",
                value_name: "JSON"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Golden", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "golden"
          },
          {
            about: "Write blue's definitions, tests, docs and rules as N-Quads to OUT",
            args: [
              {
                id: "out",
                position: 1,
                required: true,
                takes: "one",
                ty: "path",
                value_name: "OUT"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Quads", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "quads"
          },
          {
            about: "Print the MCP tool list, rendered from the blue schema TOOLS in arika.b",
            name: "tools"
          },
          {
            about: "Answer one MCP JSON-RPC request (REQUEST is the JSON text) from the facts, as the service would; a notification prints nothing",
            args: [
              {
                id: "request",
                position: 1,
                required: true,
                takes: "one",
                value_name: "REQUEST"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Mcp", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "mcp"
          },
          {
            about: "Serve the blue_word_* tools as an MCP server over Streamable HTTP (POST JSON-RPC to any path; /healthz answers ok)",
            args: [
              {
                default: ["127.0.0.1:8433"],
                id: "addr",
                position: 1,
                takes: "one",
                value_name: "ADDR"
              },
              {
                help: "Where blue_word_ask writes its quad store",
                id: "store",
                long: "store",
                takes: "one",
                ty: "path",
                value_name: "FILE"
              },
              {
                help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
                id: "snapshot",
                long: "snapshot",
                requires: ["facts"],
                takes: "one",
                ty: "path",
                value_name: "SNAPSHOT.json"
              },
              {
                help: "The facts the header roots (nix build .#arika-facts)",
                id: "facts",
                long: "facts",
                requires: ["snapshot"],
                takes: "one",
                ty: "path",
                value_name: "FACTS.jsonl"
              },
              {
                default: ["bidamas"],
                help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
                id: "root",
                long: "root",
                takes: "one",
                ty: "path",
                value_name: "ROOT"
              }
            ],
            groups: [
              {args: [], id: "Serve", multiple: true},
              {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
            ],
            name: "serve"
          }
        ],
        groups: [{args: [], id: "Arika", multiple: true}],
        name: "arika"
      },
      {
        about: "One bounded answer to write against a word (blue arika context): its id, kind, import line, doc, reach, the laws that hold it, its callers, its tests and what it calls, at most 8192 bytes of JSON",
        args: [
          {
            id: "word",
            position: 1,
            required: true,
            takes: "one",
            value_name: "WORD"
          },
          {
            help: "Print the answer as one JSON object",
            id: "json",
            long: "json",
            takes: "flag",
            value_name: "JSON"
          },
          {
            help: "Answer from the facts under this header; facts whose root is not the header's are refused as blind. Without it the facts of ROOT are built in process",
            id: "snapshot",
            long: "snapshot",
            requires: ["facts"],
            takes: "one",
            ty: "path",
            value_name: "SNAPSHOT.json"
          },
          {
            help: "The facts the header roots (nix build .#arika-facts)",
            id: "facts",
            long: "facts",
            requires: ["snapshot"],
            takes: "one",
            ty: "path",
            value_name: "FACTS.jsonl"
          },
          {
            default: ["bidamas"],
            help: "The bidamas to build the facts of when no header is given; `why` reads the git history holding it and the docs/ROADMAP.md and docs/HORIZON.md beside it",
            id: "root",
            long: "root",
            takes: "one",
            ty: "path",
            value_name: "ROOT"
          }
        ],
        groups: [
          {args: [], id: "Context", multiple: true},
          {args: %w[snapshot facts root], id: "FactsFrom", multiple: true}
        ],
        name: "context"
      },
      {
        about: "Execution receipts `blue run --receipts DIR` writes",
        commands: [
          {
            about: "Recompute a receipt's name from its bytes and check its form; any edit fails",
            args: [
              {
                id: "file",
                position: 1,
                required: true,
                takes: "one",
                ty: "path",
                value_name: "FILE"
              }
            ],
            groups: [{args: ["file"], id: "Verify", multiple: true}],
            name: "verify"
          }
        ],
        groups: [{args: [], id: "Receipt", multiple: true}],
        name: "receipt"
      },
      {
        about: "Show the bounds `blue` is running with, at any tier",
        args: [
          {
            choices: %w[bare discovered default custom env],
            default: ["env"],
            id: "tier",
            position: 1,
            takes: "one",
            ty: "choice",
            value_name: "TIER"
          },
          {
            id: "path",
            long: "path",
            takes: "one",
            ty: "path",
            value_name: "PATH"
          },
          {
            choices: %w[yaml json blue],
            default: ["yaml"],
            id: "format",
            long: "format",
            takes: "one",
            ty: "choice",
            value_name: "FORMAT"
          },
          {
            choices: %w[bare discovered default custom env],
            id: "diff",
            long: "diff",
            takes: "one",
            ty: "choice",
            value_name: "DIFF"
          }
        ],
        groups: [
          {
            args: %w[tier path format diff],
            id: "ConfigShowCommand",
            multiple: true
          }
        ],
        long_about: join_lines(
          [
            "Show the bounds `blue` is running with, at any tier.",
            "",
            "The fleet-uniform `config-show` surface, written in `config` rather than hand-rolled here — see `config` for what may live in it and why the surface is two fields."
          ]
        ),
        name: "config"
      },
      {
        about: "Start a program (a project with its own bidama), a `--bidama`, a `--script`, or a `--kernel` program, each passing `blue test` as written",
        args: [
          {
            help: "The directory to create, or with `--script` the file",
            id: "name",
            position: 1,
            required: true,
            takes: "one",
            ty: "path",
            value_name: "NAME"
          },
          {
            conflicts: %w[script kernel],
            id: "bidama",
            long: "bidama",
            takes: "flag",
            value_name: "BIDAMA"
          },
          {
            conflicts: ["kernel"],
            id: "script",
            long: "script",
            takes: "flag",
            value_name: "SCRIPT"
          },
          {
            help: "A kernel program with its loader: `blue test` runs it on the pure machine with no kernel, and `--allow kernel_bpf` loads it",
            id: "kernel",
            long: "kernel",
            takes: "flag",
            value_name: "KERNEL"
          }
        ],
        groups: [
          {args: %w[name bidama script kernel], id: "New", multiple: true}
        ],
        name: "new"
      },
      {
        about: "Rerun `check` (the default), `test` or `run` over each PATH whenever a watched file changes: `blue watch test lib.b`",
        args: [
          {
            id: "targets",
            position: 1,
            required: true,
            takes: "many",
            value_name: "[CMD] PATH"
          },
          {
            help: "The program's arguments, for `run`, after `--`",
            id: "args",
            last: true,
            position: 2,
            takes: "many",
            value_name: "ARGS"
          }
        ],
        groups: [{args: %w[targets args], id: "Watch", multiple: true}],
        name: "watch"
      },
      {
        about: "The Bluefile's `image(...)` entries, built through nix",
        commands: [
          {
            about: "Build an `image(...)` through nix and report the tarball, its size and its layers. With no NAME, every image the Bluefile declares",
            args: [
              {id: "name", position: 1, takes: "one", value_name: "NAME"},
              {
                default: ["."],
                help: "The project directory: its Bluefile.lock and its flake",
                id: "dir",
                long: "dir",
                takes: "one",
                ty: "path",
                value_name: "DIR"
              },
              {
                help: "The Linux system to build for",
                id: "system",
                long: "system",
                takes: "one",
                value_name: "SYSTEM"
              },
              {
                id: "nix_args",
                last: true,
                position: 2,
                takes: "many",
                value_name: "NIX_ARGS"
              }
            ],
            groups: [
              {args: %w[name dir system nix_args], id: "Build", multiple: true}
            ],
            long_about: join_lines(
              [
                "Build an `image(...)` through nix and report the tarball, its size and its layers. With no NAME, every image the Bluefile declares.",
                "",
                "Builds `<dir>#packages.<system>.image-<name>`, the project engine's lowering of the word. Images are Linux; off Linux the default system is x86_64-linux, built by a remote builder. Arguments after `--` go to `nix build` (`-- --override-input blue ../blue`)."
              ]
            ),
            name: "build"
          }
        ],
        groups: [{args: [], id: "Image", multiple: true}],
        name: "image"
      },
      {
        about: "The Bluefile's `workload(...)` entries, rendered for GitOps",
        commands: [
          {
            about: "Print a workload's rendered objects, or with `--write` rewrite every workload's committed `output` file. Reads Bluefile.lock, as nix does",
            args: [
              {id: "name", position: 1, takes: "one", value_name: "NAME"},
              {
                default: ["Bluefile.lock"],
                id: "lock",
                long: "lock",
                takes: "one",
                ty: "path",
                value_name: "LOCK"
              },
              {id: "write", long: "write", takes: "flag", value_name: "WRITE"}
            ],
            groups: [{args: %w[name lock write], id: "Render", multiple: true}],
            name: "render"
          }
        ],
        groups: [{args: [], id: "Workload", multiple: true}],
        name: "workload"
      },
      {
        about: "Compare the committed workload files with a cluster, read-only: exit 0 when they agree, 1 when they differ, 2 when the comparison failed. There is no `blue apply`; a GitOps reconciler applies the commit",
        args: [
          {
            help: "One workload; every workload when omitted",
            id: "name",
            position: 1,
            takes: "one",
            value_name: "NAME"
          },
          {
            help: "The kubeconfig context to read. Required: there is no default",
            id: "context",
            long: "context",
            takes: "one",
            value_name: "CONTEXT"
          },
          {
            default: ["Bluefile.lock"],
            id: "lock",
            long: "lock",
            takes: "one",
            ty: "path",
            value_name: "LOCK"
          },
          {
            default: ["kubectl"],
            help: "The kubectl to run",
            id: "kubectl",
            long: "kubectl",
            takes: "one",
            ty: "path",
            value_name: "KUBECTL"
          }
        ],
        groups: [
          {args: %w[name context lock kubectl], id: "DiffArgs", multiple: true}
        ],
        name: "diff"
      },
      {
        about: "The Bluefile's `registry(...)` entries: each backend's publish workflow rendered from Bluefile.lock, and the sui state of every pin (docs/REGISTRY.md)",
        commands: [
          {
            about: "Print one backend's workflow, or with --write rewrite every standing backend's committed output",
            args: [
              {id: "backend", position: 1, takes: "one", value_name: "BACKEND"},
              {
                default: ["Bluefile.lock"],
                id: "lock",
                long: "lock",
                takes: "one",
                ty: "path",
                value_name: "LOCK"
              },
              {id: "write", long: "write", takes: "flag", value_name: "WRITE"}
            ],
            groups: [
              {args: %w[backend lock write], id: "Render", multiple: true}
            ],
            name: "render"
          },
          {
            about: "The sui state of every pin: warm on the origin SUI_CACHE_URL names, cold, or absent; never fails",
            args: [
              {
                default: ["Bluefile.lock"],
                id: "lock",
                long: "lock",
                takes: "one",
                ty: "path",
                value_name: "LOCK"
              }
            ],
            groups: [{args: ["lock"], id: "Status", multiple: true}],
            name: "status"
          }
        ],
        groups: [{args: [], id: "Registry", multiple: true}],
        name: "registry"
      }
    ],
    groups: [{args: [], id: "Cli", multiple: true}],
    name: "blue"
  }
end

@doc """
main: Writes it as JSON.
"""
def main()
  write_file(
    getenv("GEN_OUT", "crates/blue-lang-cli/surface.json"),
    json_write(surface)
  )
end

@doc """
TAKES: How many values an argument can take.
"""
TAKES = %w[flag one many]

@doc """
TYPES: The kinds of value an argument can have.
"""
TYPES = %w[string path usize u64 u32 choice]

@doc """
commands_of: A command with those below it.
"""
def commands_of(c)
  append([c], flat_map(c["commands"] or [], commands_of))
end

@doc """
optional?: Whether a value is good, or not there.
"""
def optional?(v, valid)
  v.nil? or valid(v)
end

@doc """
reads?: Whether an argument is declared right.
"""
def reads?(a)
  string?(a["id"]) and
    optional?(a["takes"], (t) -> member?(t, TAKES)) and
    optional?(a["ty"], (t) -> member?(t, TYPES)) and
    optional?(a["position"], (p) -> integer?(p) and p >= 0) and
    optional?(a["long"], string?) and
    optional?(a["short"], (s) -> string?(s) and length(s) == 1)
end

test "the core's serde reads every command and argument the rendering holds", {
  kind: :rendering
}
  t = json_read(json_write(surface))
  cs = commands_of(t)
  assert length(cs) >= 80
  assert every?((c) -> string?(c["name"]), cs)
  args = flat_map(cs, (c) -> c["args"] or [])
  assert length(args) >= 230
  assert filter((a) -> not reads?(a), args) == []
end

test "a value the core's serde refuses fails the rendering test's reader"
  assert not reads?({"id" => "x", "takes" => "twice"})
  assert not reads?({"id" => "x", "ty" => "float"})
  assert not reads?({"takes" => "one"})
  assert reads?(
    {"id" => "x", "takes" => "many", "ty" => "path", "position" => 1}
  )
end
