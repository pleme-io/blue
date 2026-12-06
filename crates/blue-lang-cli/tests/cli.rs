//! The CLI's contract, exercised as a subprocess.
//!
//! These run the real binary against real files, because that is the only way
//! to test what a user actually touches: argument parsing, file reading, what
//! lands on stdout versus stderr, and **the exit code**. A library test cannot
//! observe any of those.
//!
//! Exit codes matter most. `blue fmt --check` in CI and `blue check` in a
//! pre-commit hook are both *only* their exit code as far as the caller is
//! concerned — a subcommand that prints an error and exits 0 is a gate that
//! silently passes everything.

use std::path::PathBuf;
use std::process::{Command, Output};

/// The binary under test. Cargo sets `CARGO_BIN_EXE_<name>` for integration
/// tests, which is how this finds the just-built `blue` rather than whatever
/// is on `PATH`.
///
/// Blue's environment inputs are **cleared**, so a developer who has a
/// distribution on `BLUE_PATH`, a deployed `~/.config/blue/blue.yaml` or a
/// `BLUE_FORM` or `BLUE_LAYOUT` in the shell does not get different results
/// from CI. A test that passes only on an unconfigured machine is the "passes
/// locally" class this repo already paid for once with `lld`.
fn blue() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_blue"));
    c.env_remove("BLUE_PATH")
        .env_remove("BLUE_CONFIG")
        .env_remove("BLUE_TIER")
        .env_remove("BLUE_FORM")
        .env_remove("BLUE_LAYOUT")
        .env_remove("BLUE_DOOR")
        .env_remove("BLUE_MEMO")
        .env_remove("BLUE_NATIVE")
        .env_remove("BLUE_CACHE_SHARED")
        .env("XDG_CACHE_HOME", fresh_cache());
    c
}

fn fresh_cache() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("blue-cli-test-cache-{}-{n}", std::process::id()))
}

/// A scratch `.b` file, named per test so parallel tests cannot collide.
fn write(name: &str, src: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("blue-cli-test-{name}.b"));
    std::fs::write(&p, src).expect("write fixture");
    p
}

fn run(args: &[&str]) -> Output {
    blue().args(args).output().expect("spawn blue")
}

/// `run`, with environment set for this invocation only.
///
/// Per-process rather than `std::env::set_var`, which would race every other
/// test in this binary — cargo runs them on threads of one process.
fn run_env(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut c = blue();
    for (k, v) in env {
        c.env(k, v);
    }
    c.args(args).output().expect("spawn blue")
}

/// A scratch file with an arbitrary name/extension, for fixtures that are not
/// `.b` sources (config YAML, `Bluefile`s inside a distribution).
fn write_at(rel: &str, contents: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("blue-cli-test-{rel}"));
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("create fixture dir");
    }
    std::fs::write(&p, contents).expect("write fixture");
    p
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

const PROGRAM: &str =
    "def fact(n: Int) -> Int\n  if n < 2\n    1\n  else\n    n * fact(n - 1)\n  end\nend\nfact(6)";

// ---------------------------------------------------------------------------
// run
// ---------------------------------------------------------------------------

/// A program's own arguments reach `argv()`, flags included, and nothing of
/// the CLI's own (`run`, the path) comes with them. Before 2026-09-27 `run`
/// refused every trailing argument, so no blue program could take any.
#[test]
fn run_passes_the_programs_arguments_to_argv() {
    let f = write("argv", "join(argv, \"|\")");
    let o = run(&[
        "run",
        f.to_str().unwrap(),
        "rust",
        "--dry-run",
        "--min-age-hours",
        "6",
        "/x",
    ]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "rust|--dry-run|--min-age-hours|6|/x");
    // No arguments: an empty list, not the CLI's own.
    let o = run(&["run", f.to_str().unwrap()]);
    assert_eq!(stdout(&o).trim(), "");
    // `--` lets a program take an argument the CLI would otherwise read.
    let o = run(&["run", f.to_str().unwrap(), "--", "--input"]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "--input");
}

/// `write_stdout` writes the text exactly: no quotes (println's), no newline
/// added. Before 2026-09-27 a blue command-line tool had no way to print
/// plain text.
#[test]
fn write_stdout_prints_plain_text() {
    let f = write(
        "wstdout",
        "write_stdout(unlines([\"a b\"]))\nwrite_stdout(\"c\")\nwrite_stderr(\"e\")\n0",
    );
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    // The program's own output, then the CLI's printed final value.
    assert_eq!(stdout(&o), "a b\nc0\n");
    assert_eq!(stderr(&o), "e");
}

/// `--quiet` leaves only what the program wrote: no final value. The control
/// is the same program without it, which prints the value. A program that
/// takes `--quiet` itself receives it after `--`, which is why `mkBlueApp`
/// wraps as `run --quiet <file> --`: every argument a user types then belongs
/// to the program, never to the CLI.
#[test]
fn run_quiet_prints_only_what_the_program_writes() {
    let f = write("quiet", "write_stdout(\"out\\n\")\nnil");
    let o = run(&["run", "--quiet", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o), "out\n");
    let o = run(&["run", f.to_str().unwrap()]);
    assert_eq!(stdout(&o), "out\nnil\n");
    let g = write("quiet-argv", "write_stdout(join(argv, \"|\"))\nnil");
    let o = run(&[
        "run",
        "--quiet",
        g.to_str().unwrap(),
        "--",
        "--quiet",
        "rust",
    ]);
    assert_eq!(stdout(&o), "--quiet|rust");
}

/// `--vm` evaluates on the bytecode VM: a function the program defines is a
/// compiled closure there, a walker closure without the flag, and both
/// executors print what the program writes.
#[test]
fn run_vm_evaluates_on_the_bytecode_vm() {
    let f = write("vm", "def double(x: Int) -> Int\n  x * 2\nend\n\ndouble");
    let o = run(&["run", "--vm", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o), "Foreign(…)\n");
    let o = run(&["run", "--door", "walker", f.to_str().unwrap()]);
    assert_eq!(stdout(&o), "Closure(…)\n");
    let o = run(&["run", f.to_str().unwrap()]);
    assert_eq!(stdout(&o), "Foreign(…)\n");
    let o = run_env(
        &["run", "--vm", f.to_str().unwrap()],
        &[("BLUE_MEMO", "process")],
    );
    assert_eq!(
        stdout(&o),
        "Foreign(…)\n",
        "the memo never takes a VM run back to the walker"
    );
    let g = write("vm-out", "write_stdout(to_s(3 * 7))\nnil");
    let o = run(&["run", "--quiet", "--vm", g.to_str().unwrap()]);
    assert_eq!(stdout(&o), "21");
}

#[test]
fn a_slow_mark_in_the_ambient_cache_never_moves_a_run_off_its_door() {
    let src = "def double(x: Int) -> Int\n  x * 2\nend\n\ndouble";
    let f = write("vm-ambient-slow", src);
    let home = std::env::temp_dir().join(format!("blue-cli-test-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let planted =
        blue_lang_mondou::store::mark_slow_in(&home.join(".cache").join("blue"), src.as_bytes())
            .expect("plant the slow mark");
    assert!(planted);
    let o = blue()
        .env("HOME", &home)
        .args(["run", f.to_str().unwrap()])
        .output()
        .expect("spawn blue");
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o), "Foreign(…)\n");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn run_executes_a_program_and_prints_its_value() {
    let f = write("run", PROGRAM);
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "720");
}

/// **A type error must exit non-zero.** A `blue run` that printed the error
/// and exited 0 would pass every CI gate built on it.
#[test]
fn run_rejects_a_type_error_with_a_failing_exit_code() {
    let f = write("run-bad-type", "def bad(a: Int) -> Str\n  a\nend\nbad(1)");
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(!o.status.success(), "a type error must fail the process");
    assert!(
        stderr(&o).contains("Str") && stderr(&o).contains("Int"),
        "the error must name both types: {}",
        stderr(&o)
    );
    assert!(
        stdout(&o).trim().is_empty(),
        "a rejected program must not print a value: {:?}",
        stdout(&o)
    );
}

/// Anti-vacuity for the test above: the same program without annotations
/// runs, so the rejection is the annotation's doing.
#[test]
fn run_accepts_the_same_program_without_annotations() {
    let f = write("run-untyped", "def ok(a)\n  a\nend\nok(1)");
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "1");
}

#[test]
fn a_missing_file_fails_with_the_path_named() {
    let o = run(&["run", "/nonexistent/definitely-not-here.b"]);
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("definitely-not-here.b"),
        "the error must name the path: {}",
        stderr(&o)
    );
}

