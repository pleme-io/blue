//! `blue` — the command line.
//!
//! Every subcommand does **one** thing, per ★★ CLOSED-LOOP MASS-SYNTHESIS:
//! a monolithic `blue do-everything` is the shape this forbids. Each one is a
//! projection of the same pipeline, so `blue ast` and `blue run` cannot
//! disagree about what a program means — they read the same stages from
//! `blue_lang_runtime::pipeline`.
//!
//! ```text
//! blue FILE [ARGS]             run FILE quietly, as a script (`script`)
//! blue run     FILE            parse, check, erase, execute
//! blue fmt     FILE [--check]  the one formatting; --check exits 1 on drift
//! blue ast     FILE            the tatara-lisp form — homoiconicity, visible
//! blue erase   FILE            the tatara-lisp form after type erasure
//! blue check   FILE [--format json] [--fix]   every rule, the typing report
//! blue explain CODE | --list   what a diagnostic code means
//! blue query   QUERY [PATH...] [--json]   definitions a code query matches
//! blue doc     NAME | PKG      signature, doc line, namespace, tier, example
//! blue test    FILE|DIR [--filter P] [--coverage [--json]]   check, then run `test` blocks
//! blue profile FILE [--top N]  calls, time and allocations per function
//! blue trace   DEF FILE        every call of DEF, its arguments and its value
//! blue deps    BLUEFILE        resolve the manifest's dependencies
//! blue posture BLUEFILE        the posture the manifest's floors require
//! blue bluefile --json BLUEFILE         the evaluated manifest, as JSON
//! blue bluefile --confirm BLUEFILE...   exit 1 unless each Bluefile.lock is fresh
//! blue lock    [DIR...]        evaluate, pin every source, write Bluefile.lock
//! blue config  [TIER]          the bounds blue is running with
//! blue lsp                     speak LSP over stdio
//! blue serve                   one evaluation session as JSON lines on stdio
//! blue repl                    the same session at a terminal
//! blue eval    EXPR | FILE:L:C evaluate once, purely unless --allow names the host
//! blue banner                  the wordmark — the blueshift ramp
//! blue shift   FILE            how far this is shifted, and what is shifting it
//! blue reference               the language, from its own tables, as JSON
//! blue new     NAME            a program, `--bidama`, `--script` or `--kernel` (`scaffold`)
//! blue watch   [CMD] PATH...   rerun check, test or run on save (`watch`)
//! blue image build [NAME]      build a Bluefile image through nix: tarball, size, layers
//! blue workload render [NAME]  a workload's rendered objects; --write rewrites the files
//! blue diff --context CTX      the committed workloads against a cluster, read-only
//! blue registry render [B]    a registry entry as its publish workflow; status: sui per pin
//! ```
//!
//! `blue deps` and `blue posture` read a **Bluefile**, which is itself a blue
//! program — see `blue_lang_pkg::bluefile`. `posture` was previously absent
//! because there was no declaration surface to read a floor from; there is one
//! now.
//!
//! **Neither fetches anything.** Resolution is real; there is no registry
//! *client*, so `deps` resolves against the distribution already on
//! `BLUE_PATH` (via `GitRegistry`) and installs nothing. With no distribution
//! there, it says so rather than printing a hollow resolution.
//!
//! `blue bluefile` and `blue lock` are how nix reads blue without running it:
//! `lock` commits the evaluation, and
//! `--confirm` is the offline freshness gate the flake runs over every package.
//! `lock` is the one subcommand that starts a process — `nix flake prefetch`,
//! behind `blue_lang_pkg::lock::Prefetch` so no test reaches the network.
//!
//! Every subcommand runs under the bounds in `config` — resolved once, here,
//! and threaded down.
//!
//! `blue ast` and `blue erase` are separate on purpose: the difference
//! between them *is* the sliding scale, and being able to print both sides of
//! it is how a reader sees that annotations are consumed rather than carried.

mod arika;
mod census;
mod config;
mod cost;
mod crash;
mod debug;
mod defaults;
mod deploy;
mod diagnostics;
mod dl;
mod doc;
mod door;
mod facts;
mod inputs;
mod junit;
mod launch;
mod memo;
mod native;
mod obligations;
mod observe;
mod parallel;
mod prefetch;
mod query;
mod receipt;
mod record;
mod reference;
mod registry;
mod repl;
mod replay;
mod rigor;
mod scaffold;
mod script;
mod seam;
mod sigint;
mod source_lines;
mod stage;
mod test_cache;
mod watch;
mod witness;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use blue_lang_pkg::lock::{Freshness, LOCK_FILE};
use blue_lang_runtime::{pipeline, uses};
use clap::{CommandFactory, Parser, Subcommand};

use config::BlueConfig;

/// Counts allocations per thread so `blue profile` can say what each
/// definition allocated; two thread-local additions per allocation.
#[global_allocator]
static ALLOC: blue_lang_runtime::alloc::Counting = blue_lang_runtime::alloc::Counting;

