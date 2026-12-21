---
kind: reference
summary: every blue verb with its flags, one row each; the agents page keeps one line per verb and links here
---

# Commands

Every `blue` verb with its flags. The agents page (`docs/agents.md`, rendered to `AGENTS.md` and `CLAUDE.md`) keeps one line per verb and links here.

| | |
|---|---|
| `blue file.b a b` | run a program as a script: quiet, every argument after the file to `argv` |
| `blue run file.b` | run a program and print its final value; `--quiet` drops it, `-- a b` passes arguments; `--allow CAP` holds it to those host capabilities; `--receipts DIR` writes an execution receipt for the run and for each process ([`docs/SAFETY.md`](SAFETY.md), row 8), and `--receipt-steps` counts in each the steps it spent; a runtime error prints the blue call stack, and `--format json` prints it as one object; `--timings` prints the wall time of each pipeline stage to stderr; `BLUE_NATIVE=on` answers a call of an Int definition from its tier T3 artifact under `BLUE_CACHE_SHARED` ([`docs/PERFORMANCE.md`](PERFORMANCE.md), 1.7.1) |
| `blue ir FILE` | the mid-level IR of the stacked backends plan ([`docs/BACKENDS-PLAN.md`](BACKENDS-PLAN.md), Phase 1): the checked program as type-preserving SSA blocks — one module per package-or-file with its posture, record and union layouts, declared types, and a seam call at every posture/backend crossing; a construct the IR does not model yet is named and refused |
| `blue ast FILE` | the tatara-lisp form; `--resolved` the resolved tree, `--resolved --json` each reference's binding, `--resolved --lines` each statement's source line, `--resolved --defs` each definition with its `def_hash` and its slice as JSON (tier T3, [`docs/PERFORMANCE.md`](PERFORMANCE.md), 1.7.1) |
| `blue replay TRACE` | run a crashed process again from its trace and say whether it crashed the same way; a fatal exit's `.bluecrash` replays under the hold it recorded; TRACE is a file or its crash hash (`b3:<hex>`, 8 digits at least) |
| `blue crash dump\|bisect\|immunize CRASH` | a trace by file or crash hash: `dump` what it violated and where (class, host name, capability, file:line:col, hold, exit, mailbox; `--json`); `bisect` it to the fewest messages that replay to the same crash; `immunize` it into a test, red until the target is fixed (`--into FILE`) ([`docs/SAFETY.md`](SAFETY.md), row 8) |
| `blue receipt verify FILE` | recompute a receipt's name from the BLAKE3 hash of its bytes and check its form: version 1, version 2 with a server's `input_root` and `output_root`, or version 3 with `steps`; any edit fails |
| `blue new NAME` | a project; `--bidama NAME` a package, `--script NAME.b` an executable script, `--kernel NAME` a kernel program with its loader |
| `blue watch [check\|test\|run] PATH…` | rerun the command on every save (`check` by default) |
| `blue test file.b` | check it, then run its `test` blocks; a directory runs every file with tests, in parallel; `--filter NAME` keeps tests whose name contains it; `--coverage` lists each definition's calls and the uncovered ones; `--allow CAP` holds the tests to those host capabilities; `--facts FILE` (or `TAMESHI_FACTS`) writes the facts tameshi reads and `blue-test-evidence.json` beside it ([`docs/TESTING.md`](TESTING.md#declared-controls-live-2026-10-30)) |
| `blue profile file.b` | run it and list every function called: calls, inclusive and exclusive time, and allocations made in each |
| `blue trace NAME file.b` | run it and print each call of `NAME` with its arguments and value |
| `blue check file.b` | every rule (unbound names with did-you-mean, unused bindings, types, waivers); `--format json` prints one object per diagnostic, `--fix` applies the machine-applicable fixes |
| `blue query '(reaches filesystem) (unannotated)' DIR` | every definition a code query matches: `(match PATTERN)` over the resolved tree with bindings, `(reaches CAP)`, `(calls retsu/first)`, `(package P)`, `(longer-than N)`; `--json`; a Bluefile's `query(name, text)` runs as `blue query NAME` ([`docs/DIAGNOSTICS.md`](DIAGNOSTICS.md)) |
| `blue explain B0001` | what a diagnostic code means; `--list` lists them ([`docs/DIAGNOSTICS.md`](DIAGNOSTICS.md)) |
| `blue doc NAME` | a builtin, `pkg::name` or bare name: signature, doc line, namespace, tier and an example (a builtin's from its spec row, a definition's from its package's tests); `blue doc PKG` lists a package; `--file F` gives each answer's tier as F reaches it; `--json` |
| `blue verbs import\|export\|check\|findings` | the verb graph (`bidamas/mokuroku/graph`, `docs/verbs/H/DESIGN.md`): `import` TSVs into its row files, keeping each row's fields no table carries (a space's `gloss`, a verb's `enabled` and `replaced_by`; `--reset` drops them), `export` them back (the only writer of TSV; the committed tables are Bluefile `generate`s, so `nix run .#regen` refreshes them through it), `check` its gates against the recorded baseline (`--record` writes it), `findings --tsv DIR` of a directory of TSVs |
| `blue cost FILE` | each definition of FILE with its predicted price in steps and allocations, its lists taken to hold 1000 elements (S1 of docs/ENGINES.md); the price of each word is measured once per binary from probe programs and kept in `$XDG_CACHE_HOME/blue/cost/` |
| `blue bounds FILE [--accept]` | the execution bounds FILE's run measures to: it runs once on the tree-walker and proposes `bounds({steps:, alloc_bytes:})` at ten times what it counted, rounded up to a power of ten; `--accept` writes the line into the nearest Bluefile and locks it, and refuses a Bluefile that already declares bounds |
| `blue status [DIR] [--json]` | project health, the SDLC's `git status` ([`docs/SDLC.md`](SDLC.md), §1): every `generate` rendering rebuilt into a temporary directory and compared byte for byte with the tracked file, every `.b` file under DIR checked with findings tallied per rule, `test` blocks counted and the suite run, the lock read for freshness and pinned sources; the exit status is the verdict |
| `blue fmt file.b` | print the one formatting, zero-parameter calls bare (it resolves the file to know which); `--write` rewrites, `--check` fails on drift |
| `blue reference` | the language reference as JSON |
| `blue eval 'EXPR'` | evaluate once and print the value; `blue eval file.b:LINE:COL` evaluates the top-level form there in that file's context |
| `blue repl` | an evaluation session: multi-line input, `:load`, `:expand`, `:doc`, `:reset`, `:quit`; ctrl-c stops a running evaluation |
| `blue serve` | the same session as JSON lines on stdio, for editors |
| `blue bundle FILE -o OUT` | seal a program into an appliance payload: compiled, its imports resolved, held to the capabilities its fresh `Bluefile.lock` verified (pure when it records none); `--runner blue-appliance` makes OUT one executable that takes no flags. nix builds one per Bluefile `app` as `packages.appliance-<name>`; `--sources` writes the program's text and every bidama it reaches as JSON instead, which the wasm engine in a page runs from (`crates/blue-lang-wasm/page`) |
| `blue image build [NAME]` | build a Bluefile `image` through nix: the tarball, its size and layers |
| `blue workload render [NAME]` | a Bluefile `workload` as Kubernetes objects; `--write` rewrites the committed files |
| `blue diff --context CTX` | the committed workload files against a cluster, read-only; there is no `blue apply`, GitOps applies |
| `blue registry render [BACKEND]` | a Bluefile `registry` entry (sui first, FlakeHub optional) as its publish workflow; `--write` rewrites the committed files; `blue registry status` says whether sui serves each pin. The lock stays the truth: [`docs/REGISTRY.md`](REGISTRY.md) |

## How the verbs behave

Sessions (`eval`, `repl`, `serve`) are pure: code that reaches the host
(`read_file`, `now_ms`, `exec_capture`, …) is refused as volatile unless the
session was started with `--allow host` (or `--allow filesystem`, and so on);
`--budget STEPS` bounds each evaluation.

A project adds its own check rules, written in blue: `rule("R0001",
"rules/x.b", "def_name")` in its Bluefile names a definition that receives each
top-level form as data and returns findings (`{at: path, message: "…", fix:
tree}`); `blue check` runs it under a pure frame and a step budget, and the
usual `# waive R0001: reason` applies. The shape, the frame and a worked rule:
[`docs/DIAGNOSTICS.md`](DIAGNOSTICS.md), "Project rules"; blue's own are
in [`rules/`](../rules/).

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