// ---------------------------------------------------------------------------
// fmt
// ---------------------------------------------------------------------------

/// Formatting is idempotent through the CLI, and the second pass is what
/// `--check` relies on being a fixed point.
#[test]
fn fmt_output_is_already_formatted() {
    let f = write("fmt-idem", PROGRAM);
    let once = run(&["fmt", f.to_str().unwrap()]);
    assert!(once.status.success(), "stderr: {}", stderr(&once));

    let g = write("fmt-idem-2", &stdout(&once));
    let check = run(&["fmt", "--check", g.to_str().unwrap()]);
    assert!(
        check.status.success(),
        "formatted output must satisfy --check; got: {}",
        stderr(&check)
    );
}

/// **`--check` must fail on drift**, or it is not a gate.
#[test]
fn fmt_check_fails_on_unformatted_input() {
    let f = write("fmt-drift", "1   +    2");
    let o = run(&["fmt", "--check", f.to_str().unwrap()]);
    assert!(!o.status.success(), "unformatted input must fail --check");
    assert!(
        stderr(&o).contains("not formatted"),
        "and say why: {}",
        stderr(&o)
    );
}

/// `--check` must not modify the file. A gate with a side effect is not a
/// gate.
#[test]
fn fmt_check_does_not_rewrite_the_file() {
    let original = "1   +    2";
    let f = write("fmt-check-pure", original);
    let _ = run(&["fmt", "--check", f.to_str().unwrap()]);
    assert_eq!(
        std::fs::read_to_string(&f).expect("read back"),
        original,
        "--check must leave the file alone"
    );
}