#[derive(Parser)]
#[command(
    name = "blue",
    version,
    about = "The blue language: a Ruby/Elixir surface on tatara-lisp and Rust."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Parse, type-check, erase, and execute a program.
    Run {
        file: PathBuf,
        /// Supply a build input: `--input name=path`.
        ///
        /// The program must also `definput(name, "b3:…")`; the bytes are
        /// verified against that hash before any macro can read them. A
        /// mismatch is refused — see `blue_lang_runtime::inputs`.
        #[arg(long = "input", value_name = "NAME=PATH")]
        inputs: Vec<String>,
        #[arg(
            long = "allow",
            value_name = "CAPABILITY",
            help = repl::allow_help(
                "Hold the run to these host capabilities",
                "A host name the file writes outside them refuses the program before it runs; one reached through a bidama or a process is refused where it is called. A script's line 1 declares its own (`#!/usr/bin/env -S blue --allow filesystem`), and `--allow` and a Bluefile's `allow` only narrow them. A script that declares none, and that no Bluefile holds, runs with none. A file that is not a script runs with every capability, unless a Bluefile's `allow` holds it."
            )
        )]
        allow: Vec<String>,
        /// Write an execution receipt into DIR for the run and for each
        /// process when an incarnation ends: the definition's `def_hash`, the
        /// frame (granted, provided, withheld), the exit, and the host calls
        /// made through granted names. Each is canonical JSON named by the
        /// BLAKE3 hash of its bytes; `blue receipt verify` checks one.
        #[arg(long, value_name = "DIR")]
        receipts: Option<PathBuf>,
        /// With `--receipts`, each receipt also counts the steps its run or
        /// incarnation spent: `blue-receipt` version 3. Off by default, since
        /// a count moves with the code blue emits and so renames the receipt;
        /// the call memo is off under it, so the count is the evaluation's.
        #[arg(long, requires = "receipts")]
        receipt_steps: bool,
        /// With `--receipts`, record the run so `blue replay RECEIPT` runs it
        /// again: the run's receipt becomes `blue-receipt` version 6, naming
        /// the hashes of its inputs, its output and its tape, and beside it
        /// goes `<receipt hash>.run.json` with the source, the arguments and
        /// the tape of every host call's answer. A recorded run reads the
        /// virtual node clock and answers no call from the memo.
        #[arg(long, requires = "receipts")]
        record: bool,
        /// Do not print the program's final value. An installed command's
        /// output is what it writes (`write_stdout`), not the value its last
        /// expression happens to leave; `mkBlueApp` passes this, so a blue
        /// executable on PATH never ends its output with a stray `nil`.
        #[arg(long, short = 'q')]
        quiet: bool,
        /// Print the final value as one line of blue literal (a string keeps
        /// its quotes, `2.0` its point), after anything the program writes.
        #[arg(long)]
        literal: bool,
        /// `json` prints a runtime error as one JSON object on stdout, with
        /// its position and blue call stack.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Print the wall time of each pipeline stage to stderr after the run.
        #[arg(long)]
        timings: bool,
        /// Run every call, answering none from the memo `BLUE_MEMO` turns on.
        #[arg(long)]
        no_memo: bool,
        /// Evaluate on the bytecode VM instead of the tree-walker: the whole
        /// program, its `main` call included, compiled to one chunk. Every
        /// stage before evaluation is the same; the memo is off. The same
        /// as `--door vm`.
        #[arg(long)]
        vm: bool,
        /// Which evaluator runs the program: `auto` (the default) takes the
        /// VM when every construct the program uses is agreed by the
        /// conformance columns and the walker otherwise; `walker` and `vm`
        /// name one. `BLUE_DOOR` sets it when the flag is absent, so
        /// `BLUE_DOOR=walker` turns the VM door off. The memo, `--record`,
        /// `--receipt-steps` and `blue watch` keep `auto` on the walker.
        /// With `--timings` the report names the door, and
        /// `--door-receipt FILE` writes which door ran and why.
        #[arg(long, value_enum)]
        door: Option<DoorFlag>,
        /// Write the run's door receipt to FILE: canonical JSON (`blue-door`
        /// version 1) naming the door that ran, why, and the constructs that
        /// decided it.
        #[arg(long, value_name = "FILE")]
        door_receipt: Option<PathBuf>,
        /// The program's own arguments, after the file (use `--` before any
        /// that start with a dash): what `argv()` returns. Before 2026-09-27
        /// `run` refused any, so no blue program could take arguments.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Format a program. There is one formatting; this produces it.
    ///
    /// Several files may be named with `--check` or `--write`: each is
    /// reported, and the exit is non-zero if any drifted or was refused. That
    /// is what lets a gate hold a whole tree canonical in ONE command
    /// (`mkFmtCheck`, and `mkBidama`'s own build) rather than in a loop.
    Fmt {
        #[arg(required = true)]
        file: Vec<PathBuf>,
        /// Report drift and exit non-zero instead of rewriting.
        #[arg(long)]
        check: bool,
        /// Rewrite the file in place.
        #[arg(long)]
        write: bool,
    },
    /// Print the tatara-lisp form, annotations intact.
    ///
    /// `--resolved` prints the RESOLVED tree instead: every definition renamed
    /// to its runtime key (`retsu/first`, `%root/f` for a script) and every
    /// reference to what per-bidama namespaces bind it to (a builtin stays
    /// bare). `--json` adds, per reference, what today's flat rule and the
    /// namespace rule each bind it to — the data a migration is proven on.
    /// `--lines` wraps each statement of the resolved tree as `(%line LINE COLUMN
    /// form)`, what a compiler that names source lines reads. `--defs`
    /// prints, as JSON, each definition of the file with its `def_hash` and
    /// its slice: the resolved forms it reaches, each named after its own
    /// hash, what tier T3 compiles one derivation per hash from
    /// (`nix/native-defs.nix`).
    Ast {
        file: PathBuf,
        #[arg(long)]
        resolved: bool,
        /// Print the parsed tree as JSON, one node `[start, end, kind,
        /// payload]` per form with byte spans (a synthetic span is null):
        /// the oracle blue's own reader is held to (F1 of docs/PURE-BLUE.md).
        #[arg(long, conflicts_with = "resolved")]
        tree_json: bool,
        #[arg(long, requires = "resolved")]
        json: bool,
        #[arg(long, requires = "resolved")]
        lines: bool,
        #[arg(long, requires = "resolved")]
        defs: bool,
    },
    /// Print the tatara-lisp form after type erasure — what actually runs.
    Erase { file: PathBuf },
    /// Print the mid-level IR (docs/BACKENDS-PLAN.md, Phase 1): the checked
    /// program lowered to type-preserving SSA blocks — one module per
    /// package-or-file with its posture, record and union layouts, declared
    /// types, and a seam call at every posture/backend crossing (host words
    /// under a capability, calls into a module of another posture, the
    /// check stage's recorded boundary checks). Refuses a program with
    /// error-severity diagnostics, and names the first construct the IR
    /// does not model yet.
    Ir {
        file: PathBuf,
        /// Print the program's proof obligations instead of the modules:
        /// every partial operation the IR carries (Track V, V2 — the
        /// `proof(:audit)` posture's surface), one line per goal.
        #[arg(long)]
        goals: bool,
    },
    /// The seam verbs over the ABI corpus (docs/BLUE-SEAM.md): `roundtrip`
    /// proves S1 (emit, verify, read back, compare, re-emit byte-stable)
    /// over every row of the value battery's receipt, and `battery`
    /// derives the deterministic fault rows and refuses every one with
    /// its typed refusal (S2). Each prints one JSON receipt and exits
    /// non-zero on a failure or an accepted fault.
    Seam {
        #[command(subcommand)]
        cmd: seam::SeamCmd,
    },
    /// Check a program against every rule in the registry — unbound names,
    /// unused bindings, types, waivers — and report the typing analysis.
    ///
    /// Like `test`, and unlike `run`, this writes nothing: a file that is not
    /// canonically formatted is reported by code, each spelling the formatter
    /// rewrites where it stands, and when there is none the layout once, as
    /// B0024 at its first differing line. `blue check --fix` or `blue fmt
    /// --write` writes them, and only `--fix` writes here (`blue explain
    /// B0024` names what every door does). A loaded dependency's form is its
    /// producer's (`BLUE_FORM`, docs/COMPOUNDING.md).
    ///
    /// Exits non-zero when any error-severity diagnostic remains. Test blocks
    /// are checked too. `blue explain CODE` says what a code means.
    Check {
        #[arg(required_unless_present = "hook")]
        file: Option<PathBuf>,
        #[arg(
            long,
            conflicts_with_all = ["fix", "only"],
            help = "Print only each B0070 in FILE, with the word to use and its import line, one per line, and exit 0"
        )]
        reuse: bool,
        #[arg(
            long,
            requires = "reuse",
            help = "With --reuse: read Claude Code's PostToolUse JSON from stdin instead of FILE, take tool_input.file_path, stay silent unless it ends in .b and exists, and always exit 0"
        )]
        hook: bool,
        /// `text` for people; `json` prints one JSON object per diagnostic
        /// per line on stdout (JSON Lines). The fields are documented in
        /// docs/DIAGNOSTICS.md and are stable.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Apply every machine-applicable fix to the file, re-format it, and
        /// check again. Suggestions marked maybe-incorrect are never applied.
        #[arg(long)]
        fix: bool,
        /// With `--fix`: apply only these codes' machine fixes, to the file
        /// as written, with no re-format and no Bluefile edit. A project
        /// pinned to an older blue takes one rule's fix from this blue and
        /// formats with its own (`blue check --fix --only B0062 FILE`).
        #[arg(long, requires = "fix", value_name = "CODE")]
        only: Vec<String>,
        #[arg(
            long,
            help = "Check every definition again, reading and writing nothing in the check cache (BLUE_CHECK_CACHE=off does the same)"
        )]
        no_cache: bool,
    },
    /// Every definition under PATH (files, or directories of `.b` files; `.`
    /// when none) that satisfies QUERY, one line per hit:
    /// `file:line:col: definition  name = value…`.
    ///
    /// QUERY is tatara-lisp data, or the name of a `query(name, …)` in the
    /// Bluefile of this directory or above. Several clauses are their
    /// conjunction: (match PATTERN) (reaches CAP) (annotated) (unannotated)
    /// (calls NAME) (package NAME) (longer-than N)
    /// (kind function|macro|value|record|union) (and …) (or …) (not C). CAP
    /// is `host` or one capability, as `blue run --allow` names it. A PATTERN
    /// is tatara's `match` pattern over the
    /// resolved tree `blue ast` prints, every reference written as what it
    /// resolved to: `(match `(retsu/first ,xs))` is every call to retsu's
    /// first, with its argument bound to xs. A file that cannot be resolved is
    /// named on stderr and the exit is 1.
    Query {
        query: String,
        paths: Vec<PathBuf>,
        /// One JSON object per hit per line: file, line, column, definition,
        /// key, kind, bindings, reach.
        #[arg(long)]
        json: bool,
    },
    /// Make every reference each FILE makes to another bidama's definition
    /// explicit (`use("retsu", [:first])`, and the bidama's `needs`), keeping
    /// a file only when its resolved tree is proven unchanged. The tool is
    /// the blue program `zenbu/cli/migrate.b` of the distribution.
    Migrate {
        /// FILE... to make explicit, or `--strip PREFIX BIDAMA CALLER...` to
        /// strip a bidama's hand-made prefix and rewrite its callers.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        files: Vec<String>,
    },
    /// Scaffold DIR as a bidama ported from Rust: a stub per drivable `pub
    /// fn` of TARGET, the rows the original returns (recorded by compiling a
    /// harness against it), and a test per word that is red until the stub's
    /// body agrees with every row. TARGET is `FILE.rs[::name]` (a module,
    /// compiled with rustc) or `CRATE_DIR[::module::name]` (a path
    /// dependency, built with cargo). The tool is the blue program
    /// `zenbu/cli/naturalize.b` of the distribution.
    Naturalize { target: String, dir: PathBuf },
    /// What NAME is: its signature, doc line, namespace, tier and an example,
    /// for a builtin, `pkg::name`, or a bare name across the builtins and
    /// every bidama on BLUE_PATH; a bidama's name lists the package. The
    /// tool is the blue program `zenbu/cli/doc.b` of the distribution.
    Doc {
        #[arg(required_unless_present = "rows")]
        name: Option<String>,
        /// Look NAME up as this file reaches it: its own definitions first,
        /// and each answer's tier is how the file reaches it.
        #[arg(long)]
        file: Option<PathBuf>,
        /// One JSON object per answer.
        #[arg(long)]
        json: bool,
        /// The conformance rows compiled into this binary, as JSON; what
        /// `doc.b` reads a builtin's example from.
        #[arg(long, hide = true)]
        rows: bool,
        /// What blue derives about NAME, defined in FILE, as one JSON object:
        /// mondou's view (signature, rung, contract row, space, callers,
        /// refusals), which `doc.b` renders beside the `@doc`.
        #[arg(long, hide = true, requires = "file")]
        derived: bool,
    },
    /// The verb graph (`bidamas/mokuroku/graph`): `import` region or merged
    /// TSVs into its row files, `export` them back to TSV (the only writer of
    /// TSV), `check` its gates against the recorded baseline, `findings` of a
    /// TSV directory. The tool is the blue program
    /// `zenbu/cli/verbs.b` of the distribution.
    Verbs {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Each definition of FILE with its predicted price, in steps and
    /// allocations, its lists taken to hold 1000 elements (S1 of
    /// docs/ENGINES.md). The price table is measured once per binary from
    /// probe programs and kept in the cache.
    Cost { file: PathBuf },
    /// The execution bounds FILE's run measures to (W5.2 of docs/FACTS.md):
    /// it runs once, counting steps and allocated bytes, and proposes
    /// `bounds({steps:, alloc_bytes:})` at ten times each. `--accept` writes
    /// the proposal into the project's Bluefile and locks it; nothing is
    /// written without it. The tool is the blue program
    /// `zenbu/cli/bounds.b` of the distribution.
    Bounds {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Project health, the SDLC's `git status` (`docs/SDLC.md` §2 row S5):
    /// for DIR (`.` by default) every `generate` rendering is rebuilt into a
    /// temporary directory and compared byte for byte with the tracked file,
    /// every `.b` file is checked with its findings tallied per rule, the
    /// `test` blocks are counted and the suite run, and the lock is read for
    /// freshness and pinned sources. `--json` writes the same report as one
    /// JSON object. The exit status is the verdict: failure when a rendering
    /// is stale, missing or failed, the lock is stale or leaves a source
    /// unpinned or stray, a check finding is an error, or a test fails. The
    /// tool is the blue program `zenbu/cli/status.b` of the distribution.
    Status {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// How a bare NAME resolves at FILE:LINE: every tier of the resolution
    /// order, what each holds, and which wins.
    ExplainName {
        name: String,
        /// `path/to/file.b:LINE`.
        at: String,
    },
    /// Count, over every `.b` file under ROOT, each finding of every rule
    /// still being ratcheted in, and fail unless each count equals its
    /// registry row's `ratchet`. `--findings` lists them.
    Census {
        #[arg(default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        findings: bool,
        #[arg(
            long,
            help = "Judge definition copies instead: every definition of 12 or more nodes whose shape_hash is another scope's, per package, against the hadome baseline. A grown or new row exits 1; a shrink passes; a gone row is advisory; an absent baseline enforces nothing. docs/DIAGNOSTICS.md, \"The reuse ratchet\""
        )]
        reuse: bool,
        #[arg(
            long,
            requires = "reuse",
            help = "With --reuse: the baseline file (default ROOT/reuse.baseline)"
        )]
        baseline: Option<PathBuf>,
        #[arg(
            long,
            requires = "reuse",
            help = "With --reuse: write the measured rows to the baseline. A raised or new row needs --receipt"
        )]
        record: bool,
        #[arg(
            long,
            requires = "record",
            help = "With --record: why a row rises or is new, kept as a # line in the baseline"
        )]
        receipt: Option<String>,
        #[arg(
            long,
            requires = "reuse",
            help = "With --reuse: one JSON document: rows that broke, every copy with its home, the denominators"
        )]
        json: bool,
        #[arg(
            long,
            requires = "reuse",
            help = "With --reuse: one JSON object per definition of 12 or more nodes, with its shape_hash, and exit 0"
        )]
        facts: bool,
    },
    /// Explain a diagnostic code (`blue explain B0001`), or list them all.
    #[command(group(clap::ArgGroup::new("which").required(true).args(["code", "list", "memory"])))]
    Explain {
        code: Option<String>,
        /// List every code with its severity and one-line law.
        #[arg(long)]
        list: bool,
        /// Print the ownership facts kuzushi reads from FILE, one per line (M2).
        #[arg(long, value_name = "FILE")]
        memory: Option<PathBuf>,
        /// With `--memory`, print each fact as a JSON hint placed at the
        /// local it is about: `{"line", "column", "label"}`, one per line, the
        /// form the language server serves as inlay hints.
        #[arg(long, requires = "memory")]
        hints: bool,
    },
    /// Check the file (as `blue check` does), then run its `test` blocks. A
    /// directory runs every `.b` file under it holding a `test` block, in
    /// parallel, and ends with one summary line. With `--stage`, a project
    /// directory runs instead the Bluefile `check` rows of that stage, in
    /// the lock's order.
    Test {
        file: PathBuf,
        /// Run the `check` rows of the project in FILE whose row declares
        /// this stage: push, ci, post_merge or release.
        #[arg(long, value_name = "STAGE")]
        stage: Option<String>,
        /// With `--stage`, only the rows that declare this test kind.
        #[arg(long, value_name = "KIND", requires = "stage")]
        kind: Option<String>,
        /// Write the run as JUnit XML to FILE: a suite per file, a case per
        /// test.
        #[arg(long, value_name = "FILE")]
        junit: Option<PathBuf>,
        /// Run only shard I of N of a directory's files (`--shard 2/4`): the
        /// shards of one tree are disjoint and together hold it.
        #[arg(long, value_name = "I/N")]
        shard: Option<String>,
        /// Run the tests N times, the cache off after the first, and fail
        /// on a test whose verdict differs between runs: a flaky test.
        #[arg(long, value_name = "N", default_value_t = 1)]
        rerun: usize,
        /// Run only the tests whose name contains PATTERN.
        #[arg(long, value_name = "PATTERN")]
        filter: Option<String>,
        /// Count each definition's calls across the tests and list the
        /// definitions no test reached.
        #[arg(long)]
        coverage: bool,
        /// Print coverage as one JSON object per file.
        #[arg(long, requires = "coverage")]
        json: bool,
        /// Run every call, answering none from the memo `BLUE_MEMO` turns
        /// on. Coverage always does.
        #[arg(long)]
        no_memo: bool,
        /// Run every test, reporting none as cached from the test cache,
        /// which is on unless `BLUE_TEST_CACHE=off`, and check every form
        /// afresh. Coverage and facts always run every test.
        #[arg(long)]
        no_cache: bool,
        #[arg(
            long = "allow",
            value_name = "CAPABILITY",
            help = repl::allow_help(
                "Hold the tests to these host capabilities, as `blue run --allow` holds a program",
                "A host name a test reaches outside them is a capability breach, which fails that test; no `rescue` sees it. Without the flag the tests have every capability."
            )
        )]
        allow: Vec<String>,
        /// Write the run's facts for tameshi to FILE: the assertion tally,
        /// the steps and the frame. `blue-test-evidence.json` beside it
        /// names each test's controls, its target's `def_hash` and its own.
        /// `TAMESHI_FACTS` names FILE when the flag is not given.
        #[arg(long, value_name = "FILE")]
        facts: Option<PathBuf>,
        #[arg(
            long,
            value_name = "FILE",
            help = "Write to FILE the test cache's Merkle root over every passed key and, for each test reported cached, its key with an inclusion proof against that root"
        )]
        proofs: Option<PathBuf>,
    },
    /// Run a program and report every function it called: calls, inclusive
    /// and exclusive time, and what it allocated, most exclusive time first.
    Profile {
        file: PathBuf,
        /// How many functions to list.
        #[arg(long, default_value_t = 20)]
        top: usize,
        #[arg(long)]
        json: bool,
        /// Profile with every call run, none answered from the memo
        /// `BLUE_MEMO` turns on.
        #[arg(long)]
        no_memo: bool,
        /// The program's own arguments, after the file.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run a program and print each call of DEF with its arguments, and each
    /// exit with its value, to stderr.
    Trace {
        /// The definition, as the program writes it: `f` or `retsu::first`.
        def: String,
        file: PathBuf,
        /// Stop printing after this many lines (the count still runs).
        #[arg(long, default_value_t = 200)]
        limit: usize,
        /// The program's own arguments, after the file.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Resolve a Bluefile's dependencies. Does not fetch.
    Deps { file: PathBuf },
    /// Report the posture a Bluefile's declared floor requires.
    Posture { file: PathBuf },
    /// Print a Bluefile's evaluated manifest, or confirm its lock is fresh.
    #[command(group(clap::ArgGroup::new("mode").required(true).args(["json", "confirm"])))]
    Bluefile {
        /// Print the evaluated manifest as JSON — what `Bluefile.lock` records
        /// under `manifest`.
        #[arg(long)]
        json: bool,
        /// Exit non-zero unless the `Bluefile.lock` beside every named
        /// Bluefile is blue's evaluation of it. Offline.
        #[arg(long)]
        confirm: bool,
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Evaluate each directory's Bluefile, pin every `source(...)` with
    /// `nix flake prefetch`, and write `Bluefile.lock` beside it.
    Lock {
        /// Directories holding a Bluefile. The current one when none is named.
        dirs: Vec<PathBuf>,
        /// Keep each source the lock pins at the same URL at its locked
        /// revision, and pin only new or changed sources.
        #[arg(long)]
        keep: bool,
    },
    /// Seal FILE into an appliance payload: the program compiled (every `use`
    /// resolved, checked, erased) with the capability record its project's
    /// fresh `Bluefile.lock` verified, closed with its BLAKE3 digest. With
    /// `--runner`, OUT is the executable: the runner's bytes, then the payload.
    /// The appliance runs held to the record and takes no flags; a program
    /// outside a project, or a project that declares no `allow` or
    /// `virtualize`, runs pure.
    Bundle {
        file: PathBuf,
        /// The sealed payload, or the executable with `--runner`.
        #[arg(long, short = 'o', value_name = "OUT")]
        output: PathBuf,
        /// The `blue-appliance` runner to seal the payload onto.
        #[arg(long, value_name = "RUNNER", conflicts_with = "sources")]
        runner: Option<PathBuf>,
        /// Write the program's sources in place of a payload: its text and
        /// the text of every bidama it reaches, as JSON an engine with no
        /// filesystem (the wasm module in a page) runs from.
        #[arg(long)]
        sources: bool,
    },
    /// Run the language server, speaking LSP over stdin/stdout.
    Lsp,
    /// Debug a recorded run, speaking the Debug Adapter Protocol over
    /// stdin/stdout. The `launch` request names the receipt of a run
    /// recorded with `blue run --receipts DIR --record`; every stop re-runs
    /// that record from its tape to the step asked for, so a step back is a
    /// replay to the step before, never an undo. A step is a call of a
    /// definition or its return. The program's own output goes to stderr.
    Debug,
    /// Serve one evaluation session as JSON lines on stdin/stdout:
    /// the door an editor drives.
    Serve(repl::SessionArgs),
    /// An evaluation session at the terminal.
    Repl(repl::SessionArgs),
    /// Evaluate EXPR, or the top-level form at FILE:LINE:COL in that file's
    /// context, and print its value.
    Eval {
        target: String,
        #[command(flatten)]
        session: repl::SessionArgs,
    },
    /// Print blue's wordmark.
    Banner,
    /// Report the blueshift: how far this program is shifted, and what is
    /// shifting it.
    Shift {
        file: PathBuf,
        /// One JSON object: `rung` (or null with no declarations), `typed`,
        /// `total`, `analysed_nodes`, and `holding_back` with each factor's
        /// `kind`, `subject`, 1-based `line` and `detail`.
        #[arg(long)]
        json: bool,
        /// Per definition: its facts, the defaults they fire (memo, fusion,
        /// folding, the membership index, the native tier, stored results)
        /// and the fact a default that does not fire is missing.
        #[arg(long)]
        defaults: bool,
    },
    /// The morphology: what each posture grants, what it forfeits, which pairs
    /// are genuinely exclusive, and which language each shape corresponds to.
    Morph,
    /// Print the language reference as JSON: operators, keywords, surface
    /// forms, Bluefile words, every bound name and every command, each read
    /// from the table the implementation runs on. `docs/REFERENCE.md` is
    /// rendered from it, and the README's commands and numbers.
    Reference,
    /// Run a crashed process again from the trace its crash wrote, and say
    /// whether it crashed the same way. `blue run` writes traces to
    /// `BLUE_TRACE_DIR` (default: `blue-traces` in the temporary directory),
    /// a fatal exit's as a `.bluecrash`, which replays under its recorded
    /// hold. TRACE is a file or a crash hash (`b3:<hex>`, 8 digits at least)
    /// resolved in that directory.
    Replay { trace: String },
    /// A crash trace, by its file or its crash hash: `dump` what it violated
    /// and where, `bisect` it to the fewest messages that still replay to
    /// it, `immunize` it into a test that locks the fix.
    Crash {
        #[command(subcommand)]
        cmd: crash::CrashCmd,
    },
    #[command(
        about = "The obligation graph: list the registry, print the facts discovery reads, discover relations and candidate obligations, keep the history"
    )]
    Obligations {
        #[command(subcommand)]
        cmd: obligations::ObligationsCmd,
    },
    #[command(
        about = "arika, blue's word search: the word a draft already is (like), or a word by name (word)"
    )]
    Arika {
        #[command(subcommand)]
        cmd: arika::ArikaCmd,
    },
    #[command(
        about = "One bounded answer to write against a word (blue arika context): its id, kind, import line, doc, reach, the laws that hold it, its callers, its tests and what it calls, at most 8192 bytes of JSON"
    )]
    Context {
        word: String,
        #[arg(long, help = "Print the answer as one JSON object")]
        json: bool,
        #[command(flatten)]
        from: arika::FactsFrom,
    },
    /// Execution receipts `blue run --receipts DIR` writes.
    Receipt {
        #[command(subcommand)]
        cmd: receipt::ReceiptCmd,
    },
    /// Show the bounds `blue` is running with, at any tier.
    ///
    /// The fleet-uniform `config-show` surface, supplied by shikumi rather
    /// than hand-rolled here — see `config` for what may live in it and why
    /// the surface is two fields.
    Config(shikumi::cli::ConfigShowCommand),
    /// Start a program (a project with its own bidama), a `--bidama`, a
    /// `--script`, or a `--kernel` program, each passing `blue test` as written.
    New {
        /// The directory to create, or with `--script` the file.
        name: PathBuf,
        #[arg(long, conflicts_with_all = ["script", "kernel"])]
        bidama: bool,
        #[arg(long, conflicts_with = "kernel")]
        script: bool,
        /// A kernel program with its loader: `blue test` runs it on the pure
        /// machine with no kernel, and `--allow kernel_bpf` loads it.
        #[arg(long)]
        kernel: bool,
    },
    /// Rerun `check` (the default), `test` or `run` over each PATH whenever a
    /// watched file changes: `blue watch test lib.b`.
    Watch {
        #[arg(required = true, value_name = "[CMD] PATH")]
        targets: Vec<String>,
        /// The program's arguments, for `run`, after `--`.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// The Bluefile's `image(...)` entries, built through nix.
    Image {
        #[command(subcommand)]
        cmd: deploy::ImageCmd,
    },
    /// The Bluefile's `workload(...)` entries, rendered for GitOps.
    Workload {
        #[command(subcommand)]
        cmd: deploy::WorkloadCmd,
    },
    /// Compare the committed workload files with a cluster, read-only: exit 0
    /// when they agree, 1 when they differ, 2 when the comparison failed.
    /// There is no `blue apply`; a GitOps reconciler applies the commit.
    Diff(deploy::DiffArgs),
    #[command(
        about = "The Bluefile's `registry(...)` entries: each backend's publish workflow rendered from Bluefile.lock, and the sui state of every pin (docs/REGISTRY.md)"
    )]
    Registry {
        #[command(subcommand)]
        cmd: registry::RegistryCmd,
    },
}

fn main() -> ExitCode {
    launch::apply();
    let _held = blue_lang_runtime::scratch::ReleaseOnDrop;
    blue_lang_pkg::embedded::install_word_shapes();
    if blue_lang_pkg::load_path::restoring(&|v| std::env::var(v).ok()) {
        blue_lang_pkg::load_path::restore_sources_with(Box::new(prefetch::NixPrefetch));
    }
    // `blue FILE [ARGS]` is `blue run --quiet FILE -- ARGS` (`script`).
    let argv = script::route(std::env::args_os().collect(), &Cli::command());
    let code = match dispatch(Cli::parse_from(argv)) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("blue: {e}");
            match &e {
                CliError::Blue(run) => failure_code(run),
                _ => ExitCode::FAILURE,
            }
        }
    };
    inputs::release(code != ExitCode::SUCCESS);
    evict_check_cache();
    code
}

struct CheckTier {
    store: std::sync::OnceLock<Option<blue_lang_mondou::store::Store>>,
    wrote: std::sync::atomic::AtomicBool,
}

impl CheckTier {
    fn store(&self) -> Option<&blue_lang_mondou::store::Store> {
        self.store
            .get_or_init(|| blue_lang_mondou::store::open_tier("check"))
            .as_ref()
    }
}

impl blue_lang_runtime::check_cache::CheckStore for CheckTier {
    fn load(
        &self,
        bucket: &blue_lang_runtime::def_hash::DefHash,
    ) -> std::collections::HashMap<[u8; 32], Vec<u8>> {
        let Some(store) = self.store() else {
            return std::collections::HashMap::new();
        };
        let read = store.load(bucket);
        if read.shared > 0 {
            self.wrote.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        read.entries
            .into_iter()
            .map(|(k, s)| (k, s.value))
            .collect()
    }

    fn append(
        &self,
        bucket: &blue_lang_runtime::def_hash::DefHash,
        entries: &[([u8; 32], Vec<u8>)],
    ) {
        if let Some(store) = self.store() {
            self.wrote.store(true, std::sync::atomic::Ordering::Relaxed);
            blue_lang_runtime::check_cache::CheckStore::append(store, bucket, entries);
        }
    }

    fn identity(&self) -> Option<[u8; 32]> {
        self.store().map(|s| s.identity().0)
    }
}

static CHECK_TIER: std::sync::OnceLock<CheckTier> = std::sync::OnceLock::new();

fn install_check_cache(no_cache: bool) -> Result<(), CliError> {
    use blue_lang_runtime::check_cache;
    let on = check_cache::enabled(std::env::var(check_cache::ENV).ok().as_deref())
        .map_err(CliError::Pkg)?;
    if !on || no_cache {
        return Ok(());
    }
    let tier = CHECK_TIER.get_or_init(|| CheckTier {
        store: std::sync::OnceLock::new(),
        wrote: std::sync::atomic::AtomicBool::new(false),
    });
    check_cache::install_deferred(tier);
    use blue_lang_runtime::program_cache;
    program_cache::install(
        program_cache::enabled(std::env::var(program_cache::ENV).ok().as_deref())
            .map_err(CliError::Pkg)?,
    );
    Ok(())
}

fn evict_check_cache() {
    let Some(tier) = CHECK_TIER.get() else {
        return;
    };
    if tier.wrote.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some(store) = tier.store.get().and_then(Option::as_ref) {
            let _ = store.evict();
        }
    }
}

fn failure_code(e: &blue_lang_runtime::RunError) -> ExitCode {
    ExitCode::from(e.exit_status())
}

use door::DoorFlag;

/// `blue check`'s output shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
enum Format {
    Text,
    Json,
}