#[test]
fn fmt_write_rewrites_in_place() {
    let f = write("fmt-write", "1   +    2");
    let o = run(&["fmt", "--write", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(&f).expect("read back").trim(),
        "1 + 2"
    );
}

/// **An ordinary call must survive the CLI as a call.** This is the
/// regression that all three formatting laws missed: `fact(n - 1)` rendered
/// `(n - 1).fact`, which round-tripped perfectly and read backwards.
#[test]
fn fmt_does_not_turn_a_call_into_a_method_send() {
    let f = write("fmt-call", PROGRAM);
    let out = stdout(&run(&["fmt", f.to_str().unwrap()]));
    assert!(
        out.contains("fact(n - 1)"),
        "a recursive call must render as a call: {out}"
    );
    assert!(
        !out.contains(").fact"),
        "and must not render as a method send: {out}"
    );
}

// ---------------------------------------------------------------------------
// ast / erase — the sliding scale, made visible
// ---------------------------------------------------------------------------

/// **The difference between `ast` and `erase` IS the sliding scale.** `ast`
/// keeps the annotation; `erase` shows what actually runs. Two subcommands
/// exist so a reader can see that annotations are *consumed*, not carried.
#[test]
fn ast_keeps_annotations_and_erase_drops_them() {
    let f = write("ast-erase", PROGRAM);
    let ast = stdout(&run(&["ast", f.to_str().unwrap()]));
    let erased = stdout(&run(&["erase", f.to_str().unwrap()]));

    assert!(
        ast.contains("define-typed") && ast.contains("Int"),
        "ast must keep the annotation: {ast}"
    );
    assert!(
        !erased.contains("define-typed") && !erased.contains("Int"),
        "erase must drop every trace of it: {erased}"
    );
    assert!(
        erased.contains("(define (fact n)"),
        "and leave a plain define: {erased}"
    );
}

/// Erasing an untyped program is the identity, so `erase` is not rewriting
/// code that had no annotations to begin with.
#[test]
fn erase_is_the_identity_on_untyped_source() {
    let f = write("erase-untyped", "def f(x)\n  x + 1\nend");
    assert_eq!(
        stdout(&run(&["erase", f.to_str().unwrap()])).trim(),
        stdout(&run(&["ast", f.to_str().unwrap()])).trim()
    );
}

// ---------------------------------------------------------------------------
// check
// ---------------------------------------------------------------------------

/// **"No annotations, no analysis" is reported, not claimed.** The whole
/// sliding-scale promise is that an untyped program pays nothing, and the CLI
/// prints the number so it can be checked rather than believed.
#[test]
fn check_reports_zero_analysis_for_an_untyped_program() {
    let f = write("check-untyped", "def f(x)\n  x + 1\nend\n\nf(1)\n");
    let o = run(&["check", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    let out = stdout(&o);
    assert!(
        out.contains("typed declarations: 0"),
        "expected no typed decls: {out}"
    );
    assert!(
        out.contains("nodes analysed:     0"),
        "an untyped program must cost zero analysis: {out}"
    );
}

/// And an annotated program reports non-zero, so the number above is a
/// measurement and not a constant.
#[test]
fn check_reports_analysis_for_an_annotated_program() {
    let f = write("check-typed", PROGRAM);
    let out = stdout(&run(&["check", f.to_str().unwrap()]));
    assert!(
        out.contains("typed declarations: 1"),
        "expected one typed decl: {out}"
    );
    assert!(
        !out.contains("nodes analysed:     0"),
        "an annotation must buy real analysis: {out}"
    );
}

#[test]
fn check_exits_non_zero_on_a_type_error() {
    let f = write("check-bad", "def bad(a: Int) -> Str\n  a\nend");
    let o = run(&["check", f.to_str().unwrap()]);
    assert!(!o.status.success(), "check must fail on a type error");
}

// ---------------------------------------------------------------------------
// the surface itself
// ---------------------------------------------------------------------------

/// Every subcommand is reachable and documented. A subcommand that exists in
/// code but not in `--help` is one nobody can find.
#[test]
fn help_lists_every_subcommand() {
    let o = run(&["--help"]);
    assert!(o.status.success());
    let help = stdout(&o);
    for cmd in [
        "run", "fmt", "ast", "erase", "check", "test", "deps", "posture", "lsp", "banner", "shift",
        "morph", "bluefile", "lock",
    ] {
        assert!(help.contains(cmd), "--help must list `{cmd}`: {help}");
    }
}

#[test]
fn no_arguments_is_an_error_not_a_silent_success() {
    let o = blue().output().expect("spawn");
    assert!(!o.status.success(), "bare `blue` must not exit 0");
}

// ---------------------------------------------------------------------------
// test
// ---------------------------------------------------------------------------

const SUITE: &str = "def add(a, b)\n  a + b\nend\n\ntest \"adds\"\n  assert add(1, 2) == 3\nend";

#[test]
fn test_runs_a_passing_suite_and_exits_zero() {
    let f = write("test-pass", SUITE);
    let o = run(&["test", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert!(
        stdout(&o).contains("1 passed, 0 failed"),
        "expected a tally: {}",
        stdout(&o)
    );
}

/// **A failing suite must exit non-zero.** `blue test` in CI is only its exit
/// code; a runner that prints failures and exits 0 is a gate that passes
/// everything.
#[test]
fn test_exits_non_zero_when_a_test_fails() {
    let f = write("test-fail", "test \"wrong\"\n  assert 1 + 1 == 3\nend");
    let o = run(&["test", f.to_str().unwrap()]);
    assert!(!o.status.success(), "a failing suite must fail the process");
    assert!(
        stdout(&o).contains("0 passed, 1 failed"),
        "tally: {}",
        stdout(&o)
    );
}

/// **The failure names the expression, in blue syntax.** The whole point of
/// `assert` being a surface form rather than a library call.
#[test]
fn test_failure_reports_the_expression_as_written() {
    let f = write(
        "test-msg",
        "def add(a, b)\n  a + b\nend\n\ntest \"wrong\"\n  assert add(1, 2) == 4\nend",
    );
    let o = run(&["test", f.to_str().unwrap()]);
    assert!(
        stderr(&o).contains("assert add(1, 2) == 4"),
        "the message must be the expression in canonical blue source: {}",
        stderr(&o)
    );
}

/// **`blue test` holds each test to `max_alloc_bytes`**: tests are code the
/// author wrote, so they take the run bound, unbounded by default. A test past
/// the deployed bound fails naming it, its sibling under the bound passes, and
/// the suite exits non-zero.
///
/// Red run (2026-10-30): before `blue test` gave its `Guard` the run bound,
/// the bounded suite printed `2 passed, 0 failed`.
#[test]
fn test_holds_each_test_to_max_alloc_bytes() {
    let f = write(
        "test-alloc",
        "test \"small\"\n  assert length(map((x) -> [x, x], range(0, 10))) == 10\nend\n\ntest \"hog\"\n  assert length(map((x) -> [x, x], range(0, 20000))) == 20000\nend\n",
    );
    let shipped = run(&["test", f.to_str().unwrap()]);
    assert!(
        shipped.status.success() && stdout(&shipped).contains("2 passed, 0 failed"),
        "precondition: the shipped default holds a test to nothing: {}{}",
        stdout(&shipped),
        stderr(&shipped)
    );
    let cfg = write_at("cfg-test-alloc.yaml", "max_alloc_bytes: 1048576\n");
    let o = run_env(
        &["test", f.to_str().unwrap()],
        &[("BLUE_CONFIG", cfg.to_str().unwrap())],
    );
    assert!(!o.status.success(), "{}", stdout(&o));
    assert!(stdout(&o).contains("1 passed, 1 failed"), "{}", stdout(&o));
    assert!(
        format!("{}{}", stdout(&o), stderr(&o))
            .contains("memory-exhausted: live-byte budget of 1048576 exceeded"),
        "{}{}",
        stdout(&o),
        stderr(&o)
    );
}

/// A file with no tests is not a pass — the tally says zero AND the exit status
/// fails, so a mis-typed filename or an un-run suite cannot read as success in
/// a gate that only reads the status (every `lib.project` check does).
#[test]
fn test_on_a_file_with_no_tests_reports_zero_and_fails() {
    let f = write("test-none", "def f(x)\n  x\nend");
    let o = run(&["test", f.to_str().unwrap()]);
    assert!(
        stdout(&o).contains("0 test(s)"),
        "an empty run must be visibly empty: {}",
        stdout(&o)
    );
    assert!(
        !o.status.success(),
        "a file with no tests must fail, or a gate over it is vacuous: {}",
        stderr(&o)
    );
}

// ---------------------------------------------------------------------------
// deps / posture — the Bluefile
// ---------------------------------------------------------------------------

/// A Bluefile whose version is COMPUTED. A data-format manifest could not
/// express this, and it is the reason the Bluefile is a blue program.
const BLUEFILE: &str = "def app_version()\n  \"0.2.0\"\nend\n\npackage(\"myapp\", app_version)\nneeds(\"gaming\", \"^1.2\")\nposture(:preceding)";

#[test]
fn deps_reports_the_manifest_including_a_computed_version() {
    let f = write("deps", BLUEFILE);
    let o = run(&["deps", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    let out = stdout(&o);
    assert!(
        out.contains("myapp 0.2.0"),
        "the version came from a function call: {out}"
    );
    assert!(out.contains("needs gaming ^1.2.0"), "{out}");
}

/// **`deps` must not claim to have resolved anything** when there is nothing
/// to resolve against. Printing an empty resolution would read as success.
///
/// The message changed 2026-08-01 (from "requires a registry") because the
/// claim behind it stopped being true: `GitRegistry` reads a distribution
/// already on disk, so a `BLUE_PATH` that names one IS something to resolve
/// against. What is honest now is the narrower statement — no distribution on
/// the load path.
#[test]
fn deps_says_it_cannot_resolve_rather_than_printing_a_hollow_resolution() {
    let f = write("deps-honest", BLUEFILE);
    let out = stdout(&run(&["deps", f.to_str().unwrap()]));
    assert!(
        out.contains("nothing to resolve against"),
        "it must say resolution has no distribution: {out}"
    );
    assert!(
        !out.contains("resolved against"),
        "it must not claim a resolution it did not perform: {out}"
    );
}

// ---------------------------------------------------------------------------
// config — the two bounds, and proof that they are READ
// ---------------------------------------------------------------------------

/// A one-package distribution `blue deps` can actually resolve against.
fn distribution(name: &str) -> PathBuf {
    let manifest = write_at(
        &format!("dist-{name}/gaming/Bluefile"),
        "package(\"gaming\", \"1.2.0\")",
    );
    manifest
        .parent()
        .and_then(std::path::Path::parent)
        .expect("<root>/gaming/Bluefile")
        .to_path_buf()
}

#[test]
fn config_show_prints_the_prescribed_bounds() {
    let out = stdout(&run(&["config", "default"]));
    assert!(out.contains("solver_max_steps: 100000"), "{out}");
    assert!(out.contains("max_expr_depth: 256"), "{out}");
}

#[test]
fn config_show_bare_is_the_zero_opinion_floor() {
    let out = stdout(&run(&["config", "bare"]));
    assert!(out.contains("solver_max_steps: 0"), "{out}");
    assert!(out.contains("max_expr_depth: 0"), "{out}");
}

/// `deps` resolves against a distribution on `BLUE_PATH`.
///
/// The precondition for the next test: without a real resolution happening,
/// `solver_max_steps` could not be observed being read.
#[test]
fn deps_resolves_against_a_distribution_on_the_load_path() {
    let f = write("deps-resolve", BLUEFILE);
    let root = distribution("resolve");
    let out = stdout(&run_env(
        &["deps", f.to_str().unwrap()],
        &[("BLUE_PATH", root.to_str().unwrap())],
    ));
    assert!(out.contains("resolved against 1 package(s)"), "{out}");
    assert!(out.contains("gaming 1.2.0"), "{out}");
}

/// **`solver_max_steps` is read from the deployed YAML, end to end.**
///
/// This is the test that makes the config non-decorative. It exercises the
/// entire chain a fleet operator gets — a YAML file, `BLUE_CONFIG` pointing at
/// it (the env var substrate's module trio sets), shikumi's tier resolution,
/// then `Solver::with_max_steps` — by setting a bound so small that a
/// resolution which SUCCEEDS at the default must now fail.
///
/// The budget is 0, not 1: this graph resolves in exactly one step, and a
/// budget of 1 admits it (`steps > max_steps` fires after the increment).
/// Measured, not reasoned about — the first version of this test used 1 and
/// went green against a working wire, which is the vacuous-gate trap this
/// repo's testing discipline names.
///
/// Red run: with the `.with_max_steps(cfg.solver_max_steps)` call removed from
/// `main.rs`, the solver used its own 100_000 default and the run succeeded —
/// `resolved against 1 package(s)` — failing the assertion below. Restored.
#[test]
fn solver_max_steps_is_read_from_the_deployed_yaml() {
    let f = write("deps-bounded", BLUEFILE);
    let root = distribution("bounded");
    // `max_expr_depth` stays at the shipped default so a failure here can only
    // be the solver bound — if the tier had resolved to `bare()` instead of the
    // file, a depth of 0 would have failed the Bluefile PARSE, with a different
    // message, and this test would not be measuring what it claims.
    let cfg = write_at(
        "cfg-solver.yaml",
        "solver_max_steps: 0\nmax_expr_depth: 256\n",
    );

    let o = run_env(
        &["deps", f.to_str().unwrap()],
        &[
            ("BLUE_PATH", root.to_str().unwrap()),
            ("BLUE_CONFIG", cfg.to_str().unwrap()),
        ],
    );
    assert!(
        !o.status.success(),
        "a 0-step budget must not resolve anything; stdout: {} stderr: {}",
        stdout(&o),
        stderr(&o)
    );
    assert!(
        stderr(&o).contains("gave up after"),
        "the failure must name the exhausted budget: {}",
        stderr(&o)
    );
}

/// **`max_expr_depth` is read from the deployed YAML, end to end.**
///
/// Same chain, the other knob: a depth blue accepts by default must be refused
/// once the deployed config lowers the bound, and the error must name the bound
/// that was actually applied rather than the compiled-in constant.
///
/// Red run: reverting `Cmd::Ast` to `blue_lang_runtime::parse` turned this red
/// with `left: true, right: false` on the exit status — the file parsed fine
/// under the 256 default, exactly as a decoration knob would.
#[test]
fn max_expr_depth_is_read_from_the_deployed_yaml() {
    // Depth 12 — far below the 256 default, far above the configured 4.
    let src = format!("{}1{}", "(".repeat(12), ")".repeat(12));
    let f = write("ast-bounded", &src);
    let cfg = write_at(
        "cfg-depth.yaml",
        "solver_max_steps: 100000\nmax_expr_depth: 4\n",
    );

    assert!(
        run(&["ast", f.to_str().unwrap()]).status.success(),
        "precondition: the DEFAULT bound accepts this file"
    );

    let o = run_env(
        &["ast", f.to_str().unwrap()],
        &[("BLUE_CONFIG", cfg.to_str().unwrap())],
    );
    assert!(
        !o.status.success(),
        "a configured bound of 4 must refuse depth 12: {}",
        stdout(&o)
    );
    assert!(
        stderr(&o).contains("nests deeper than 4"),
        "the error must name the CONFIGURED bound, not the constant: {}",
        stderr(&o)
    );
}

/// `BLUE_TIER` is the explicit override, so it beats a `BLUE_CONFIG` file.
///
/// Without this ordering an operator could not get back to a known state
/// without deleting their config, which is the thing a tier selector exists to
/// avoid.
#[test]
fn an_explicit_tier_beats_the_config_file() {
    let src = format!("{}1{}", "(".repeat(12), ")".repeat(12));
    let f = write("ast-tier", &src);
    let cfg = write_at(
        "cfg-tier.yaml",
        "solver_max_steps: 100000\nmax_expr_depth: 4\n",
    );

    let o = run_env(
        &["ast", f.to_str().unwrap()],
        &[
            ("BLUE_CONFIG", cfg.to_str().unwrap()),
            ("BLUE_TIER", "default"),
        ],
    );
    assert!(
        o.status.success(),
        "BLUE_TIER=default must ignore the file's lower bound: {}",
        stderr(&o)
    );
}

#[test]
fn posture_reports_the_declared_floor() {
    let f = write("posture", BLUEFILE);
    let o = run(&["posture", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("Preceding"), "the declared `when`: {out}");
    assert!(
        out.contains("unrestricted"),
        "undeclared reach is the top: {out}"
    );
}

/// A Bluefile with no `package` call fails, rather than defaulting to an
/// anonymous package at 0.0.0.
#[test]
fn a_bluefile_without_a_package_call_fails() {
    let f = write("bluefile-nopkg", "needs(\"a\", \"*\")");
    let o = run(&["deps", f.to_str().unwrap()]);
    assert!(!o.status.success(), "must fail");
    assert!(
        stderr(&o).contains("package"),
        "and say what is missing: {}",
        stderr(&o)
    );
}

/// **`fmt --write` must not delete comments.**
///
/// It used to delete every one: comments are lexed as trivia and were never
/// attached to a node, so formatting dropped them silently. A comment is the one
/// part of a program a machine cannot reconstruct, so that was data loss on a
/// routine operation. The formatter now re-interleaves them by position.
#[test]
fn fmt_write_preserves_comments() {
    let f = write("fmt-comments", "# keep me\n1   +   2\n");
    let o = run(&["fmt", "--write", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    let after = std::fs::read_to_string(&f).expect("read back");
    assert!(
        after.contains("# keep me"),
        "the comment must survive: {after:?}"
    );
    assert!(
        after.contains("1 + 2"),
        "and the code must be formatted: {after:?}"
    );
}

/// And `--check` settles on a commented file. Comparing against the
/// comment-stripped rendering made every commented file report "not formatted"
/// forever — a gate that can never be satisfied.
#[test]
fn fmt_check_settles_on_a_commented_file() {
    let f = write("fmt-check-comments", "# note\n1 + 2\n");
    let o = run(&["fmt", "--check", f.to_str().unwrap()]);
    assert!(
        o.status.success(),
        "an already-canonical commented file must pass --check: {}",
        stderr(&o)
    );
}

/// A comment with no line of its own once the code is re-laid out — here,
/// between a binding's `=` and its value — is still refused, and the file is
/// left as it was. (A comment inside a body used to be refused too; since
/// 2026-09-27 it is placed, and `fmt_write_places_a_comment_inside_a_body`
/// holds that.)
#[test]
fn fmt_write_refuses_a_comment_it_cannot_place() {
    let original = "x = # no line for this\n  5\n";
    let f = write("fmt-inner-comment", original);
    let o = run(&["fmt", "--write", f.to_str().unwrap()]);
    assert!(!o.status.success(), "it must refuse");
    assert!(
        stderr(&o).contains("comment"),
        "and say why: {}",
        stderr(&o)
    );
    assert_eq!(
        std::fs::read_to_string(&f).expect("read back"),
        original,
        "the file must be untouched"
    );
}

/// A comment inside a `def` body is written back where it sat.
#[test]
fn fmt_write_places_a_comment_inside_a_body() {
    let messy = "def f(x)\n    # inside\n    x   +   1\nend\n";
    let f = write("fmt-body-comment", messy);
    let o = run(&["fmt", "--write", f.to_str().unwrap()]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(&f).expect("read back"),
        "def f(x)\n  # inside\n  x + 1\nend\n"
    );
}

/// And `--write` still works on a file with no comments, so the refusal is
/// narrow rather than a blanket failure.
#[test]
fn fmt_write_still_works_without_comments() {
    let f = write("fmt-nocomments", "1   +   2");
    let o = run(&["fmt", "--write", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(&f).expect("read back").trim(),
        "1 + 2"
    );
}

// ---------------------------------------------------------------------------
// build inputs — capability-restricted, content-addressed macro I/O
// ---------------------------------------------------------------------------

fn write_bytes(name: &str, bytes: &[u8]) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("blue-cli-input-{name}"));
    std::fs::write(&p, bytes).expect("write input");
    p
}

const SCHEMA: &[u8] = b"id,name,email\n";
/// BLAKE3 of SCHEMA. Written out rather than computed so the test pins the
/// *value*: if hashing ever changed, a computed expectation would follow it
/// silently.
const SCHEMA_HASH: &str = "b3:1e8c349d3151d7c4c19836c6ba0e0d82270a2c174d98af445e102055040ac92c";

fn schema_program() -> String {
    let mut s = String::from("definput(\"schema\", \"");
    s.push_str(SCHEMA_HASH);
    s.push_str("\")\n");
    s.push_str(
        "defmacro column_count()\n  quote\n    length(split(trim(input(\"schema\")), \",\"))\n  end\nend\n\
         column_count()",
    );
    s
}

/// **A macro generates code from a schema, read at expansion time.** The
/// Tier-2 conversion that once gated blue's
/// "stronger than Ruby's metaprogramming" claim.
#[test]
fn a_macro_reads_a_content_addressed_input() {
    let f = write("input-ok", &schema_program());
    let schema = write_bytes("schema-ok", SCHEMA);
    let o = run(&[
        "run",
        f.to_str().unwrap(),
        "--input",
        &format!("schema={}", schema.display()),
    ]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "3", "three columns in the schema");
}

/// **Bytes that do not match the declared hash are refused**, and the error
/// names both so the author can tell "I edited the file" from "I pasted the
/// wrong hash".
#[test]
fn input_bytes_must_match_the_declared_hash() {
    let f = write("input-tampered", &schema_program());
    let schema = write_bytes("schema-tampered", b"id,name,email,extra\n");
    let o = run(&[
        "run",
        f.to_str().unwrap(),
        "--input",
        &format!("schema={}", schema.display()),
    ]);
    assert!(!o.status.success(), "a hash mismatch must fail the run");
    let err = stderr(&o);
    assert!(err.contains(SCHEMA_HASH), "must name the expected: {err}");
    assert!(err.contains("hash to"), "and the actual: {err}");
}

/// **A declared input with no `--input` names the FLAG**, not the macro. The
/// first version short-circuited when the flag list was empty, so this reported
/// the macro-level "no input named …" from deep inside expansion — pointing at
/// the wrong thing entirely.
#[test]
fn a_declared_input_with_no_flag_names_the_missing_flag() {
    let f = write("input-missing", &schema_program());
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(!o.status.success());
    let err = stderr(&o);
    assert!(err.contains("--input schema="), "must name the flag: {err}");
}

/// Supplying a name the program never declared is a DIFFERENT mistake, and
/// reads differently.
#[test]
fn an_undeclared_input_name_is_its_own_error() {
    let f = write("input-undeclared", &schema_program());
    let schema = write_bytes("schema-undeclared", SCHEMA);
    let o = run(&[
        "run",
        f.to_str().unwrap(),
        "--input",
        &format!("nosuch={}", schema.display()),
    ]);
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("never declares it"),
        "got: {}",
        stderr(&o)
    );
}

/// A program with no declarations is unaffected — the check is narrow.
#[test]
fn a_program_without_declarations_still_runs() {
    let f = write("input-none", PROGRAM);
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(o.status.success(), "stderr: {}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "720");
}

// ---------------------------------------------------------------------------
// bluefile / lock (phases P1 and P1b)
//
// Every word reads back through `blue bluefile --json`, the surface nix is
// fed from. P1b's gate: remove a word from the frame and its test here goes
// red — recorded on `a_misspelled_word_is_an_escape_naming_it` in
// `blue_lang_pkg::bluefile`.
// ---------------------------------------------------------------------------

/// `blue bluefile --json` over a Bluefile whose body follows a fixed
/// `package(...)` line, parsed.
fn manifest_json(name: &str, body: &str) -> serde_json::Value {
    let f = write_at(
        &format!("json-{name}/Bluefile"),
        &(String::from("package(\"proj\", \"0.3.0\")\n") + body),
    );
    let o = run(&["bluefile", "--json", f.to_str().unwrap()]);
    assert!(o.status.success(), "{body}: {}", stderr(&o));
    serde_json::from_slice(&o.stdout).expect("--json prints JSON")
}

#[test]
fn bluefile_json_reads_back_identity_needs_and_posture() {
    write_at("json-identity/proj.b", "use(\"kazu\")\n");
    let v = manifest_json("identity", "needs(\"kazu\", \"^0.1\")\nposture(:preceding)");
    assert_eq!(v["schema"], 1);
    assert_eq!(v["name"], "proj");
    assert_eq!(v["version"], "0.3.0");
    assert_eq!(v["needs"], serde_json::json!({ "kazu": "^0.1.0" }));
    assert_eq!(v["when"], "preceding");
}

#[test]
fn bluefile_json_reads_back_source() {
    let v = manifest_json(
        "source",
        "source(\"blue\", \"github:pleme-io/blue\", \"bidamas\")",
    );
    assert_eq!(
        v["sources"],
        serde_json::json!({ "blue": { "url": "github:pleme-io/blue", "dir": "bidamas" } })
    );
}

#[test]
fn bluefile_json_reads_back_packages() {
    let v = manifest_json("packages", "packages(\"bidamas\")");
    assert_eq!(v["packages"], serde_json::json!(["bidamas"]));
}

#[test]
fn bluefile_json_reads_back_run() {
    let v = manifest_json(
        "run",
        "run(\"games\", \"src/games.b\")\nrun(\"report\", \"src/report.b\", [\"games\"])",
    );
    assert_eq!(
        v["runs"],
        serde_json::json!({
            "games": { "file": "src/games.b", "reads": [] },
            "report": { "file": "src/report.b", "reads": ["games"] }
        })
    );
}

#[test]
fn bluefile_json_reads_back_tool() {
    let v = manifest_json("tool", "tool(\"duckdb\")");
    assert_eq!(v["tools"], serde_json::json!(["duckdb"]));
}

#[test]
fn bluefile_json_reads_back_check() {
    let v = manifest_json("check", "check(\"unit\", \"tests/unit.b\")");
    assert_eq!(
        v["checks"],
        serde_json::json!({ "unit": { "file": "tests/unit.b" } })
    );
}

#[test]
fn bluefile_json_reads_back_app() {
    let v = manifest_json("app", "app(\"report\", \"bin/report.b\")");
    assert_eq!(
        v["apps"],
        serde_json::json!({ "report": { "file": "bin/report.b" } })
    );
}

#[test]
fn bluefile_json_reads_back_catalog() {
    let v = manifest_json(
        "catalog",
        "packages(\"bidamas\")\ncatalog(\"bidamas/CATALOG.md\")",
    );
    assert_eq!(v["catalog"], "bidamas/CATALOG.md");
}

#[test]
fn bluefile_json_reads_back_generate() {
    let v = manifest_json(
        "generate",
        "generate(\"tables\", \"src/tables.rs\", \"gen/tables.b\")",
    );
    assert_eq!(
        v["generated"],
        serde_json::json!({ "tables": { "output": "src/tables.rs", "program": "gen/tables.b" } })
    );
}

/// A misspelled word never reaches JSON: the manifest is refused and the
/// refusal names it.
#[test]
fn bluefile_json_refuses_a_misspelled_word_naming_it() {
    let f = write_at(
        "json-typo/Bluefile",
        "package(\"p\", \"0.1.0\")\ntoool(\"jq\")",
    );
    let o = run(&["bluefile", "--json", f.to_str().unwrap()]);
    assert!(!o.status.success(), "a misspelled word must not exit 0");
    assert!(stderr(&o).contains("toool"), "{}", stderr(&o));
    assert!(
        o.stdout.is_empty(),
        "nothing may be printed for a refused manifest"
    );
}

/// Builds tens of megabytes of nested pairs from the manifest vocabulary
/// alone: `define`, `if`, the operators and the list constructor.
const HOG_BLUEFILE: &str = "def grow(n, acc)\n  if n == 0\n    acc\n  else\n    grow(n - 1, [[n, n], acc])\n  end\nend\n\npackage(\"hog\", \"0.1.0\")\nkept = grow(20000, [])\n";

/// **A Bluefile is held to `guest_max_alloc_bytes`**: resolving a dependency
/// evaluates its manifest, code the resolver did not write. One that holds
/// more than the deployed guest bound is refused naming it, while a normal one
/// loads under the same bound and the same hog loads on the shipped default.
///
/// Red run (2026-10-30): before `evaluate_bluefile` held the manifest to the
/// guest bound, the hog printed its manifest JSON under the 1 MiB bound.
#[test]
fn a_bluefile_is_held_to_the_guest_bound() {
    let hog = write_at("bluefile-alloc-hog/Bluefile", HOG_BLUEFILE);
    let ok = write_at(
        "bluefile-alloc-ok/Bluefile",
        "package(\"fine\", \"0.1.0\")\n",
    );
    let shipped = run(&["bluefile", "--json", hog.to_str().unwrap()]);
    assert!(
        shipped.status.success(),
        "precondition: the shipped guest bound loads it: {}",
        stderr(&shipped)
    );
    let cfg = write_at(
        "cfg-bluefile-alloc.yaml",
        "guest_max_alloc_bytes: 1048576\n",
    );
    let env = [("BLUE_CONFIG", cfg.to_str().unwrap())];
    let loaded = run_env(&["bluefile", "--json", ok.to_str().unwrap()], &env);
    assert!(loaded.status.success(), "{}", stderr(&loaded));
    assert!(stdout(&loaded).contains("\"fine\""), "{}", stdout(&loaded));
    let refused = run_env(&["bluefile", "--json", hog.to_str().unwrap()], &env);
    assert!(
        !refused.status.success(),
        "a Bluefile past the guest bound must not load: {}",
        stdout(&refused)
    );
    assert!(
        stderr(&refused).contains("memory-exhausted: live-byte budget of 1048576 exceeded"),
        "{}",
        stderr(&refused)
    );
    assert!(
        refused.stdout.is_empty(),
        "nothing printed for a refused manifest"
    );
}

/// A malformed call is refused with the word named — the silent drop that
/// `package` and `needs` used to perform on a non-string.
#[test]
fn bluefile_json_refuses_a_malformed_call() {
    let f = write_at(
        "json-malformed/Bluefile",
        "package(\"p\", \"0.1.0\")\nneeds(\"a\", 1)",
    );
    let o = run(&["bluefile", "--json", f.to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("`needs`: `range` must be a string"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn bluefile_needs_exactly_one_mode_and_json_one_file() {
    let f = write_at("json-mode/Bluefile", "package(\"p\", \"0.1.0\")");
    let path = f.to_str().unwrap();
    assert!(!run(&["bluefile", path]).status.success(), "no mode");
    assert!(
        !run(&["bluefile", "--json", "--confirm", path])
            .status
            .success(),
        "both modes"
    );
    let o = run(&["bluefile", "--json", path, path]);
    assert!(!o.status.success(), "two files for --json");
    assert!(stderr(&o).contains("one manifest"), "{}", stderr(&o));
}

/// A package directory for the lock tests, holding only a Bluefile.
fn lockable(name: &str, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("blue-cli-test-lock-{name}"));
    let _ = std::fs::remove_file(dir.join("Bluefile.lock"));
    std::fs::create_dir_all(&dir).expect("create package dir");
    std::fs::write(dir.join("Bluefile"), src).expect("write Bluefile");
    std::fs::write(dir.join("lockme.b"), "use(\"kazu\")\n").expect("write source");
    dir
}

fn confirm(dir: &std::path::Path) -> Output {
    run(&[
        "bluefile",
        "--confirm",
        dir.join("Bluefile").to_str().unwrap(),
    ])
}

const LOCKABLE: &str = "package(\"lockme\", \"1.0.0\")\nneeds(\"kazu\", \"^0.1\")\n";

/// `blue lock` writes what `--confirm` accepts, and what it writes is the
/// `--json` manifest plus the hash. No `source`, so nix is never started.
#[test]
fn lock_writes_a_lock_that_confirm_accepts() {
    let dir = lockable("fresh", LOCKABLE);
    let o = run(&["lock", dir.to_str().unwrap()]);
    assert!(o.status.success(), "{}", stderr(&o));

    let lock: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("Bluefile.lock")).expect("the lock was written"),
    )
    .expect("the lock is JSON");
    assert_eq!(lock["schema"], 1);
    assert_eq!(lock["sources"], serde_json::json!({}));
    assert!(lock["bluefile_b3"].as_str().unwrap().starts_with("b3:"));
    let json = run(&["bluefile", "--json", dir.join("Bluefile").to_str().unwrap()]);
    let manifest: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json");
    assert_eq!(
        lock["manifest"], manifest,
        "the lock's manifest IS --json's"
    );

    let c = confirm(&dir);
    assert!(c.status.success(), "{}", stderr(&c));
    assert!(
        stdout(&c).contains("\"status\":\"fresh\""),
        "{}",
        stdout(&c)
    );
}

/// **P1's second red run, at the CLI.** Zero the recorded hash by hand and
/// `--confirm` exits non-zero, naming why.
#[test]
fn confirm_fails_on_a_zeroed_hash() {
    let dir = lockable("zeroed", LOCKABLE);
    assert!(run(&["lock", dir.to_str().unwrap()]).status.success());
    let path = dir.join("Bluefile.lock");
    let mut lock: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    lock["bluefile_b3"] = serde_json::Value::from(String::from("b3:") + &"0".repeat(64));
    std::fs::write(&path, lock.to_string()).unwrap();

    let c = confirm(&dir);
    assert!(!c.status.success(), "a zeroed hash must not confirm");
    let line: serde_json::Value = serde_json::from_slice(&c.stdout).expect("json line");
    assert_eq!(line["status"], "stale");
    assert_eq!(line["reason"]["kind"], "hash");
    assert!(stderr(&c).contains("blue lock"), "{}", stderr(&c));
}

/// Edit the Bluefile without relocking: stale. Relock: fresh.
#[test]
fn confirm_fails_until_an_edited_bluefile_is_relocked() {
    let dir = lockable("edited", LOCKABLE);
    assert!(run(&["lock", dir.to_str().unwrap()]).status.success());
    std::fs::write(
        dir.join("Bluefile"),
        String::from(LOCKABLE) + "tool(\"jq\")\n",
    )
    .unwrap();
    assert!(
        !confirm(&dir).status.success(),
        "an edited Bluefile is stale"
    );
    assert!(run(&["lock", dir.to_str().unwrap()]).status.success());
    assert!(confirm(&dir).status.success(), "relocked is fresh");
}

#[test]
fn confirm_fails_when_there_is_no_lock() {
    let dir = lockable("missing", LOCKABLE);
    let c = confirm(&dir);
    assert!(!c.status.success());
    assert!(
        stdout(&c).contains("\"kind\":\"missing\""),
        "{}",
        stdout(&c)
    );
}

/// **Every committed bidama lock is fresh** — the same check the
/// `bidama-locks-fresh` flake check runs, from `cargo test`, over the real
/// distribution. Anti-vacuity: one `fresh` line per package, at least 21.
#[test]
fn every_bidama_lock_is_confirmed_fresh() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bidamas");
    let mut manifests: Vec<String> = std::fs::read_dir(&root)
        .expect("bidamas/")
        .filter_map(Result::ok)
        .map(|e| e.path().join("Bluefile"))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    manifests.sort();
    let mut args = vec!["bluefile", "--confirm"];
    args.extend(manifests.iter().map(String::as_str));
    let o = run(&args);
    assert!(o.status.success(), "stale bidama locks:\n{}", stderr(&o));
    let fresh = stdout(&o).matches("\"status\":\"fresh\"").count();
    let locks = std::fs::read_dir(&root)
        .expect("bidamas/")
        .filter_map(Result::ok)
        .filter(|e| e.path().join("Bluefile.lock").is_file())
        .count();
    assert_eq!(fresh, manifests.len());
    assert_eq!(
        fresh, locks,
        "{fresh} bidama locks confirmed of {locks} on disk"
    );
}

// ---------------------------------------------------------------------------
// blue compiles only canonical source (2026-09-27)
//
// "I want bluelang to not compile anything not formatted correctly", kept
// transparent: a file blue can write is formatted in place and compiled; one it
// cannot is refused. `blue_lang_pkg::canonical` holds the rule.
// ---------------------------------------------------------------------------

fn fresh(name: &str, src: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("blue-cli-test-{name}.b"));
    // A previous run may have left it read-only; a directory entry can still
    // be removed.
    let _ = std::fs::remove_file(&p);
    std::fs::write(&p, src).expect("write fixture");
    p
}

#[test]
fn run_formats_a_messy_writable_file_in_place_and_runs_it() {
    let f = fresh("canon-run-messy", "x   =   1+2\nx   *   2\n");
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "6");
    assert!(
        stderr(&o).contains(&format!("blue: formatted {}", f.display())),
        "one line saying so: {}",
        stderr(&o)
    );
    assert_eq!(
        std::fs::read_to_string(&f).expect("read back"),
        "x = 1 + 2\nx * 2\n"
    );
    // And a canonical file is compiled without a word.
    let again = run(&["run", f.to_str().unwrap()]);
    assert!(!stderr(&again).contains("formatted"), "{}", stderr(&again));
}

/// **A test never writes** (2026-10-23, R3 in docs/COMPOUNDING.md): `blue
/// test` refuses a messy file naming the command, and leaves it as it was.
/// Red run: `admit_with` made to skip the judge (the old rewrite path), and
/// the file came back formatted.
#[test]
fn test_refuses_a_messy_file_under_test_and_never_writes_it() {
    let messy = "test   \"adds\"\n  assert 1+1 == 2\nend\n";
    let f = fresh("canon-test-messy", messy);
    let o = run(&["test", f.to_str().unwrap()]);
    assert!(!o.status.success(), "a messy file must not test");
    assert!(
        stderr(&o).contains(&format!("run blue fmt --write {}", f.display())),
        "{}",
        stderr(&o)
    );
    assert_eq!(std::fs::read_to_string(&f).expect("read back"), messy);
    let o = run_env(
        &["test", f.to_str().unwrap()],
        &[("BLUE_LAYOUT", "rewrite")],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(&f).expect("read back"),
        "test \"adds\"\n  assert 1 + 1 == 2\nend\n"
    );
}

#[test]
fn run_refuses_a_read_only_messy_file_and_leaves_it_alone() {
    let messy = "x   =   1+2\nx\n";
    let f = fresh("canon-run-readonly", messy);
    let mut perm = std::fs::metadata(&f).expect("meta").permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&f, perm).expect("chmod");
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(
        !o.status.success(),
        "a read-only messy file must not compile"
    );
    assert!(
        stderr(&o).contains(&format!(
            "{} is not formatted; run blue fmt --write {}",
            f.display(),
            f.display()
        )),
        "{}",
        stderr(&o)
    );
    assert!(stdout(&o).is_empty(), "nothing ran: {}", stdout(&o));
    assert_eq!(std::fs::read_to_string(&f).expect("read back"), messy);
}

#[test]
fn every_door_does_with_a_messy_entry_what_the_door_table_says() {
    use blue_lang_check::evolution::{CompileDoor, Door, Layout};
    let messy = "def f()\n  1\nend\n\nx   =   f\nx\n";
    for door in Door::ALL {
        for switch in [None, Some("judge"), Some("rewrite")] {
            let name = format!("door-{}-{}", door.verb(), switch.unwrap_or("unset"));
            let f = fresh(&name, messy);
            let file = f.to_str().expect("utf-8 path");
            let payload = std::env::temp_dir().join(format!("blue-cli-test-{name}.payload"));
            let payload = payload.to_str().expect("utf-8 path");
            let args: Vec<&str> = match door {
                Door::Compile(CompileDoor::Trace) => vec!["trace", "f", file],
                Door::Compile(CompileDoor::Bundle) => vec!["bundle", file, "-o", payload],
                _ => vec![door.verb(), file],
            };
            let env: Vec<(&str, &str)> = switch.map(|v| ("BLUE_LAYOUT", v)).into_iter().collect();
            let o = run_env(&args, &env);
            let said = format!("{}{}", stdout(&o), stderr(&o));
            let layout = door
                .layout()
                .map(|own| Layout::parse(switch).expect("a layout").unwrap_or(own));
            let written = std::fs::read_to_string(&f).expect("read back") != messy;
            assert_eq!(
                written,
                layout == Some(Layout::Rewrite),
                "blue {} with BLUE_LAYOUT={switch:?} against its row {layout:?}: {said}",
                door.verb()
            );
            let told = match layout {
                Some(Layout::Rewrite) => said.contains("blue: formatted"),
                Some(Layout::Judge) => said.contains("is not formatted"),
                None => said.contains("B0024"),
            };
            assert!(
                told,
                "blue {} with BLUE_LAYOUT={switch:?} did not say what it did: {said}",
                door.verb()
            );
        }
    }
}

#[test]
fn the_door_docs_say_what_the_door_table_says() {
    let collapse = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let doors = collapse(&blue_lang_check::evolution::compile_doors());
    for doc in ["docs/CANONICAL-FORMS.md", "docs/COMPOUNDING.md"] {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(doc),
        )
        .expect("the doc is read");
        assert!(
            collapse(&text).contains(&doors),
            "{doc} does not say what the door table says:\n{doors}"
        );
    }
}

/// **A dependency is compiled as written, and never written** (2026-10-23,
/// R1 and R3 in docs/COMPOUNDING.md): its form is its producer's. `blue
/// test` and `blue check` through it leave it byte for byte. The importer
/// judging it is `BLUE_FORM=all`; formatting it in place is that plus
/// `BLUE_LAYOUT=rewrite`. Red run: the loader door put back on `admit` (the
/// entry's judge), and `blue check` refused the package.
#[test]
fn a_messy_writable_package_loaded_by_use_is_compiled_as_written() {
    let root = std::env::temp_dir().join("blue-cli-test-canon-dist");
    let pkg = root.join("canonpkg");
    std::fs::create_dir_all(&pkg).expect("mkdir");
    let file = pkg.join("canonpkg.b");
    let messy = "def twice(x)\n        x*2\nend\n";
    std::fs::write(&file, messy).expect("write pkg");
    let entry = fresh(
        "canon-pkg-entry",
        "use(\"canonpkg\", [:twice])\n\ntest \"twice\"\n  assert twice(21) == 42\nend\n",
    );
    let dist = [("BLUE_PATH", root.to_str().unwrap())];
    for door in ["run", "test", "check"] {
        let o = run_env(&[door, entry.to_str().unwrap()], &dist);
        assert!(o.status.success(), "{door}: {}", stderr(&o));
        assert_eq!(
            std::fs::read_to_string(&file).expect("read back"),
            messy,
            "{door} wrote the dependency"
        );
    }
    let o = run_env(
        &["check", entry.to_str().unwrap()],
        &[dist[0], ("BLUE_FORM", "all")],
    );
    assert!(!o.status.success(), "the importer judges under all");
    assert!(
        stderr(&o).contains("run blue fmt --write"),
        "{}",
        stderr(&o)
    );
    assert_eq!(std::fs::read_to_string(&file).expect("read back"), messy);
    let o = run_env(
        &["run", entry.to_str().unwrap()],
        &[dist[0], ("BLUE_FORM", "all"), ("BLUE_LAYOUT", "rewrite")],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(&file).expect("read back"),
        "def twice(x)\n  x * 2\nend\n"
    );
}

#[test]
fn a_file_the_formatter_refuses_is_a_compile_error_naming_the_line() {
    let src = "y = 1\nx = # a comment with no line of its own\n  5\nx\n";
    let f = fresh("canon-unplaceable", src);
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(!o.status.success(), "it must not compile");
    assert!(stderr(&o).contains("cannot be formatted"), "{}", stderr(&o));
    assert!(stderr(&o).contains("line(s) 2"), "{}", stderr(&o));
    assert!(stdout(&o).is_empty(), "nothing ran: {}", stdout(&o));
    assert_eq!(std::fs::read_to_string(&f).expect("read back"), src);
}

// ---------------------------------------------------------------------------
// Execution bounds: `max_call_depth` and `max_steps`.
//
// Measured at blue 0.0.49 (gap G6): a non-tail recursion 6,000
// deep aborted the process — `fatal runtime error: stack overflow`, rc 134 —
// and `try` could not catch it; a loop with no exit ran until killed.

const DEEP: &str = "def f(n)\n  if n == 0\n    0\n  else\n    1 + f(n - 1)\n  end\nend\n";

/// Ten times the depth that used to abort, on the shipped bounds.
#[test]
fn a_deep_recursion_completes_on_the_default_bounds() {
    let f = write("deep-default", &format!("{DEEP}f(60000)"));
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "60000");
}

/// **`max_call_depth` is read from the deployed YAML, end to end**, and the
/// refusal names the configured bound and the function.
///
/// Red run: with the `set_execution_bounds` call removed from `dispatch`, the
/// run used the 100k default and printed `500` with exit 0, failing the status
/// assertion. Restored.
#[test]
fn max_call_depth_is_read_from_the_deployed_yaml() {
    let f = write("deep-bounded", &format!("{DEEP}f(500)"));
    assert!(
        run(&["run", f.to_str().unwrap()]).status.success(),
        "precondition: the DEFAULT bound runs this program"
    );
    // Only the key under test: the other bounds come from the prescribed tier
    // the file is overlaid on, so a YAML deployed before a key existed keeps
    // working.
    let cfg = write_at("cfg-call-depth.yaml", "max_call_depth: 100\n");
    let o = run_env(
        &["run", f.to_str().unwrap()],
        &[("BLUE_CONFIG", cfg.to_str().unwrap())],
    );
    assert!(
        !o.status.success(),
        "depth 500 under a bound of 100: {}",
        stdout(&o)
    );
    assert!(
        stderr(&o).contains("call depth budget of 100 exceeded in `f`"),
        "the error must name the configured bound and the function: {}",
        stderr(&o)
    );
}

/// **`max_steps` is read from the deployed YAML**: a loop with no exit ends in
/// a typed error naming the function, at the configured bound rather than the
/// shipped one.
#[test]
fn max_steps_is_read_from_the_deployed_yaml() {
    let f = write("spin-bounded", "def spin(n)\n  spin(n + 1)\nend\nspin(0)");
    let cfg = write_at("cfg-steps.yaml", "max_steps: 100000\n");
    let o = run_env(
        &["run", f.to_str().unwrap()],
        &[("BLUE_CONFIG", cfg.to_str().unwrap())],
    );
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("fuel budget of 100000 exceeded in `spin`"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn config_show_prints_the_execution_bounds() {
    let out = stdout(&run(&["config", "default"]));
    assert!(out.contains("max_call_depth: 100000"), "{out}");
    assert!(out.contains("max_steps: null"), "{out}");
    assert!(out.contains("max_alloc_bytes: null"), "{out}");
    assert!(out.contains("guest_max_alloc_bytes: 1073741824"), "{out}");
}

/// Builds tens of megabytes of `[x, x]` pairs and answers how many.
const PAIRS: &str = "length(map((x) -> [x, x], range(0, 20000)))";

/// **`max_alloc_bytes` is read from the deployed YAML**: a run that holds
/// more ends in a clean `memory-exhausted` error naming the bound, exit 1,
/// never an abort.
///
/// Red run (2026-10-30): with `BlueConfig::execution_bounds` passing
/// `max_alloc_bytes: None`, the run printed `20000` and exited 0.
#[test]
fn max_alloc_bytes_is_read_from_the_deployed_yaml() {
    let f = write("alloc-bounded", PAIRS);
    let cfg = write_at("cfg-alloc.yaml", "max_alloc_bytes: 1048576\n");
    let o = run_env(
        &["run", f.to_str().unwrap()],
        &[("BLUE_CONFIG", cfg.to_str().unwrap())],
    );
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("fatal memory-exhausted: live-byte budget of 1048576 exceeded"),
        "{}",
        stderr(&o)
    );
}

/// **A run is not held to the bound that holds a session**, and the shipped
/// default holds a run to nothing: the same program a session refuses at
/// `guest_max_alloc_bytes` runs to its answer under `blue run`.
///
/// Red run (2026-10-30): with `pipeline::evaluate_held` reading
/// `guest_max_alloc_bytes`, the run failed with ``live-byte budget of 1048576
/// exceeded``.
#[test]
fn a_run_is_not_held_to_the_guest_bound() {
    let f = write("alloc-default", PAIRS);
    let cfg = write_at("cfg-guest-alloc.yaml", "guest_max_alloc_bytes: 1048576\n");
    let env = [("BLUE_CONFIG", cfg.to_str().unwrap())];
    let evaluated = run_env(&["eval", PAIRS], &env);
    assert!(
        !evaluated.status.success()
            && stderr(&evaluated)
                .contains("memory-exhausted: live-byte budget of 1048576 exceeded"),
        "precondition: the session refuses it: {}",
        stderr(&evaluated)
    );
    let ran = run_env(&["run", f.to_str().unwrap()], &env);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert_eq!(stdout(&ran).trim(), "20000");
    let shipped = run(&["run", f.to_str().unwrap()]);
    assert!(shipped.status.success(), "{}", stderr(&shipped));
    assert_eq!(stdout(&shipped).trim(), "20000");
}

/// **A supervised process past `max_alloc_bytes` exits a runaway its
/// supervisor restarts, and writes its crash trace**; the root that spawned
/// it, held to the same bound on its own account, answers.
#[test]
fn a_supervised_process_past_max_alloc_bytes_writes_its_trace() {
    let dir = std::env::temp_dir().join("blue-cli-test-alloc-traces");
    let _ = std::fs::remove_dir_all(&dir);
    let f = write(
        "alloc-supervised",
        "def hog(n)\n  length(map((x) -> [x, x], range(0, n)))\nend\n\nsup = supervisor(:one_for_one, [[hog, [20000]]], 1)\ns = monitor(sup)\nreceive([:down, s, :_, :_])\n",
    );
    let cfg = write_at("cfg-alloc-supervised.yaml", "max_alloc_bytes: 1048576\n");
    let o = run_env(
        &["run", f.to_str().unwrap()],
        &[
            ("BLUE_CONFIG", cfg.to_str().unwrap()),
            ("BLUE_TRACE_DIR", dir.to_str().unwrap()),
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains(":gave_up"), "{}", stdout(&o));
    assert!(
        stderr(&o).contains("memory-exhausted: live-byte budget of 1048576 exceeded"),
        "{}",
        stderr(&o)
    );
    let traces: Vec<String> = std::fs::read_dir(&dir)
        .expect("the trace directory")
        .filter_map(|e| std::fs::read_to_string(e.ok()?.path()).ok())
        .collect();
    assert!(
        traces
            .iter()
            .any(|t| t.contains("runaway") && t.contains("memory-exhausted")),
        "{traces:?}"
    );
}

/// **A run longer than 50M steps completes under the default config.**
///
/// Long runs are behaviour blue has always had (simulations, tools on nodes),
/// so the step bound must not be on by default. The same program is first
/// shown to exceed 50M steps — refused under `max_steps: 50000000` — so the
/// default passing is evidence about the default, not about a short program.
///
/// Red run, recorded 2026-09-30: against the 50M default shipped in `345f922`
/// the default run failed with ``fuel budget of 50000000 exceeded in `count` ``.
#[test]
fn a_run_past_fifty_million_steps_completes_under_the_default_config() {
    let f = write(
        "long-run",
        "def count(n)\n  if n == 0\n    :done\n  else\n    count(n - 1)\n  end\nend\ncount(8000000)",
    );
    let cfg = write_at("cfg-50m.yaml", "max_steps: 50000000\n");
    let bounded = run_env(
        &["run", f.to_str().unwrap()],
        &[("BLUE_CONFIG", cfg.to_str().unwrap())],
    );
    assert!(
        stderr(&bounded).contains("fuel budget of 50000000 exceeded in `count`"),
        "precondition: the program runs past 50M steps: {}",
        stderr(&bounded)
    );
    let o = run(&["run", f.to_str().unwrap()]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(stdout(&o).trim(), ":done");
}

/// **A dependency's form rules are its producer's** (R1, R2 in
/// docs/COMPOUNDING.md). A canonical package whose `use` comes after its
/// definitions (B0015, a rule promoted after much code was written) still
/// loads for its importer, whose own check and tests pass; the producer's
/// own check holds it, and `BLUE_FORM=all` judges it as the importer did
/// before. Red run: `FormJudge::reports` answering true for every file, and
/// the importer's check failed on the dependency's B0015.
#[test]
fn a_dependencys_form_rules_do_not_fail_its_importer() {
    let root = std::env::temp_dir().join(format!("blue-cli-test-form-dist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (name, needs, src) in [
        ("fda", "", "def one()\n  1\nend\n"),
        (
            "fdb",
            "needs(\"fda\", \"^0.1\")\n",
            "def two()\n  fda::one + fda::one\nend\n\nuse(\"fda\")\n",
        ),
    ] {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("Bluefile"),
            format!("package(\"{name}\", \"0.1.0\")\n{needs}"),
        )
        .expect("bluefile");
        std::fs::write(dir.join(format!("{name}.b")), src).expect("src");
    }
    let entry = fresh(
        "form-entry",
        "use(\"fdb\", [:two])\n\ntest \"two\"\n  assert two == 2\nend\n",
    );
    let dist = ("BLUE_PATH", root.to_str().unwrap());
    let own = run_env(
        &["check", root.join("fdb/fdb.b").to_str().unwrap()],
        &[dist],
    );
    assert!(
        !own.status.success(),
        "the producer's own check holds B0015"
    );
    assert!(stderr(&own).contains("B0015"), "{}", stderr(&own));
    for door in ["check", "test"] {
        let o = run_env(&[door, entry.to_str().unwrap()], &[dist]);
        assert!(o.status.success(), "{door}: {}", stderr(&o));
    }
    let all = run_env(
        &["check", entry.to_str().unwrap()],
        &[dist, ("BLUE_FORM", "all")],
    );
    assert!(!all.status.success(), "the importer judges under all");
    assert!(stderr(&all).contains("B0015"), "{}", stderr(&all));
}

fn names_both_readings(text: &str, x: &str, f: &str) -> bool {
    text.contains("error[B0028]")
        && text.contains(&format!("`{f}({x}, …)`"))
        && text.contains(&format!("`({x}.{f})(…)`"))
}

#[test]
fn a_send_is_refused_in_every_door_naming_both_readings() {
    let src = "x = \"a\"\nwrite_stdout(x.concat(\"b\"))\n";
    let entry = fresh("send-entry", src);
    let path = entry.to_str().unwrap();
    for door in [
        vec!["check", path],
        vec!["run", path],
        vec!["test", path],
        vec!["fmt", "--write", path],
        vec!["check", "--fix", path],
    ] {
        let o = run(&door);
        assert!(!o.status.success(), "{door:?} must refuse");
        let said = format!("{}{}", stdout(&o), stderr(&o));
        assert!(
            names_both_readings(&said, "x", "concat"),
            "{door:?}: {said}"
        );
        assert_eq!(
            std::fs::read_to_string(&entry).expect("read back"),
            src,
            "{door:?} wrote it"
        );
    }
    let o = run(&["eval", "x = \"a\"\nx.concat(\"b\")"]);
    assert!(!o.status.success(), "eval must refuse: {}", stdout(&o));
    assert!(
        names_both_readings(&stderr(&o), "x", "concat"),
        "{}",
        stderr(&o)
    );
    let o = run(&["eval", "x = \"a\"\n(x.concat)(\"b\")"]);
    assert!(!o.status.success(), "a string has no field `concat`");
    let o = run(&[
        "eval",
        "r = {run: (n) -> n + 1}\n[(r.run)(2), concat(\"a\", \"b\")]",
    ]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "[3, \"ab\"]");

    let root = std::env::temp_dir().join(format!("blue-cli-test-send-dist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let pkg = root.join("sendpkg");
    std::fs::create_dir_all(&pkg).expect("mkdir");
    let dep = "def twice(s)\n  s.concat(s)\nend\n";
    std::fs::write(pkg.join("sendpkg.b"), dep).expect("write pkg");
    let user = fresh(
        "send-user",
        "use(\"sendpkg\", [:twice])\n\ntest \"twice\"\n  assert twice(\"ab\") == \"abab\"\nend\n\nwrite_stdout(twice(\"ab\"))\n",
    );
    let dist = [("BLUE_PATH", root.to_str().unwrap())];
    for door in ["run", "test", "check"] {
        let o = run_env(&[door, user.to_str().unwrap()], &dist);
        assert!(
            !o.status.success(),
            "{door} ran the dependency's send: {}",
            stdout(&o)
        );
        assert!(
            names_both_readings(&stderr(&o), "s", "concat"),
            "{door}: {}",
            stderr(&o)
        );
        assert_eq!(
            std::fs::read_to_string(pkg.join("sendpkg.b")).expect("read back"),
            dep,
            "{door} wrote the dependency"
        );
    }
}