/// One error type for the CLI's own failures, so every exit path is typed.
#[derive(Debug, thiserror::Error)]
enum CliError {
    #[error("{path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{0}")]
    Blue(#[from] blue_lang_runtime::RunError),
    #[error("{0}")]
    Fmt(String),
    #[error("{0}")]
    Pkg(String),
    #[error("{0}")]
    Usage(String),
    #[error("the program {name} is in no root of the load path [{searched}] and none is compiled in: run the wrapped blue, which sets BLUE_DIST, or set BLUE_PATH to a root that holds {name}")]
    Program { name: String, searched: String },
    /// blue compiles only canonical source; `blue_lang_pkg::canonical`.
    #[error("{0}")]
    Refused(#[from] blue_lang_pkg::canonical::Refusal),
    #[error("{0}")]
    Config(#[from] shikumi::cli::ConfigShowError),
    #[error("{0}")]
    Bluefile(#[from] blue_lang_pkg::BluefileError),
    #[error("{0}")]
    Lock(#[from] blue_lang_pkg::lock::LockError),
    #[error("could not render JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Deploy(#[from] deploy::DeployError),
    #[error("{0}")]
    Registry(#[from] registry::RegistryCliError),
    #[error("no diagnostic code `{0}`; `blue explain --list` lists them")]
    UnknownCode(String),
    /// `--json` prints ONE manifest; several would need a container shape, and
    /// inventing one here would be a second schema beside the lock's.
    #[error("`blue bluefile --json` prints one manifest, and {got} Bluefiles were named")]
    JsonTakesOne { got: usize },
}

/// One line of `blue bluefile --confirm` output: which Bluefile, and its
/// verdict (`{"status": "fresh"}` or `{"status": "stale", "reason": …}`).
#[derive(serde::Serialize)]
struct Confirmation<'a> {
    bluefile: String,
    #[serde(flatten)]
    verdict: &'a Freshness,
}

/// The source of a file blue is about to COMPILE without writing it:
/// canonical, or refused naming `blue fmt --write` (`blue_lang_pkg::canonical`).
/// `test` reads it here; a door that only looks (`fmt`, `ast`, `erase`,
/// `explain-name`) reads it with [`read`], as written.
fn read_compiled(path: &Path) -> Result<String, CliError> {
    Ok(blue_lang_pkg::canonical::read_source(
        path,
        blue_lang_pkg::canonical::Policy::from_env(),
    )?)
}

/// The source of a file blue is about to RUN: canonical, or formatted in
/// place first (`BLUE_LAYOUT=judge` refuses instead). `run`, `profile` and
/// `trace` read it here.
pub(crate) fn read_run(path: &Path) -> Result<String, CliError> {
    Ok(blue_lang_pkg::canonical::read_source(
        path,
        blue_lang_pkg::canonical::Policy::run(),
    )?)
}

fn dir_of(file: &Path) -> PathBuf {
    file.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf()
}

/// The directory of the Bluefile a file answers to: a level has none of its
/// own, so its root's.
fn manifest_dir_of(file: &Path) -> PathBuf {
    let dir = dir_of(file);
    std::fs::canonicalize(&dir)
        .unwrap_or_else(|_| dir.clone())
        .ancestors()
        .find(|d| d.join(blue_lang_pkg::MANIFEST_FILE).is_file())
        .map_or(dir, Path::to_path_buf)
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, CliError> {
    std::fs::read(path).map_err(|source| CliError::Read {
        path: path.display().to_string(),
        source,
    })
}

fn read(path: &Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|source| CliError::Read {
        path: path.display().to_string(),
        source,
    })
}

/// Parse under the CONFIGURED nesting bound.
///
/// Every direct parse the CLI performs goes through here rather than through
/// `blue_lang_runtime::parse`, for the same reason the pipeline owns stage
/// order: a second door that quietly uses the compiled-in default would make
/// `max_expr_depth` true of some subcommands and not others, and nothing would
/// say which.
/// One spanned node as `[start, end, kind, payload]`: kind `nil`, `sym`, `kw`,
/// `str`, `int`, `float`, `bool`, `list` (payload the children), or `quote`,
/// `quasiquote`, `unquote`, `unquote_splice` (payload the one child). A
/// synthetic span (`usize::MAX`) is null.
fn tree_json(node: &blue_lang_syntax::Spanned) -> serde_json::Value {
    use serde_json::{json, Value};
    use tatara_lisp::{Atom, SpannedForm};
    let at = |n: usize| {
        if n == usize::MAX {
            Value::Null
        } else {
            json!(n)
        }
    };
    let (s, e) = (at(node.span.start), at(node.span.end));
    match &node.form {
        SpannedForm::Nil => json!([s, e, "nil"]),
        SpannedForm::Atom(a) => match a {
            Atom::Symbol(x) => json!([s, e, "sym", x]),
            Atom::Keyword(x) => json!([s, e, "kw", x]),
            Atom::Str(x) => json!([s, e, "str", x]),
            Atom::Int(x) => json!([s, e, "int", x]),
            Atom::Float(x) => json!([s, e, "float", x]),
            Atom::Bool(x) => json!([s, e, "bool", x]),
        },
        SpannedForm::List(items) => {
            json!([
                s,
                e,
                "list",
                items.iter().map(tree_json).collect::<Vec<_>>()
            ])
        }
        SpannedForm::Quote(c) => json!([s, e, "quote", tree_json(c)]),
        SpannedForm::Quasiquote(c) => json!([s, e, "quasiquote", tree_json(c)]),
        SpannedForm::Unquote(c) => json!([s, e, "unquote", tree_json(c)]),
        SpannedForm::UnquoteSplice(c) => json!([s, e, "unquote_splice", tree_json(c)]),
    }
}

fn parse(src: &str, cfg: &BlueConfig) -> Result<Vec<blue_lang_syntax::Sexp>, CliError> {
    Ok(blue_lang_runtime::parse_with_depth(
        src,
        cfg.max_expr_depth,
    )?)
}

/// [`parse`] keeping every node's source span, under the same configured bound.
fn parse_tree(src: &str, cfg: &BlueConfig) -> Result<Vec<blue_lang_syntax::Spanned>, CliError> {
    Ok(blue_lang_runtime::parse_tree_with_depth(
        src,
        cfg.max_expr_depth,
    )?)
}

/// A `file:line:col` prefix.
///
/// A typed `Display` rather than a `format!` at the call site, per ★★ TYPED
/// EMISSION: a consumer that needed the text was a missing `Display`, not a
/// licence to build the string by interpolation. Both `line` and `col` are
/// ONE-based here, because this string is read by humans and by editors, and
/// both count from 1 — `Span::line_col` already answers in those terms.
struct Located {
    file: String,
    line: usize,
    col: usize,
}

impl std::fmt::Display for Located {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}:{}:", self.file, self.line, self.col)
    }
}

/// The distribution on `BLUE_PATH`, if any root holds one.
///
/// Roots are searched in order and the FIRST non-empty one wins — the same
/// "first match wins" rule `LoadPath` itself documents, so `blue deps` and
/// `use(...)` cannot disagree about which distribution is in effect.
fn scan_registry() -> Result<Option<blue_lang_pkg::git_registry::GitRegistry>, CliError> {
    use blue_lang_pkg::git_registry::{GitRegistry, GitRegistryError};
    for root in blue_lang_pkg::load_path::Environment::from_env().installed_roots() {
        let registry = match GitRegistry::scan(&root) {
            Ok(r) => r,
            // A stale entry in a `PATH`-shaped list is normal, so an unreadable
            // root is skipped. A Bluefile that EXISTS and does not parse is a
            // broken package and is reported — the scanner draws that line
            // deliberately, and swallowing it here would undo it.
            Err(GitRegistryError::Unreadable { .. }) => continue,
            Err(e @ GitRegistryError::BadManifest { .. }) => {
                return Err(CliError::Pkg(e.to_string()))
            }
        };
        if !registry.is_empty() {
            return Ok(Some(registry));
        }
    }
    Ok(None)
}

fn dispatch(cli: Cli) -> Result<ExitCode, CliError> {
    // Resolved ONCE, at the top, and threaded down — never re-read per
    // subcommand. Two reads of a config are two chances to disagree about it,
    // and the pipeline's own lesson (one place owns the order) applies to the
    // bounds the pipeline runs under just as much.
    let cfg = config::resolve();
    blue_lang_check::evolution::FormJudge::from_env().map_err(CliError::Pkg)?;
    blue_lang_check::evolution::Layout::from_env().map_err(CliError::Pkg)?;
    // Before any interpreter is built, so every evaluating door — run, test,
    // the LSP, a Bluefile — runs under the configured bounds.
    blue_lang_runtime::set_execution_bounds(cfg.execution_bounds());
    blue_lang_runtime::wire::set_flash_rate(cfg.flash_bytes_per_second);
    if let Some(table) = cost::cached() {
        blue_lang_runtime::cost::install(table);
    }
    install_check_cache(matches!(
        &cli.cmd,
        Cmd::Check { no_cache: true, .. } | Cmd::Test { no_cache: true, .. }
    ))?;
    blue_lang_proc::node::set_trace_dir(replay::trace_dir());
    blue_lang_proc::node::set_journal_bound(replay::journal_bound());
    if let Cmd::Run { file, .. } = &cli.cmd {
        blue_lang_proc::node::set_schedulers(
            blue_lang_pkg::capabilities::schedulers_for(file).unwrap_or(cfg.schedulers),
        );
    }
    // `self_exe` answers with THIS binary only because it is the blue CLI;
    // any other embedder leaves it nil (blue_lang_runtime::sys::set_blue_exe).
    if let Ok(me) = std::env::current_exe() {
        blue_lang_runtime::sys::set_blue_exe(me.to_string_lossy().into_owned());
    }
    match cli.cmd {
        Cmd::Replay { trace } if trace.ends_with(blue_lang_runtime::receipt::EXTENSION) => {
            record::replay(&cfg, Path::new(&trace))
        }
        Cmd::Replay { trace } => crash::resolve(&trace)
            .and_then(|path| replay::run(&path))
            .map_err(CliError::Fmt),
        Cmd::Crash { cmd } => crash::run(cmd).map_err(CliError::Fmt),
        Cmd::Arika { cmd } => arika::run(cmd).map_err(CliError::Fmt),
        Cmd::Context { word, json, from } => {
            arika::run(arika::ArikaCmd::Context { word, json, from }).map_err(CliError::Fmt)
        }
        Cmd::Receipt { cmd } => Ok(receipt::run(cmd)),
        Cmd::Obligations { cmd } => obligations::run(cmd).map_err(CliError::Pkg),
        Cmd::Run {
            file,
            inputs,
            allow,
            receipts,
            receipt_steps,
            record,
            quiet,
            literal,
            format,
            timings,
            no_memo,
            vm,
            door,
            door_receipt,
            args,
        } => {
            if timings {
                blue_lang_runtime::timings::enable();
            }
            blue_lang_runtime::pipeline::leave_trees(
                std::env::var("BLUE_LEAVE").as_deref() != Ok("off"),
            );
            sigint::stop();
            if !record
                && receipts.is_none()
                && door_receipt.is_none()
                && inputs::current(&file, &args)?
            {
                return Ok(ExitCode::SUCCESS);
            }
            let invoked = invoke(
                &cfg,
                Invocation {
                    file: &file,
                    src: None,
                    inputs: &inputs,
                    allow: &allow,
                    receipts: receipts.as_deref(),
                    receipt_steps,
                    no_memo,
                    executor: door::executor(vm, door, std::env::var(door::ENV).ok().as_deref())
                        .map_err(CliError::Fmt)?,
                    args: args.clone(),
                    taping: if record {
                        record::Taping::Record
                    } else {
                        record::Taping::Off
                    },
                    watch: None,
                },
            )?;
            let taken = invoked.account.door.lock().ok().and_then(|d| d.clone());
            if let (Some(file), Some(taken)) = (&door_receipt, &taken) {
                door::write(file, taken);
            }
            if let Some(dir) = &receipts {
                if record {
                    record::write(
                        dir,
                        &invoked,
                        &record::Inputs {
                            file: &file,
                            inputs: &inputs,
                            allow: &allow,
                            args: &args,
                            receipt_steps,
                        },
                    );
                } else {
                    receipt::write_run(dir, invoked.hold.as_ref(), &invoked.account, &invoked.ran);
                }
            }
            let ran = invoked.ran;
            let out = match ran {
                Err(e) if format == Format::Json => {
                    println!("{}", serde_json::to_string(&observe::error_json(&e))?);
                    return Ok(failure_code(&e));
                }
                out => out?,
            };
            if !quiet {
                println!("{}", render(&out.value));
            }
            if literal {
                println!("{}", blue_lang_runtime::stdlib::literal_line(&out.value));
            }
            if timings {
                eprint!("{}", blue_lang_runtime::timings::report());
                if let Some(taken) = &taken {
                    eprintln!("door     {}", taken.ran.name());
                }
            }
            native::ask_for_build(&file, blue_lang_runtime::timings::evaluated());
            memo::note_slow(&file, blue_lang_runtime::timings::evaluated());
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Fmt { file, check, write } => {
            if !check && !write && file.len() != 1 {
                return Err(CliError::Fmt(
                    "`blue fmt` prints ONE file; name several with --check or --write".into(),
                ));
            }
            let mut failed = false;
            for file in &file {
                let src = read(file)?;
                // The LOSSLESS rendering is the canonical form of a file that
                // has comments, so `--check` must compare against it. Comparing
                // against the comment-stripped rendering made every commented
                // file report "not formatted" forever — a --check that can
                // never be satisfied.
                let formatted = match blue_lang_pkg::canonical::format_resolved(file, &src) {
                    Ok(f) => f,
                    Err(e) if check || write => {
                        eprintln!("blue: {}: {e}", file.display());
                        failed = true;
                        continue;
                    }
                    Err(e) => return Err(CliError::Fmt(e.to_string())),
                };
                if check {
                    // Compare trimmed: a trailing newline is not drift.
                    if formatted.trim_end() != src.trim_end() {
                        eprintln!(
                            "{}: not formatted{}; run blue fmt --write {}",
                            file.display(),
                            blue_lang_pkg::canonical::rules_named(&src),
                            file.display()
                        );
                        failed = true;
                    }
                } else if write {
                    // The LOSSLESS path, because this overwrites the file.
                    // `--write` used to delete every comment silently; a
                    // comment the formatter cannot place is refused above.
                    std::fs::write(file, &formatted).map_err(|source| CliError::Write {
                        path: file.display().to_string(),
                        source,
                    })?;
                } else {
                    print!("{formatted}");
                }
            }
            Ok(exit(!failed))
        }

        Cmd::Ast {
            file,
            tree_json: true,
            ..
        } => {
            let forms =
                blue_lang_syntax::parse_program_tree_with_depth(&read(&file)?, cfg.max_expr_depth)
                    .map_err(|e| CliError::Usage(e.to_string()))?;
            let nodes: Vec<serde_json::Value> = forms.iter().map(tree_json).collect();
            println!("{}", serde_json::Value::Array(nodes));
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Ast {
            file,
            resolved: false,
            ..
        } => {
            for form in parse(&read(&file)?, &cfg)? {
                println!("{form}");
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Ast {
            file,
            json,
            lines,
            defs,
            ..
        } => {
            use pipeline::{check_entry, Checking};
            let loader = blue_lang_pkg::load_path::LoadPath::for_entry(&file);
            let src = read(&file)?;
            let checked = check_entry(
                uses::Entry {
                    path: Some(&file),
                    text: &src,
                },
                &loader,
                None,
                Checking::WithTests,
            )?;
            let resolved = checked.resolve();
            if defs {
                let tree = resolved.resolved_tree(
                    checked.program.forms(),
                    blue_lang_check::names::Rule::Namespaced,
                );
                let out = native::defs(&checked.program, &checked.lowered(), &tree)
                    .map_err(CliError::Usage)?;
                println!("{}", serde_json::to_string_pretty(&out)?);
            } else if json {
                println!("{}", diagnostics::resolved_json(&checked, &resolved)?);
            } else {
                let tree = resolved.resolved_tree(
                    checked.program.forms(),
                    blue_lang_check::names::Rule::Namespaced,
                );
                if lines {
                    let path = file.display().to_string();
                    println!("{}", source_lines::source_form(&path, &src));
                }
                for (i, form) in tree.iter().enumerate() {
                    if checked.program.owner_of(i) == Some(uses::ResolvedProgram::ENTRY) {
                        if lines {
                            let marked = source_lines::with_source_lines(form.clone(), &src);
                            println!("{}", marked.to_sexp());
                        } else {
                            println!("{}", form.to_sexp());
                        }
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Erase { file } => {
            // The SPANNED door — erasure runs on spans, so this is the tree it
            // takes. Printed through `to_sexp`, which is the projection that
            // throws the positions away: they are what the erased tree is FOR
            // downstream, and `Spanned` has no `Display` precisely so a caller
            // has to say out loud that it is dropping them.
            let forms = parse_tree(&read(&file)?, &cfg)?;
            for form in blue_lang_runtime::to_sexps(&blue_lang_runtime::erase_types(&forms)) {
                println!("{form}");
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Ir { file, goals } => {
            // The pipeline's own door, never a reassembly of its stages: the
            // IR lowers the CHECKED program (`check_entry`), the same thing
            // `blue run` and `blue check` build.
            use pipeline::{check_entry, Checking};
            let loader = blue_lang_pkg::load_path::LoadPath::for_entry(&file);
            let src = read(&file)?;
            let checked = check_entry(
                uses::Entry {
                    path: Some(&file),
                    text: &src,
                },
                &loader,
                None,
                Checking::Program,
            )?;
            if !checked.outcome.ok() {
                for d in checked.outcome.errors() {
                    eprintln!("{}", pipeline::render(&checked.program, d));
                }
                return Ok(ExitCode::FAILURE);
            }
            match blue_lang_ir::lower(&checked) {
                Ok(modules) if goals => {
                    for goal in blue_lang_ir::goals(&modules) {
                        println!("{goal}");
                    }
                    Ok(ExitCode::SUCCESS)
                }
                Ok(modules) => {
                    for module in modules {
                        println!("{module}");
                    }
                    Ok(ExitCode::SUCCESS)
                }
                Err(refusal) => {
                    let head = refusal.to_string();
                    let at = checked
                        .program
                        .locate(refusal.top_level, refusal.span, &head);
                    Err(CliError::Usage(at.to_string()))
                }
            }
        }

        Cmd::Seam { cmd } => seam::run(cmd).map_err(CliError::Fmt),

        Cmd::Check { hook: true, .. } => {
            census::reuse_hook();
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Check {
            file: Some(file),
            reuse: true,
            ..
        } => {
            for line in census::word_copy_lines(&file) {
                println!("{line}");
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Check {
            file,
            format,
            fix,
            only,
            no_cache,
            ..
        } => check(
            &file.expect("clap requires a file unless --hook"),
            format,
            fix,
            &only,
            no_cache,
        ),

        Cmd::Query { query, paths, json } => query::run(&query, &paths, json),

        Cmd::Migrate { files } => {
            blue_lang_runtime::sys::set_program_args(files);
            let (path, _, text) = program("migrate.b");
            pipeline::run_in_surface(
                uses::Entry {
                    path: Some(Path::new(&path)),
                    text: &text?,
                },
                blue_lang_runtime::inputs::Inputs::new(),
                &uses::NoLoader,
                None,
            )?;
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Naturalize { target, dir } => {
            let args = vec![target, dir.display().to_string()];
            embedded("naturalize.b", args).map(|_| ExitCode::SUCCESS)
        }

        Cmd::Doc {
            name,
            file,
            json,
            rows,
            derived,
        } => {
            if rows {
                println!("{}", doc::rows_json()?);
                return Ok(ExitCode::SUCCESS);
            }
            if derived {
                let (Some(name), Some(file)) = (name, file) else {
                    return Ok(ExitCode::FAILURE);
                };
                let text = read(&file)?;
                let bidama = uses::Loader::entry_package(
                    &blue_lang_pkg::load_path::LoadPath::for_entry(&file),
                    &file,
                );
                let mut engine = blue_lang_mondou::Engine::with_scopes(Box::new(
                    blue_lang_pkg::load_path::Environment::from_env(),
                ));
                let id = file.display().to_string();
                engine.set_document(&id, Some(file.clone()), &text);
                return Ok(match engine.doc_view_in(&id, bidama.as_deref(), &name) {
                    Some(v) => {
                        println!("{}", doc::derived_json(&v)?);
                        ExitCode::SUCCESS
                    }
                    None => ExitCode::FAILURE,
                });
            }
            let mut args: Vec<String> = name.into_iter().collect();
            if let Some(f) = file {
                args.push("--file".into());
                args.push(f.display().to_string());
            }
            if json {
                args.push("--json".into());
            }
            embedded("doc.b", args)
        }

        Cmd::Verbs { args } => embedded("verbs.b", args),
        Cmd::Bounds { args } => embedded("bounds.b", args),
        Cmd::Status { args } => embedded("status.b", args),

        Cmd::Cost { file } => {
            let src = std::fs::read_to_string(&file)
                .map_err(|e| CliError::Pkg(format!("{}: {e}", file.display())))?;
            print!("{}", cost::report(&file, &src)?);
            Ok(ExitCode::SUCCESS)
        }

        Cmd::ExplainName { name, at } => {
            let (path, line) = at
                .rsplit_once(':')
                .and_then(|(p, l)| l.parse::<usize>().ok().map(|l| (PathBuf::from(p), l)))
                .ok_or_else(|| CliError::Pkg(format!("expected FILE:LINE, got `{at}`")))?;
            let src = read(&path)?;
            let checked = pipeline::check_entry(
                uses::Entry {
                    path: Some(&path),
                    text: &src,
                },
                &blue_lang_pkg::load_path::LoadPath::for_entry(&path),
                None,
                pipeline::Checking::WithTests,
            )?;
            let program = &checked.program;
            let entry = |i: usize| program.owner_of(i) == Some(uses::ResolvedProgram::ENTRY);
            let form = (0..program.forms().len())
                .filter(|i| entry(*i))
                .filter(|i| {
                    blue_lang_syntax::Span::line_col(&src, program.forms()[*i].span.start).0 <= line
                })
                .last()
                .ok_or_else(|| {
                    CliError::Pkg(format!("no top-level form at or before line {line}"))
                })?;
            let own = pipeline::namespace_of(program, form);
            println!("`{name}` at {}:{line}, in {own}:", path.display());
            println!("  local     a parameter or local of that name in scope at the line wins over everything below");
            let mut won = false;
            for (tier, nss) in checked.names.tiers_of(&name, &own, form) {
                let word = format!("{tier:?}").to_lowercase();
                let held = if nss.is_empty() {
                    "-".to_string()
                } else {
                    nss.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let verdict = match (nss.len(), won) {
                    (0, _) => "",
                    (1, false) => "  <- wins",
                    (_, false) => "  <- ambiguous (B0009)",
                    (_, true) => "  (shadowed)",
                };
                if !nss.is_empty() {
                    won = true;
                }
                println!("  {word:<9} {held}{verdict}");
            }
            if !won {
                println!("  unbound (B0001, or B0012 when a used bidama defines it)");
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Census {
            root,
            findings,
            reuse: true,
            baseline,
            record,
            receipt,
            json,
            facts,
        } => {
            let scan = census::reuse_scan(&root);
            if facts {
                for f in &scan.facts {
                    println!("{}", f.to_json());
                }
                return Ok(ExitCode::SUCCESS);
            }
            let path = baseline.unwrap_or_else(|| root.join("reuse.baseline"));
            let mut args = vec![
                "--report".to_string(),
                scan.to_json().to_string(),
                root.display().to_string(),
                path.display().to_string(),
            ];
            for (on, flag) in [
                (record, "--record"),
                (json, "--json"),
                (findings, "--findings"),
            ] {
                if on {
                    args.push(flag.to_string());
                }
            }
            if let Some(why) = receipt {
                args.push("--receipt".to_string());
                args.push(why);
            }
            embedded("reuse.b", args)
        }

        Cmd::Census { root, findings, .. } => {
            let c = census::take(&root).map_err(CliError::Pkg)?;
            println!("{} file(s)", c.files);
            for r in blue_lang_check::RULES
                .iter()
                .filter(|r| r.ratchet.is_some())
            {
                let measured = c
                    .findings
                    .get(&r.code)
                    .map_or(0, std::collections::BTreeSet::len);
                println!(
                    "{} {:<24} measured {measured:>5}  ratchet {:>5}",
                    r.code,
                    r.slug,
                    r.ratchet.unwrap_or(0)
                );
                if findings {
                    for f in c.findings.get(&r.code).into_iter().flatten() {
                        println!("    {}", f.lines().next().unwrap_or(""));
                    }
                }
            }
            for o in blue_lang_check::obligations::OBLIGATIONS {
                let blue_lang_check::obligations::Refusal::Code(code) = o.refusal else {
                    continue;
                };
                let measured = c
                    .waived
                    .get(&code)
                    .map_or(0, std::collections::BTreeSet::len);
                println!(
                    "{code} {:<24} waived   {measured:>5}  held    {:>5}",
                    o.id, o.held
                );
                if findings {
                    for f in c.waived.get(&code).into_iter().flatten() {
                        println!("    {f}");
                    }
                }
            }
            let unheld = c.held_mismatches();
            for (id, code, measured, held) in &unheld {
                eprintln!(
                    "blue census: {id} ({code}) carries {measured} waiver(s), its row holds {held}: a new waiver is new debt and a removed one is paid debt; edit `held` in blue_lang_check::obligations to {measured} if the change is the intended one"
                );
            }
            let bad = c.mismatches();
            for (code, measured, ratchet) in &bad {
                eprintln!(
                    "blue census: {code} measured {measured}, ratchet {ratchet}: edit the row's ratchet to {measured} if the change is the intended one"
                );
            }
            let (n, held) = (c.undeclared.len(), census::UNDECLARED);
            println!("D3    undeclared-host-script   measured {n:>5}  ratchet {held:>5}");
            for (file, reach) in c.undeclared.iter().filter(|_| findings) {
                println!("    {file}: {}", reach.join(", "));
            }
            let mut loose = n != held;
            if loose {
                eprintln!("blue census: {n} undeclared script(s) reach the host, census::UNDECLARED is {held}: declare each: `#!/usr/bin/env -S blue --allow CAP`");
            }
            let (n, held) = (c.over_reach.len(), census::OVER_REACH);
            println!("D1    script-past-line-one     measured {n:>5}  ratchet {held:>5}");
            for (file, past) in c.over_reach.iter().filter(|_| findings) {
                println!("    {file}: {}", past.join(", "));
            }
            if n != held {
                loose = true;
                eprintln!("blue census: {n} script(s) reach past their line 1 or cannot be read, census::OVER_REACH is {held}: add each capability to line 1 as `--allow CAP`, one per capability");
            }
            let undocumented = c.package_mismatches(census::DOCUMENTED);
            for (code, package, n) in &undocumented {
                eprintln!(
                    "blue census: {package} is documented and holds {n} {code} finding(s); its ratchet is 0 (census::DOCUMENTED)"
                );
            }
            Ok(exit(
                bad.is_empty() && undocumented.is_empty() && unheld.is_empty() && !loose,
            ))
        }

        Cmd::Explain {
            code,
            list,
            memory,
            hints,
        } => {
            if let Some(file) = memory {
                let mut args = vec![file.display().to_string()];
                if hints {
                    args.push("--hints".to_owned());
                }
                return embedded("memory.b", args);
            }
            if list {
                for r in blue_lang_check::RULES {
                    println!(
                        "{} {:<8} {:<22} {}",
                        r.code,
                        r.severity.label(),
                        r.slug,
                        r.law
                    );
                }
                return Ok(ExitCode::SUCCESS);
            }
            let code = code.unwrap_or_default();
            let c = blue_lang_check::Code::parse(&code).ok_or(CliError::UnknownCode(code))?;
            print!("{}", blue_lang_check::Explain(c.rule()));
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Test {
            file,
            stage: Some(stage),
            kind,
            ..
        } => stage::run(&file, &stage, kind.as_deref()),
        Cmd::Test {
            file,
            filter,
            coverage,
            json,
            no_memo,
            no_cache,
            allow,
            facts,
            proofs,
            junit,
            shard,
            rerun,
            ..
        } => {
            let shard = shard.as_deref().map(observe::shard_of).transpose()?;
            let facts = facts::path(facts);
            let cache = test_cache::TestCache::open(no_cache, coverage || facts.is_some())
                .map_err(CliError::Usage)?;
            if file.is_file() {
                inputs::hold(&file, inputs::Word::Check)?;
            }
            let asked = if allow.is_empty() {
                None
            } else {
                Some(blue_lang_runtime::Hold::from(
                    blue_lang_runtime::session::frame_granting(
                        &repl::granted(&allow).map_err(CliError::Fmt)?,
                    ),
                ))
            };
            observe::test(
                &file,
                &observe::Watch {
                    filter: filter.as_deref(),
                    coverage,
                    json,
                    memo: memo::mode(no_memo, &cfg),
                    cache: cache.as_ref(),
                    proofs: proofs.as_deref(),
                    junit: junit.as_deref(),
                    shard,
                    rerun,
                },
                receipt::hold_for(asked, facts.as_deref()),
                facts.as_deref(),
            )
        }
        Cmd::Profile {
            file,
            top,
            json,
            no_memo,
            args,
        } => observe::profile(&file, top, json, memo::mode(no_memo, &cfg), args, &cfg),
        Cmd::Trace {
            def,
            file,
            limit,
            args,
        } => observe::trace(&def, &file, limit, args, &cfg),

        Cmd::Deps { file } => {
            let mut manifest = blue_lang_pkg::read_bluefile(&read(&file)?)
                .map_err(|e| CliError::Pkg(e.to_string()))?;
            if let Some(needs) = blue_lang_pkg::lock::locked_needs(&dir_of(&file)) {
                manifest.manifest.needs = needs;
            }
            println!("{} {}", manifest.name, manifest.version);
            if manifest.manifest.needs.is_empty() {
                println!("  (no dependencies)");
                return Ok(ExitCode::SUCCESS);
            }
            for (dep, range) in &manifest.manifest.needs {
                println!("  needs {dep} {range}");
            }

            // Resolve against the distribution on BLUE_PATH, if there is one.
            //
            // There is still no registry CLIENT — nothing fetches — but
            // `GitRegistry` reads a checkout that is already on disk, and that
            // is a real registry for resolution purposes. Printing "none is
            // configured" while a scannable distribution sat on BLUE_PATH was
            // the CLI declining to use the thing it had.
            let Some(registry) = scan_registry()? else {
                println!("\nno distribution on BLUE_PATH; nothing to resolve against");
                return Ok(ExitCode::SUCCESS);
            };
            // The configured bound, not the constructor's default. This is the
            // only production caller of the solver, so it is the only place
            // `solver_max_steps` can be read — and if it is not read here the
            // knob is decoration.
            let mut solver =
                blue_lang_pkg::Solver::new(&registry).with_max_steps(cfg.solver_max_steps);
            let resolution = solver
                .solve(&manifest.manifest)
                .map_err(|e| CliError::Pkg(e.to_string()))?;
            println!("\nresolved against {} package(s):", registry.len());
            for (name, version) in &resolution.picks {
                println!("  {name} {version}");
            }
            println!(
                "  ({} step(s), {} skipped by learning)",
                solver.steps_taken(),
                solver.skipped_by_learning()
            );
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Posture { file } => {
            let manifest = blue_lang_pkg::read_bluefile(&read(&file)?)
                .map_err(|e| CliError::Pkg(e.to_string()))?;
            let floor = &manifest.floor;
            println!("{} {}", manifest.name, manifest.version);
            println!("  when:  {:?}", floor.when);
            println!("  where: {:?}", floor.place);
            println!("  reach: {}", describe_reach(&floor.reach));

            // What the declaration actually BUYS, from the same derivation
            // `blue morph` prints. A coordinate is not self-explanatory —
            // `when: Preceding` says nothing to a reader about what they just
            // gave up, and the whole point of the morphology is that the answer
            // is computed rather than remembered.
            let grants = blue_lang_bidama::qualities_at(floor);
            let lost = blue_lang_bidama::forfeits_at(floor);
            let names = |qs: &std::collections::BTreeSet<blue_lang_bidama::Quality>| {
                qs.iter().map(|q| q.label()).collect::<Vec<_>>().join(", ")
            };
            println!("\n  grants:   {}", names(&grants));
            println!("  forfeits: {}", names(&lost));
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Bluefile {
            json,
            confirm: _,
            files,
        } => {
            if json {
                let [file] = files.as_slice() else {
                    return Err(CliError::JsonTakesOne { got: files.len() });
                };
                let manifest = blue_lang_pkg::lock::manifest_at(&dir_of(file))?;
                print!("{}", blue_lang_pkg::lock::render(&manifest)?);
                return Ok(ExitCode::SUCCESS);
            }
            // `--confirm`, the group's only other member. Every file is
            // checked and reported before the exit code is decided, so one
            // stale package does not hide the next.
            let mut all_fresh = true;
            for file in &files {
                let verdict = blue_lang_pkg::lock::confirm_dir(&dir_of(file))?;
                println!(
                    "{}",
                    serde_json::to_string(&Confirmation {
                        bluefile: file.display().to_string(),
                        verdict: &verdict,
                    })?
                );
                if let Freshness::Stale { reason } = &verdict {
                    let dir = file.parent().filter(|p| !p.as_os_str().is_empty());
                    eprintln!(
                        "blue: {}: {reason}; run `blue lock {}`",
                        file.display(),
                        dir.unwrap_or(Path::new(".")).display()
                    );
                    all_fresh = false;
                }
            }
            Ok(exit(all_fresh))
        }

        Cmd::Lock { dirs, keep } => {
            let dirs = if dirs.is_empty() {
                vec![PathBuf::from(".")]
            } else {
                dirs
            };
            // Every lock is computed before any is written: a source that fails
            // to pin must not leave half a directory tree relocked.
            let mut locks = Vec::with_capacity(dirs.len());
            for dir in &dirs {
                let (lock, notes) = blue_lang_pkg::lock::lock_dir_with(
                    dir,
                    &prefetch::NixPrefetch,
                    Some(&registry::CurlFlakeHub::from_env()),
                    keep,
                )?;
                for note in notes {
                    eprintln!("➖ {}: {note}", dir.display());
                }
                locks.push((dir.join(LOCK_FILE), lock));
            }
            for (path, lock) in &locks {
                std::fs::write(path, blue_lang_pkg::lock::render(lock)?).map_err(|source| {
                    CliError::Write {
                        path: path.display().to_string(),
                        source,
                    }
                })?;
                println!(
                    "{}: {} source(s) pinned",
                    path.display(),
                    lock.sources.len()
                );
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Shift {
            file,
            json,
            defaults,
        } => {
            if defaults {
                let atoms = defaults::of(&file, &read(&file)?)?;
                if json {
                    println!("{}", defaults::json(&atoms));
                } else {
                    defaults::print(&atoms);
                }
                return Ok(ExitCode::SUCCESS);
            }
            let reading = blue_lang_lsp::shift_of(&read(&file)?);
            if json {
                let holding: Vec<serde_json::Value> = reading
                    .holding_back()
                    .iter()
                    .map(|f| {
                        serde_json::json!({
                            "kind": f.kind.label(),
                            "subject": f.subject,
                            "line": f.range.start.line + 1,
                            "detail": f.detail,
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    serde_json::json!({
                        "rung": reading.rung.map(blue_lang_lsp::Rung::label),
                        "typed": reading.typed_declarations,
                        "total": reading.total_declarations,
                        "analysed_nodes": reading.analysed_nodes,
                        "holding_back": holding,
                    })
                );
                return Ok(ExitCode::SUCCESS);
            }
            println!("{}", reading.summary());
            if let Some(rung) = reading.rung {
                println!("{}", rung.meaning());
            }
            if reading.factors.is_empty() {
                return Ok(ExitCode::SUCCESS);
            }
            println!();
            for f in &reading.factors {
                // The arrow says which direction each factor pushes, so a
                // reader can tell "this shifted me" from "this is holding me".
                let arrow = if f.kind.shifts_forward() { "→" } else { "·" };
                println!("  {arrow} {:<24} {}", f.kind.label(), f.detail);
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Image { cmd } => Ok(deploy::image(cmd)?),
        Cmd::Workload { cmd } => Ok(deploy::workload(cmd)?),
        Cmd::Registry { cmd } => Ok(registry::run(cmd)?),
        Cmd::Diff(args) => Ok(deploy::diff(args)),
        Cmd::Reference => {
            println!("{}", serde_json::to_string_pretty(&reference::reference())?);
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Morph => {
            use blue_lang_bidama::{
                enforcement, exclusive_pairs, minimal_exclusive_groups, qualities_at, shapes,
                Quality,
            };

            println!("QUALITIES — where each is enforced\n");
            for q in Quality::ALL {
                let (layer, why) = enforcement(q);
                let mark = if layer.is_enforced() { "✓" } else { "·" };
                println!("  {mark} {:<30} {}", q.label(), layer.label());
                println!("      {why}");
            }

            println!("\nMUTUALLY EXCLUSIVE — derived by enumerating the lattice\n");
            for (a, b) in exclusive_pairs() {
                println!(
                    "  {:<30} ⊥ {:<30} (both on the {:?} axis)",
                    a.label(),
                    b.label(),
                    a.axis()
                );
            }
            println!(
                "\n  Every exclusive pair shares an axis. Two qualities on DIFFERENT\n                   coordinates always have a posture granting both — which is what a\n                   per-package posture buys over one global choice."
            );

            // Past two. A trilemma contains no exclusive pair — every pair has
            // a witness and only the whole set does not — so the section above
            // reports it as nothing at all, which looks like a checked absence.
            let groups: Vec<Vec<Quality>> = minimal_exclusive_groups()
                .into_iter()
                .filter(|g| g.len() > 2)
                .collect();
            if !groups.is_empty() {
                println!("\nPICK ANY TWO — minimal exclusive groups past a pair\n");
                for g in &groups {
                    let names: Vec<&str> = g.iter().map(|q| q.label()).collect();
                    println!(
                        "  {}  (all on the {:?} axis)",
                        names.join("  +  "),
                        g[0].axis()
                    );
                }
                println!(
                    "\n  No pair inside a group is exclusive — only the whole group is.\n  \
                     Dropping any one member names a posture that grants the rest."
                );
            }

            println!("\nSHAPES — a language is a point; blue is the space\n");
            for s in shapes() {
                let q = qualities_at(&s.posture);
                println!("  {:<22} {}", s.name, s.because);
                let names: Vec<&str> = q.iter().map(|x| x.label()).collect();
                println!("      grants: {}", names.join(", "));
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Banner => {
            // The version comes from the crate, never a literal — mado shipped a
            // 0.1.0 wordmark against a 0.1.98 binary from exactly that mistake.
            for line in blue_lang_art::wordmark(env!("CARGO_PKG_VERSION")) {
                println!("{}", line.render());
            }
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Config(cmd) => {
            cmd.run::<BlueConfig>(config::TIER_ENV)?;
            Ok(ExitCode::SUCCESS)
        }

        Cmd::New {
            name,
            bidama,
            script,
            kernel,
        } => {
            let shape = match (bidama, script, kernel) {
                (true, _, _) => scaffold::Shape::Bidama,
                (_, true, _) => scaffold::Shape::Script,
                (_, _, true) => scaffold::Shape::Kernel,
                _ => scaffold::Shape::Program,
            };
            println!("{}", scaffold::new(&name, shape).map_err(CliError::Pkg)?);
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Watch { targets, args } => {
            let (verb, paths) = watch::parse(&targets).map_err(CliError::Pkg)?;
            watch::watch(verb, &paths, &args).map_err(CliError::Pkg)
        }

        Cmd::Serve(session) => repl::serve(&session).map_err(CliError::Pkg),
        Cmd::Repl(session) => repl::repl(&session).map_err(CliError::Pkg),
        Cmd::Eval { target, session } => repl::eval(&target, &session).map_err(CliError::Pkg),
        Cmd::Bundle {
            file,
            output,
            sources: true,
            ..
        } => {
            let src = read(&file)?;
            let loader = blue_lang_pkg::load_path::LoadPath::for_entry(&file);
            let bundle = blue_lang_runtime::bundle::bundle_of(
                uses::Entry {
                    path: Some(&file),
                    text: &src,
                },
                &loader,
            )?;
            std::fs::write(&output, bundle.to_json()).map_err(|source| CliError::Write {
                path: output.display().to_string(),
                source,
            })?;
            println!(
                "{}: {} and {} bidamas",
                output.display(),
                file.display(),
                bundle.packages.len()
            );
            Ok(ExitCode::SUCCESS)
        }

        Cmd::Bundle {
            file,
            output,
            runner,
            ..
        } => {
            let surface = resolve_surface().map_err(CliError::Pkg)?;
            let payload = blue_lang_pkg::appliance::bundle(&file, surface.as_ref())
                .map_err(|e| CliError::Pkg(e.to_string()))?;
            let bytes = match &runner {
                Some(r) => blue_lang_pkg::appliance::appended(read_bytes(r)?, &payload)?,
                None => blue_lang_pkg::appliance::seal(&payload)?,
            };
            let written = |source| CliError::Write {
                path: output.display().to_string(),
                source,
            };
            std::fs::write(&output, &bytes).map_err(written)?;
            #[cfg(unix)]
            if runner.is_some() {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&output, std::fs::Permissions::from_mode(0o755))
                    .map_err(written)?;
            }
            let held = match payload.policy.as_ref().map(|p| &p.ceiling) {
                None => "pure".to_string(),
                Some(None) => "every capability".to_string(),
                Some(Some(c)) => format!("[{}]", c.join(", ")),
            };
            println!(
                "{}: {} ({} forms, held to {held})",
                output.display(),
                payload.name,
                payload.forms.len()
            );
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Debug => debug::serve(&cfg),
        Cmd::Lsp => {
            let stdout = std::io::stdout();
            blue_lang_lsp::Server::with_scopes(Box::new(
                blue_lang_pkg::load_path::Environment::from_env(),
            ))
            .with_memory_hints(Box::new(memory_hints))
            .serve(std::io::BufReader::new(std::io::stdin()), stdout.lock())
            .map_err(|source| CliError::Write {
                path: "<stdio>".to_string(),
                source,
            })?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// The static memory hints of a document for `blue lsp`: its text written to a
/// file of its own, then `blue explain --memory FILE --hints` from this same
/// binary, each hint's 1-based line and column made a 0-based position. A
/// document that does not lower gives none.
fn memory_hints(text: &str) -> Vec<blue_lang_lsp::live::Hint> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    let dir = std::env::temp_dir().join(format!("blue-lsp-memory-{}", std::process::id()));
    let path = dir.join("document.b");
    if std::fs::create_dir_all(&dir).is_err() || std::fs::write(&path, text).is_err() {
        return Vec::new();
    }
    let Ok(out) = std::process::Command::new(exe)
        .arg("explain")
        .arg("--memory")
        .arg(&path)
        .arg("--hints")
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|h| {
            let at = |k: &str| h[k].as_u64().and_then(|n| u32::try_from(n).ok());
            Some(blue_lang_lsp::live::Hint {
                position: blue_lang_lsp::analysis::Position {
                    line: at("line")?.checked_sub(1)?,
                    character: at("column")?.checked_sub(1)?,
                },
                label: h["label"].as_str()?.to_owned(),
            })
        })
        .collect()
}

/// `blue check`: the pipeline's check stage over the file and its imports.
fn check(
    file: &Path,
    format: Format,
    fix: bool,
    only: &[String],
    no_cache: bool,
) -> Result<ExitCode, CliError> {
    use blue_lang_runtime::check_cache;
    use pipeline::{check_entry_cached, render, syntax_diagnostic, Checking};
    let cache = check_cache::installed().filter(|_| !no_cache);
    let check_entry = |entry: uses::Entry<'_>,
                       loader: &dyn uses::Loader,
                       surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
                       checking: Checking| {
        check_entry_cached(entry, loader, surface, checking, cache.as_ref())
    };
    let only: Vec<blue_lang_check::Code> = only
        .iter()
        .map(|o| {
            blue_lang_check::Code::ALL
                .iter()
                .copied()
                .find(|c| c.as_str() == o)
                .ok_or_else(|| CliError::Pkg(format!("--only {o}: no rule has that code")))
        })
        .collect::<Result<_, _>>()?;
    // A file that does not parse has no tree to check, and the compile door
    // below would refuse it with the formatter's message. Report it here as
    // B0006 instead, so a syntax error arrives in the same shape — code,
    // line:col, JSON — as every other finding.
    let raw = read(file)?;
    if let Some(d) = syntax_diagnostic(&raw) {
        match format {
            Format::Json => print!("{}", diagnostics::syntax_json(file, &raw, &d)?),
            Format::Text => {
                let (line, col) = blue_lang_syntax::Span::line_col(&raw, d.span.start);
                eprintln!(
                    "{} {d}",
                    Located {
                        file: file.display().to_string(),
                        line,
                        col,
                    }
                );
            }
        }
        return Ok(ExitCode::FAILURE);
    }
    let loader = blue_lang_pkg::load_path::LoadPath::for_entry(file);
    let mut src = if fix && only.is_empty() {
        blue_lang_pkg::canonical::read_layout(file)?
    } else {
        std::fs::read_to_string(file).map_err(|source| CliError::Read {
            path: file.display().to_string(),
            source,
        })?
    };
    fn entry<'a>(file: &'a Path, text: &'a str) -> uses::Entry<'a> {
        uses::Entry {
            path: Some(file),
            text,
        }
    }
    // The project's own rules, written in blue and named by the Bluefiles
    // above the file (`blue_lang_pkg::project_rules`).
    let rules =
        blue_lang_pkg::project_rules::discover(file).map_err(|e| CliError::Pkg(e.to_string()))?;
    let project_pass = |checked: &pipeline::Checked| {
        let form = |i: usize| checked.form_identity(i);
        let rule_cache = cache
            .as_ref()
            .map(|cache| blue_lang_pkg::project_rules::RuleCache { cache, form: &form });
        blue_lang_pkg::project_rules::check_cached(
            &checked.program,
            &checked.call_explicit_forms(),
            &rules,
            &loader,
            blue_lang_runtime::project_rules::RULE_STEPS,
            rule_cache.as_ref(),
        )
    };
    let mut checked = check_entry(entry(file, &src), &loader, None, Checking::WithTests)?;
    let mut project = project_pass(&checked);
    // A fix can expose the next one (a moved name's fix leaves the old
    // package's `use` unreached), so fix until nothing applies, bounded.
    for _ in 0..if fix { 4 } else { 0 } {
        let (fixed, applied) = diagnostics::apply_machine_fixes(
            &checked.program,
            &checked.outcome,
            &project,
            &src,
            &only,
        );
        if applied == 0 {
            break;
        }
        {
            std::fs::write(file, &fixed).map_err(|source| CliError::Write {
                path: file.display().to_string(),
                source,
            })?;
            eprintln!("blue: applied {applied} fix(es) to {}", file.display());
            // Re-format (`--fix` is an explicit write) and
            // re-check what is now on disk.
            src = if only.is_empty() {
                blue_lang_pkg::canonical::read_layout(file)?
            } else {
                fixed
            };
            checked = check_entry(entry(file, &src), &loader, None, Checking::WithTests)?;
            project = project_pass(&checked);
        }
    }
    if fix
        && (only.is_empty()
            || only.iter().any(|c| {
                matches!(
                    c,
                    blue_lang_check::Code::B0019 | blue_lang_check::Code::B0074
                )
            }))
        && uses::Loader::entry_package(&loader, file).is_some()
    {
        let dir = manifest_dir_of(file);
        let disagrees = checked.outcome.diagnostics.iter().any(|d| {
            matches!(
                d.code,
                blue_lang_check::Code::B0019 | blue_lang_check::Code::B0074
            )
        });
        let stale = matches!(
            blue_lang_pkg::lock::confirm_dir(&dir)?,
            Freshness::Stale { reason } if reason != blue_lang_pkg::lock::Staleness::Missing
        );
        if disagrees || stale {
            let bluefile = dir.join(blue_lang_pkg::MANIFEST_FILE);
            let (removed, renamed) = match blue_lang_pkg::needs::prune(&dir, &loader)
                .map_err(CliError::Pkg)?
            {
                Some(p) => {
                    std::fs::write(&bluefile, &p.bluefile).map_err(|source| CliError::Write {
                        path: bluefile.display().to_string(),
                        source,
                    })?;
                    (p.removed, p.renamed)
                }
                None => (Vec::new(), Vec::new()),
            };
            let lock = blue_lang_pkg::lock::lock_dir(&dir, &prefetch::NixPrefetch)?;
            let lock_path = dir.join(LOCK_FILE);
            std::fs::write(&lock_path, blue_lang_pkg::lock::render(&lock)?).map_err(|source| {
                CliError::Write {
                    path: lock_path.display().to_string(),
                    source,
                }
            })?;
            eprintln!(
                "blue: {}: unused needs rows removed {removed:?}, moved rows rewritten {renamed:?}; relocked {} (needs {:?})",
                bluefile.display(),
                lock_path.display(),
                lock.manifest.needs.keys().collect::<Vec<_>>()
            );
            checked = check_entry(entry(file, &src), &loader, None, Checking::WithTests)?;
            project = project_pass(&checked);
        }
    }
    if fix && only.is_empty() {
        let formatted = blue_lang_pkg::canonical::format_resolved(file, &src);
        if let Err(e @ blue_lang_fmt::FormatError::ChangedMeaning { .. }) = &formatted {
            blue_lang_pkg::canonical::kept_as_written(file, e);
        }
        if let Ok(canonical) = formatted {
            if canonical.trim_end() != src.trim_end() {
                std::fs::write(file, &canonical).map_err(|source| CliError::Write {
                    path: file.display().to_string(),
                    source,
                })?;
                eprintln!("blue: formatted {}", file.display());
                src = canonical;
                checked = check_entry(entry(file, &src), &loader, None, Checking::WithTests)?;
                project = project_pass(&checked);
            }
        }
    }
    let mut with_form = checked.outcome.clone();
    let entry_form = (0..checked.program.forms().len())
        .find(|i| checked.program.owner_of(*i) == Some(uses::ResolvedProgram::ENTRY))
        .unwrap_or(0);
    with_form.diagnostics.extend(
        pipeline::form_diagnostics(&src)
            .into_iter()
            .map(|d| d.at_top_level(entry_form)),
    );
    if matches!(format, Format::Json) {
        if let Ok(rewritten) = blue_lang_pkg::canonical::format_resolved(file, &src) {
            let owner =
                |i: usize| checked.program.owner_of(i) == Some(uses::ResolvedProgram::ENTRY);
            blue_lang_check::fixes::complete_with_rewrite(
                &mut with_form.diagnostics,
                &owner,
                &src,
                &rewritten,
            );
        }
    }
    let outcome = &with_form;
    match format {
        Format::Json => {
            print!("{}", diagnostics::json_lines(&checked.program, outcome)?);
            print!(
                "{}",
                diagnostics::overrides_json(&checked, &checked.resolve())?
            );
            print!(
                "{}",
                diagnostics::project_json_lines(&checked.program, &project)?
            );
        }
        Format::Text => {
            // Report the analysis performed, not just pass/fail. §0's rule is
            // that an invisible cost is the one unacceptable outcome, and the
            // cost of typing is analysis — so it is printed.
            println!("typed declarations: {}", outcome.stats.typed_decls);
            println!("nodes analysed:     {}", outcome.stats.visited);
            println!("seams:              {}", outcome.seams.len());
            println!("names resolved:     {}", outcome.stats.names_resolved);
            println!(
                "waived:             {}",
                outcome.waived.len() + project.waived.len()
            );
            if !rules.is_empty() {
                println!("project rules:      {}", rules.len());
            }
            // `file:line:col`, the shape every editor and every `cc` already
            // knows how to jump to.
            for seam in &outcome.seams {
                let (line, col) = blue_lang_syntax::Span::line_col(&src, seam.span.start);
                println!(
                    "  {} seam at {} expects {:?}",
                    Located {
                        file: file.display().to_string(),
                        line,
                        col,
                    },
                    seam.at,
                    seam.expected
                );
            }
            for w in &outcome.waived {
                println!(
                    "  {}",
                    render(
                        &checked.program,
                        &blue_lang_check::Diagnostic::new(
                            w.diagnostic.code,
                            format!("waived: {} ({})", w.diagnostic.message, w.waiver.reason),
                            w.diagnostic.span,
                        )
                        .at_top_level(w.diagnostic.top_level)
                    )
                );
            }
            for w in &project.waived {
                let mut shown = w.finding.clone();
                shown.message = format!("waived: {} ({})", shown.message, w.waiver.reason);
                shown.help = None;
                println!(
                    "  {}",
                    diagnostics::render_finding(&checked.program, &shown)
                );
            }
            for d in outcome.diagnostics.iter().chain(&project.diagnostics) {
                eprintln!("{}", render(&checked.program, d));
            }
            for f in &project.findings {
                eprintln!("{}", diagnostics::render_finding(&checked.program, f));
            }
            for f in &project.failures {
                eprintln!("{}", diagnostics::render_failure(&checked.program, f));
            }
        }
    }
    let proof = if outcome.ok() {
        rigor::verdict(file, &src, &checked)
    } else {
        rigor::Verdict::default()
    };
    for line in &proof.lines {
        match format {
            Format::Json => println!("{}", serde_json::json!({ "proof": line })),
            Format::Text => println!("{line}"),
        }
    }
    for (def, text) in &proof.refused {
        match format {
            Format::Json => println!(
                "{}",
                serde_json::json!({ "proof_refused": def, "message": text })
            ),
            Format::Text => eprintln!("{text}"),
        }
    }
    if let Some(cache) = &cache {
        cache.flush();
    }
    Ok(exit(outcome.ok() && project.ok() && proof.ok()))
}

/// Bind `--input name=path` pairs against the program's own `definput`
/// declarations.
///
/// The declaration is the contract and the flag supplies the material. Both
/// halves are required, and each missing half is its own error: supplying bytes
/// for a name the program never declared is a different mistake from declaring
/// a name and forgetting the flag, and telling them apart is the difference
/// between a fixable message and a puzzle.
fn bind_inputs(
    src: &str,
    pairs: &[String],
    cfg: &BlueConfig,
) -> Result<blue_lang_runtime::Inputs, CliError> {
    let declared = blue_lang_runtime::inputs::declared_in(src, cfg.max_expr_depth)?;
    let mut inputs = blue_lang_runtime::Inputs::new();

    for pair in pairs {
        let (name, path) = pair.split_once('=').ok_or_else(|| {
            CliError::Pkg("--input expects NAME=PATH, e.g. --input schema=./schema.json".into())
        })?;
        let decl = declared.iter().find(|d| d.name == name).ok_or_else(|| {
            CliError::Pkg(
                "`".to_string()
                    + name
                    + "` was supplied but the program never declares it. Add                        definput(\"" + name + "\", \"b3:…\").",
            )
        })?;
        let bytes = std::fs::read(path).map_err(|source| CliError::Read {
            path: path.to_string(),
            source,
        })?;
        inputs
            .bind(decl, bytes)
            .map_err(|e| CliError::Pkg(e.to_string()))?;
    }

    // A declaration with no material is refused rather than left absent: the
    // macro would otherwise fail deep inside expansion with "no input named …",
    // which points at the macro instead of at the missing flag.
    if let Some(missing) = declared.iter().find(|d| inputs.get(&d.name).is_none()) {
        return Err(CliError::Pkg(
            "input `".to_string()
                + &missing.name
                + "` is declared but no bytes were supplied — pass --input "
                + &missing.name
                + "=<path>",
        ));
    }
    Ok(inputs)
}

fn describe_reach(r: &blue_lang_waku::Reach) -> String {
    match r {
        blue_lang_waku::Reach::Unrestricted => "unrestricted".to_string(),
        blue_lang_waku::Reach::Only(caps) => {
            // Capability LABELS, not the names they grant. A frame's `Reach` is
            // ten things at most; printing the ~66 identifiers behind them would
            // bury the one fact an operator is reading for — whether the frame
            // opens a host effect.
            let list = caps
                .iter()
                .map(|c| c.label())
                .collect::<Vec<_>>()
                .join(", ");
            let mut out = String::with_capacity(list.len() + 6);
            out.push_str("only ");
            out.push_str(&list);
            out
        }
    }
}

/// A value as the operator should read it.
///
/// A `Display` on `Value` would be tatara-lisp's call to make, not blue's, so
/// this is a small local projection rather than a `format!` of arbitrary
/// structure — it names each shape it prints.
struct Invocation<'a> {
    file: &'a Path,
    src: Option<String>,
    inputs: &'a [String],
    allow: &'a [String],
    receipts: Option<&'a Path>,
    receipt_steps: bool,
    no_memo: bool,
    executor: pipeline::Executor,
    args: Vec<String>,
    taping: record::Taping,
    watch: Option<Watch<'a>>,
}

type Watch<'a> = Box<
    dyn FnOnce(
            &pipeline::Watched<'_>,
        ) -> std::sync::Arc<dyn blue_lang_runtime::observe::CallObserver>
        + 'a,
>;

struct Invoked {
    hold: Option<blue_lang_runtime::Hold>,
    account: blue_lang_runtime::Account,
    src: String,
    ran: Result<pipeline::Run, pipeline::RunError>,
}

fn held(
    file: &Path,
    src: &str,
    allow: &[String],
) -> Result<Option<blue_lang_runtime::Hold>, CliError> {
    use blue_lang_runtime::{session::frame_granting, Grantor, Hold};
    use script::Declaration;
    let project = blue_lang_pkg::capabilities::hold_for(file).map_err(CliError::Pkg)?;
    let ambient = std::env::var_os("BLUE_SCRIPTS").is_some_and(|v| v == "ambient");
    let declaration = if ambient {
        Declaration::Plain
    } else {
        script::declaration(src)
    };
    if let Declaration::Unreadable(why) = &declaration {
        return Err(CliError::Fmt(format!("{}: line 1: {why}", file.display())));
    }
    let flag = if allow.is_empty() {
        None
    } else {
        Some(frame_granting(
            &repl::granted(allow).map_err(CliError::Fmt)?,
        ))
    };
    let line_one = match &declaration {
        Declaration::Allows(caps) => Some(frame_granting(caps)),
        _ => None,
    };
    let mut grantors = Vec::new();
    if let Some(frame) = &line_one {
        grantors.push((Grantor::Shebang, frame.clone()));
    }
    match flag {
        Some(frame) if line_one.as_ref() != Some(&frame) => grantors.push((Grantor::Flag, frame)),
        Some(_) => {}
        None if project.is_none() && declaration == Declaration::Undeclared => {
            grantors.push((Grantor::Undeclared, frame_granting(&[])));
        }
        None => {}
    }
    let Some((_, first)) = grantors.first() else {
        return Ok(project);
    };
    let asked = grantors
        .iter()
        .skip(1)
        .fold(first.clone(), |frame, (_, by)| frame.narrow(by));
    Ok(Some(match project {
        Some(p) => Hold {
            frame: asked.narrow(&p.frame),
            provisions: p.provisions,
            bounds: p.bounds,
            grantors: grantors.into_iter().chain(p.grantors).collect(),
        },
        None => Hold {
            grantors,
            ..Hold::from(asked)
        },
    }))
}

fn invoke(cfg: &BlueConfig, inv: Invocation<'_>) -> Result<Invoked, CliError> {
    inputs::hold(inv.file, inputs::Word::Generate)?;
    let mut account = receipt::account(inv.receipts.map(Path::to_path_buf));
    if inv.receipt_steps {
        account.steps = Some(std::sync::Arc::default());
    }
    let taped = !matches!(inv.taping, record::Taping::Off);
    match inv.taping {
        record::Taping::Off => {}
        record::Taping::Record => account.host_io.record(),
        record::Taping::Replay(tape) => account.host_io.replay(tape),
    }
    if taped {
        account.clock = Some(blue_lang_runtime::ClockKind::Virtual);
    }
    blue_lang_runtime::sys::set_program_args(inv.args);
    // The SURFACE the program is written in: BLUE_LANG wins, else the
    // host locale. An explicit choice must beat a detected one.
    let surface = resolve_surface().map_err(CliError::Pkg)?;
    // blue compiles only canonical source. The formatter speaks the
    // English surface, so a program that USES a `yakugo` surface's
    // words is compiled as written rather than translated by its
    // formatting. One that parses to the same tree either way is
    // English — the common case under a pt or de locale — and is held
    // to the rule like any other.
    let src = match (inv.src, &surface) {
        (Some(text), _) => text,
        (None, None) => {
            blue_lang_runtime::timings::stage(blue_lang_runtime::timings::Stage::Read, || {
                read_run(inv.file)
            })?
        }
        (None, Some(pack)) => {
            let text = read(inv.file)?;
            let english = blue_lang_syntax::parse_program(&text).ok();
            let spoken = blue_lang_syntax::parse_program_in(&text, pack).ok();
            if english.is_some() && english == spoken {
                blue_lang_pkg::canonical::admit(inv.file, text)?
            } else {
                text
            }
        }
    };
    let hold = receipt::hold_for(held(inv.file, &src, inv.allow)?, inv.receipts);
    // Always bind, even with no `--input` flags: a program that
    // DECLARES an input and gets no material must hear "you forgot the
    // flag", not the macro-level "no input named …" from deep inside
    // expansion. Short-circuiting on an empty flag list is what made it
    // report the wrong one.
    // Imports resolve through BLUE_PATH.
    //
    // The CLI is the one place a *user's* environment can supply the
    // loader, and without this wire `use("kazu")` fails from the
    // command line no matter what nix built — the derivations, the
    // BLUE_PATH root and the resolver would all be correct and none of
    // them reachable from `blue run`.
    //
    // Reading the environment rather than taking a flag because that is
    // what makes the nix wrapper work: `mkBlueWithBidamas` suffixes
    // BLUE_PATH, so a wrapped `blue` resolves the distribution with no
    // argument, and an unwrapped one still honours a checkout. After
    // BLUE_PATH come the project around the file and the distribution
    // compiled in (`LoadPath::for_entry` states the order).
    let loader = blue_lang_pkg::load_path::LoadPath::for_entry(inv.file);
    // The entry file travels WITH its source. Without the path, every
    // type error in the file the user named would report against
    // `<anonymous>` while an imported package's reported its real path
    // — the entry file being the one file the CLI always knows.
    let entry = uses::Entry {
        path: Some(inv.file),
        text: &src,
    };
    let inputs = bind_inputs(&src, inv.inputs, cfg)?;
    let memo = if inv.receipt_steps || taped || inv.executor == pipeline::Executor::Vm {
        memo::Mode::Off
    } else {
        memo::unless_bounded(
            memo::mode(inv.no_memo, cfg),
            hold.as_ref().and_then(|h| h.bounds),
        )
    };
    let executor = door::settle(
        inv.executor,
        &door::Held {
            memo: memo != memo::Mode::Off,
            steps: inv.receipt_steps,
            taped,
            watched: inv.watch.is_some(),
        },
        &account,
    );
    let native = inv.watch.is_none() && native::mode() == native::Mode::On;
    let ran = match (memo, inv.watch) {
        (memo::Mode::Off, Some(watch)) => pipeline::run_observed_accounted(
            entry,
            inputs,
            &loader,
            surface.as_ref(),
            hold.as_ref(),
            &account,
            watch,
        )
        .and_then(|o| o.outcome),
        (memo::Mode::Off, None) if !native => {
            let plain = executor == pipeline::Executor::Auto
                && !inv.receipt_steps
                && !taped
                && hold.as_ref().and_then(|h| h.bounds).is_none();
            let memo_plans = plain && memo::planning(inv.no_memo, cfg);
            let native_plans = plain && native::mode() == native::Mode::Auto;
            let slow = memo_plans && blue_lang_mondou::store::marked_slow(entry.text.as_bytes());
            let planner = |w: &pipeline::Watched<'_>, r: &[(usize, String)]| {
                native::planned(w, r, memo_plans, native_plans, slow, entry.text.as_bytes())
            };
            pipeline::run_framed_planned(
                entry,
                inputs,
                &loader,
                surface.as_ref(),
                hold.as_ref(),
                &account,
                executor,
                (memo_plans || native_plans).then_some(&planner as pipeline::MemoPlanner<'_>),
            )
        }
        (mode, _) => {
            let mut held = None;
            let observed = pipeline::run_observed_accounted(
                entry,
                inputs,
                &loader,
                surface.as_ref(),
                hold.as_ref(),
                &account,
                |w| {
                    let tier: Option<std::sync::Arc<dyn blue_lang_runtime::observe::CallObserver>> =
                        native.then(|| {
                            native::Tier::over(
                                w,
                                native::Mode::On,
                                &blue_lang_mondou::store::native_artifact,
                                &blue_lang_mondou::store::profile,
                                None,
                            )
                                as std::sync::Arc<dyn blue_lang_runtime::observe::CallObserver>
                        });
                    match (mode, tier) {
                        (memo::Mode::Off, Some(tier)) => tier,
                        (_, tier) => {
                            let m = memo::over(
                                mode.persist(),
                                w.definitions,
                                w.lowered,
                                w.erased,
                                tier,
                            );
                            held = Some(std::sync::Arc::clone(&m));
                            m
                        }
                    }
                },
            );
            if let Some(m) = &held {
                memo::finish(m);
            }
            observed.and_then(|o| o.outcome)
        }
    };
    Ok(Invoked {
        hold,
        account,
        src,
        ran,
    })
}

fn render(v: &tatara_lisp_eval::Value) -> String {
    use tatara_lisp_eval::Value;
    match v {
        Value::Nil => "nil".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(x) => x.to_string(),
        Value::Str(s) => s.to_string(),
        Value::Symbol(s) => s.to_string(),
        Value::Keyword(k) => {
            let mut out = String::with_capacity(k.len() + 1);
            out.push(':');
            out.push_str(k);
            out
        }
        Value::List(items) => {
            let inner = items.iter().map(render).collect::<Vec<_>>().join(", ");
            let mut out = String::with_capacity(inner.len() + 2);
            out.push('[');
            out.push_str(&inner);
            out.push(']');
            out
        }
        other => format!("{other:?}"),
    }
}

/// Which `yakugo` surface to parse in: `BLUE_LANG`, else the host locale.
fn resolve_surface() -> Result<Option<blue_lang_syntax::yakugo::Yakugo>, String> {
    if let Ok(tag) = std::env::var("BLUE_LANG") {
        if tag.is_empty() {
            return Ok(None);
        }
        return match blue_lang_syntax::yakugo::pack_for_locale(&tag)? {
            Some(p) => Ok(Some(p)),
            None => Err(format!(
                "BLUE_LANG=\"{tag}\" names no surface. Available: {}",
                blue_lang_syntax::yakugo::BUILTIN_PACKS
                    .iter()
                    .map(|(t, _)| *t)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        };
    }
    // The host locale is a HINT, so an unrecognised one is simply English —
    // unlike an explicit BLUE_LANG, nobody asked for it.
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(loc) = std::env::var(var) {
            if let Some(p) = blue_lang_syntax::yakugo::pack_for_locale(&loc)? {
                return Ok(Some(p));
            }
        }
    }
    Ok(None)
}

fn program(
    name: &str,
) -> (
    String,
    blue_lang_pkg::load_path::LoadPath,
    Result<String, CliError>,
) {
    let path = format!("bidamas/{}/{name}", blue_lang_pkg::embed_rows::PROGRAMS);
    let lp = blue_lang_pkg::load_path::Environment::from_env().load_path(
        std::env::current_dir()
            .ok()
            .map(|cwd| cwd.join(&path))
            .as_deref(),
    );
    let text = lp
        .roots()
        .iter()
        .find_map(|r| {
            std::fs::read_to_string(r.join(blue_lang_pkg::embed_rows::PROGRAMS).join(name)).ok()
        })
        .or_else(|| blue_lang_pkg::embedded::program(name))
        .ok_or_else(|| CliError::Program {
            name: format!("{}/{name}", blue_lang_pkg::embed_rows::PROGRAMS),
            searched: lp
                .roots()
                .iter()
                .map(|r| r.display().to_string())
                .collect::<Vec<_>>()
                .join(", "),
        });
    (path, lp, text)
}

fn embedded(name: &str, args: Vec<String>) -> Result<ExitCode, CliError> {
    blue_lang_runtime::sys::set_program_args(args);
    let (path, lp, text) = program(name);
    let out = pipeline::run_in_surface(
        uses::Entry {
            path: Some(Path::new(&path)),
            text: &text?,
        },
        blue_lang_runtime::inputs::Inputs::new(),
        &lp,
        None,
    )?;
    Ok(exit(!matches!(
        out.value,
        tatara_lisp_eval::Value::Bool(false)
    )))
}

/// Success when `ok`, else failure.
fn exit(ok: bool) -> ExitCode {
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
