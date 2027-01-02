//! **Every rule in the registry fires on its witness, through the pipeline.**
//!
//! Each `blue_lang_check::RULES` row carries a `witness`: a program that
//! violates that rule and nothing else. This runs each one through the same
//! check stage `blue run`, `blue test` and `blue check` use, and fails unless
//! the diagnostics that come out are exactly that one code. So:
//!
//! - a row cannot be added without a program proving it can fire;
//! - a rule whose implementation stops firing turns its own row red;
//! - a witness that trips a SECOND rule is caught, which keeps each witness a
//!   precise example for `blue explain`.
//!
//! B0006 (syntax) has no tree to check, so its witness goes through
//! `pipeline::syntax_diagnostic`, the door `blue check` reports it from.
//!
//! Every witness sees the full interpreter's surface (`docs::NAMES`) in
//! every feature set: built without `sys`, the words that layer binds are
//! declared beside the witness in a `blue-host.json`, as a host declares its
//! own. Red run (2026-10-31), `cargo test -p blue-lang-runtime` without
//! `sys` before that: `B0064: expected [B0064], got [B0001, B0064]`, since
//! its witness calls `write_file`.
//!
//! Red run (2026-09-29): `check_names` removed from `check_stage` — the
//! B0001 and B0002 rows fail with `B0001: expected [B0001], got []`.

use blue_lang_check::{Code, Severity, RULES};
use blue_lang_runtime::pipeline::{check_entry, run, syntax_diagnostic, Checking, RunError};
use blue_lang_runtime::uses::{Entry, Loader};

/// The witness's bidamas, in memory, and the schema table of the frontend
/// a data-law witness is a view of.
struct Imports(
    &'static [(&'static str, &'static str)],
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

impl Loader for Imports {
    fn kept(&self, _entry: &std::path::Path) -> bool {
        self.3 == Some("kept")
    }

    /// A rule that judges a project point has its witness checked as the
    /// program of that row: `generator`, `service`, or a `binding` service.
    fn roles(&self, _entry: &std::path::Path) -> Vec<blue_lang_runtime::uses::Role> {
        blue_lang_runtime::uses::Role::named(self.3.unwrap_or(""), "witness")
    }

    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, src)| vec![(format!("{n}.b"), (*src).to_string())])
            .ok_or_else(|| format!("no bidama named \"{name}\""))
    }

    /// A witness that is a bidama's own source is locked with every bidama it
    /// `use`s, save one that stands beside its own Bluefile: B0019's.
    fn needs(
        &self,
        package: &str,
        _entry_dir: Option<&std::path::Path>,
    ) -> Option<std::collections::BTreeSet<String>> {
        let unlocked = |r: &blue_lang_check::Rule| {
            r.bluefile.is_some() && r.package == self.2 && r.imports == self.0
        };
        if self.2 == Some(package) && !RULES.iter().any(unlocked) {
            return Some(self.0.iter().map(|(n, _)| (*n).to_string()).collect());
        }
        Some(std::collections::BTreeSet::new())
    }

    /// Every witness bidama is at 0.1.1: B0021's `legacy_names("0.1.1", …)`
    /// is in its window, and B0022's `legacy_names("9.0.0", …)` is not.
    fn version(&self, _package: &str, _entry_dir: Option<&std::path::Path>) -> Option<String> {
        Some("0.1.1".to_string())
    }

    /// A name no witness bidama is, whose last segment one witness level
    /// is, moved there at 0.1.1: B0074's `kid` is `tree/kid`.
    fn moved(&self, name: &str) -> Option<blue_lang_runtime::uses::PackageMove> {
        if self.0.iter().any(|(n, _)| *n == name) {
            return None;
        }
        let tail = format!("/{name}");
        let (new, _) = self.0.iter().find(|(n, _)| n.ends_with(&tail))?;
        Some(blue_lang_runtime::uses::PackageMove {
            old: name.to_string(),
            new: (*new).to_string(),
            since: "0.1.1".to_string(),
            version: Some("0.1.1".to_string()),
        })
    }

    /// A rule that judges a bidama's own file has its witness checked as
    /// that bidama's source.
    fn entry_package(&self, _path: &std::path::Path) -> Option<String> {
        self.2.map(str::to_string)
    }

    fn frontend(&self, _entry: &std::path::Path) -> Option<blue_lang_runtime::uses::Frontend> {
        self.1.map(|t| blue_lang_runtime::uses::Frontend {
            table: Some(("schema.table".to_string(), t.to_string())),
            view: true,
        })
    }
}

fn codes_with(src: &str, imports: &'static [(&'static str, &'static str)]) -> Vec<Code> {
    codes_in(src, imports, None, None)
}

/// The words of the full interpreter (`docs::NAMES`, the surface every
/// witness is written against and `blue explain` shows) that this build
/// does not bind: the `sys` layer, when the crate is built without it.
fn host_words() -> Vec<&'static blue_lang_runtime::docs::NameDoc> {
    let interp = blue_lang_runtime::interpreter(&mut ());
    blue_lang_runtime::docs::NAMES
        .iter()
        .filter(|d| interp.resolve_head(d.name).is_none())
        .collect()
}

fn host_surface() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| {
        let words = host_words();
        let params: Vec<Vec<String>> = words
            .iter()
            .map(|d| blue_lang_check::contracts::parameters(d.signature).unwrap_or_default())
            .collect();
        let params: Vec<Vec<&str>> = params
            .iter()
            .map(|p| p.iter().map(String::as_str).collect())
            .collect();
        blue_lang_runtime::host_surface::render(
            words
                .iter()
                .zip(&params)
                .map(|(d, p)| (d.name, p.as_slice(), p.len(), d.doc)),
        )
    })
}

/// A directory whose `blue-host.json` declares [`host_words`], as a host
/// that supplies them declares its own, removed when dropped: a witness
/// checked there sees the surface it was written against in every feature
/// set.
struct FullSurface(std::path::PathBuf);

impl FullSurface {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("blue-rules-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        std::fs::write(
            dir.join(blue_lang_runtime::host_surface::FILE),
            host_surface(),
        )
        .expect("the host surface is written");
        Self(dir)
    }
}

impl Drop for FullSurface {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn codes_in(
    src: &str,
    imports: &'static [(&'static str, &'static str)],
    frontend: Option<&'static str>,
    package: Option<&'static str>,
) -> Vec<Code> {
    quiet(codes_as(src, imports, frontend, package, None), None)
}

/// The codes without the rules still being ratcheted in that fire on what a
/// witness of another rule writes (B0090, B0091, and B0098 on a literal
/// environment read), unless `keep` names one: they fire into the census, so
/// a witness of another rule would never be the only code it shows.
fn quiet(codes: Vec<Code>, keep: Option<Code>) -> Vec<Code> {
    codes
        .into_iter()
        .filter(|c| !matches!(c, Code::B0090 | Code::B0091 | Code::B0098) || Some(*c) == keep)
        .collect()
}

fn codes_as(
    src: &str,
    imports: &'static [(&'static str, &'static str)],
    frontend: Option<&'static str>,
    package: Option<&'static str>,
    role: Option<&'static str>,
) -> Vec<Code> {
    diagnostics_as(src, imports, frontend, package, role)
        .unwrap_or_else(|e| panic!("{src:?}: {e}"))
        .iter()
        .map(|d| d.code)
        .collect()
}

fn diagnostics_as(
    src: &str,
    imports: &'static [(&'static str, &'static str)],
    frontend: Option<&'static str>,
    package: Option<&'static str>,
    role: Option<&'static str>,
) -> Result<Vec<blue_lang_check::Diagnostic>, RunError> {
    if let Some(d) = syntax_diagnostic(src) {
        return Ok(vec![d]);
    }
    let surface = FullSurface::new();
    let path = surface
        .0
        .join(package.map_or_else(|| "witness.b".to_string(), |p| format!("{p}.b")));
    let checked = check_entry(
        Entry {
            path: Some(&path),
            text: src,
        },
        &Imports(imports, frontend, package, role),
        None,
        Checking::WithTests,
    )?;
    // A rule still being ratcheted in is computed and not enforced: its
    // witness fires into `census`.
    Ok(checked
        .outcome
        .diagnostics
        .iter()
        .chain(&checked.outcome.census)
        .cloned()
        .chain(blue_lang_runtime::pipeline::form_diagnostics(src))
        .collect())
}

fn codes_of(src: &str) -> Vec<Code> {
    codes_with(src, &[])
}

#[test]
fn every_rule_fires_on_its_witness_and_only_it() {
    let mut failures = Vec::new();
    for r in RULES {
        let got = quiet(
            codes_as(r.witness, r.imports, r.frontend, r.package, r.role),
            Some(r.code),
        );
        if got != vec![r.code] {
            failures.push(format!("{}: expected [{}], got {got:?}", r.code, r.code));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_witness_sees_the_sys_words_as_the_host_s_only_where_the_build_lacks_them() {
    let words: Vec<&str> = host_words().iter().map(|d| d.name).collect();
    for word in ["write_file", "read_file", "exec_capture"] {
        assert_eq!(
            words.contains(&word),
            !blue_lang_runtime::HOST,
            "{word} in {words:?}"
        );
    }
    assert!(host_surface().contains("\"write_file\"") != blue_lang_runtime::HOST);
}

/// Anti-vacuity for the test above: a program that breaks no rule produces
/// nothing, so "exactly one code" is the witness's doing.
#[test]
fn a_clean_program_produces_no_diagnostic() {
    let src = "# waive B0002: the callback shape is fixed\ndef on(event, ctx)\n  event\nend\n\n\
               def add(a: Int, b: Int) -> Int\n  a + b\nend\n\n\
               test \"adds\"\n  assert add(1, 2) == 3\nend\n";
    assert_eq!(codes_of(src), Vec::<Code>::new());
}

/// **The motivating case: a typo in a function that never runs stops
/// `blue run`.** Before the name pass it ran green, and failed only when the
/// branch was finally taken.
///
/// Red run (2026-09-29): `check_names` removed from `check_stage`:
/// `a typo in a dead function must stop the run: Ok(Run { value: Int(1),
/// visited: 0, typed_decls: 0, seams: 0 })`.
#[test]
fn a_typo_in_a_dead_function_stops_the_run() {
    let r = run("def f(xs)\n  lenght(xs)\nend\n\n1\n");
    match r {
        Err(RunError::Types(errors)) => {
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(
                errors[0],
                "<anonymous>:2:3: error[B0001]: unbound name `lenght`\n  \
                 help: did you mean `length` (builtin)?"
            );
        }
        other => panic!("a typo in a dead function must stop the run: {other:?}"),
    }
}

/// A warning is reported and does not stop the pipeline.
#[test]
fn a_warning_does_not_stop_the_run() {
    assert!(run("def f(x, unused)\n  x\nend\n\nf(1, 2)\n").is_ok());
    assert_eq!(Code::B0002.severity(), Severity::Warning);
}

/// Every diagnostic in a file comes out of ONE check, not the first only.
#[test]
fn every_diagnostic_is_reported_in_one_pass() {
    let src = "def f()\n  aa()\nend\n\ndef g()\n  bb()\nend\n\ndef h(x: Int) -> Str\n  x\nend\n";
    let got = codes_of(src);
    assert_eq!(got, vec![Code::B0001, Code::B0001, Code::B0003], "{got:?}");
}

/// **A name a builtin macro defines is bound.** `defflow(slug, …)` expands to
/// `(define slug …)`; the check stage expands top-level builtin macro calls to
/// see it. Found by the examples corpus (`examples/08_tatara_forms.b`, five
/// false positives) the day it landed.
///
/// Red run (2026-09-29): the expansion loop in `pipeline::program_names`
/// skipped — `left: [B0001, B0001]`.
#[test]
fn a_name_a_builtin_macro_defines_is_bound() {
    let src = "defflow(slug, trim, downcase)\n\nslug(\" A \")\n\n\
               defsm(door, :initial, :closed, :transitions, [%i[closed open opened]])\n\ndoor(:current)\n";
    assert_eq!(codes_of(src), Vec::<Code>::new());
}

/// **A waiver cannot silence a rule that guards meaning, and a waiver that
/// silences nothing is refused.** B0009 (two imports listing one name) is
/// not waivable: the program would have no one meaning. An unused waiver is
/// B0008, an error, and stops the run.
///
/// Red run (2026-09-29), `waivable` ignored in `waiver::collect`: the B0009
/// waiver is accepted and the check reports nothing (`[]`).
#[test]
fn a_waiver_on_an_unwaivable_rule_or_on_nothing_is_refused() {
    const P: &[(&str, &str)] = &[
        ("kagi_a", "def kagi()\n  1\nend\n"),
        ("kagi_b", "def kagi()\n  2\nend\n"),
    ];
    let src = "use(\"kagi_a\", [:kagi])\nuse(\"kagi_b\", [:kagi])\n\n# waive B0009: pick either\ndef f()\n  kagi()\nend\n";
    let got = codes_with(src, P);
    assert!(
        got.contains(&Code::B0007) && got.contains(&Code::B0009),
        "{got:?}"
    );

    let unused = "# waive B0002: nothing here is unused\ndef f(x)\n  x\nend\n\nf(1)\n";
    assert_eq!(codes_of(unused), vec![Code::B0008]);
    assert!(run(unused).is_err(), "an unused waiver stops the run");
}

#[test]
fn a_definition_the_evaluator_answers_first_stops_the_run_and_a_builtin_name_alone_does_not() {
    let refused = run("def apply()\n  1\nend\n\nx = apply\nto_s(x)\n");
    match refused {
        Err(RunError::Types(errors)) => {
            assert!(errors[0].contains("error[B0071]"), "{errors:?}");
        }
        other => panic!("a definition that never runs must stop the run: {other:?}"),
    }
    for name in [
        "list",
        "concat",
        "apply",
        "equal?",
        "mod",
        "join_lines",
        "unlines",
        "when",
        "try",
        "let",
        "lambda",
        "eval",
    ] {
        let src = format!("def {name}(a)\n  a\nend\n");
        assert_eq!(codes_of(&src), vec![Code::B0071], "{name}");
    }
    assert_eq!(codes_of("def line_break(a)\n  a\nend\n"), vec![Code::B0006]);
    let own = run("def size(xs)\n  99\nend\n\nsize([1, 2])\n").expect("an own definition wins");
    assert!(matches!(own.value, tatara_lisp_eval::Value::Int(99)));
    let waived = "# waive B0071: reached qualified\ndef apply(a)\n  a\nend\n";
    assert_eq!(codes_of(waived), Vec::<Code>::new());
    let stale = "# waive B0071: nothing here\ndef own(a)\n  a\nend\n";
    assert_eq!(codes_of(stale), vec![Code::B0008]);
}

#[test]
fn the_evaluator_name_rule_fires_exactly_on_the_names_a_definition_loses_to() {
    let probe = check_entry(
        Entry::anonymous("1\n"),
        &blue_lang_runtime::uses::NoLoader,
        None,
        Checking::Program,
    )
    .expect("checks");
    let mut names: Vec<String> = probe.names.all().map(|(_, b)| b.name.clone()).collect();
    names.extend(
        blue_lang_syntax::LOWERED_HEADS
            .iter()
            .map(ToString::to_string),
    );
    names.sort();
    names.dedup();
    let (mut measured, mut wrong) = (0, Vec::new());
    for name in &names {
        let src = format!("def {name}(zzq)\n  :mine\nend\n\n{name}(1)\n");
        let Ok(checked) = check_entry(
            Entry::anonymous(&src),
            &blue_lang_runtime::uses::NoLoader,
            None,
            Checking::Program,
        ) else {
            continue;
        };
        let lowered = checked.lowered();
        let defines = lowered.first().is_some_and(|f| {
            f.to_sexp()
                .to_string()
                .starts_with(&format!("(define (%root/{name} "))
        });
        if !defines {
            continue;
        }
        measured += 1;
        let call = lowered
            .last()
            .map(|f| f.to_sexp().to_string())
            .unwrap_or_default();
        let own_wins = call.starts_with(&format!("(%root/{name} "));
        let fires = checked
            .outcome
            .diagnostics
            .iter()
            .any(|d| d.code == Code::B0071);
        if fires == own_wins {
            wrong.push(format!("{name}: fires {fires}, {call}"));
        }
    }
    assert!(measured > 200, "only {measured} names measured");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const KAGI_HEAD: &str = "@moduledoc \"\"\"\nkagi asks the machine.\n\n    1 + 1 #=> 2\n\"\"\"\n\n@doc \"\"\"\nkagi runs `date`.\n\n    1 + 1 #=> 2\n\"\"\"\ndef kagi()\n  exec_capture(\"date\")\nend\n\n@doc \"\"\"\nask_kagi asks kagi.\n\n    1 + 1 #=> 2\n\"\"\"\ndef ask_kagi()\n  kagi\nend\n";

fn kagi_codes(tests: &str) -> Vec<Code> {
    codes_in(
        Box::leak(format!("{KAGI_HEAD}\n{tests}").into_boxed_str()),
        &[],
        None,
        Some("kagi"),
    )
}

/// **An integration point with no test of its kind is refused, and the test
/// of its kind discharges it, directly or through a caller.** A unit test that
/// reaches the point does not.
///
/// Red run (2026-11-13): `point_diagnostics` removed from the check stage:
/// `a unit test does not discharge an effect point: []`.
#[test]
fn an_effect_point_is_discharged_only_by_a_test_of_its_kind() {
    assert_eq!(
        kagi_codes("test \"kagi\"\n  assert kagi != nil\nend\n"),
        vec![Code::B0083],
        "a unit test does not discharge an effect point"
    );
    assert_eq!(
        kagi_codes(
            "test \"kagi\", {kind: :integration, allow: [:process]}\n  assert kagi != nil\nend\n"
        ),
        Vec::<Code>::new()
    );
    assert_eq!(
        kagi_codes(
            "test \"through its caller\", {kind: :e2e, allow: [:process]}\n  assert ask_kagi != nil\nend\n"
        ),
        Vec::<Code>::new()
    );
}

/// A script owes no integration test: the point rule judges a bidama's file.
#[test]
fn a_script_owes_no_integration_test() {
    assert_eq!(
        codes_of("def kagi()\n  exec_capture(\"date\")\nend\n"),
        Vec::<Code>::new()
    );
}

/// The ambient capabilities make no point: a unit test reaches the
/// filesystem, the environment and the clock without a fake.
#[test]
fn an_ambient_builtin_makes_no_point() {
    for word in ["read_file(\"x\")", "getenv(\"HOME\")", "now_rfc3339"] {
        let src = format!(
            "@moduledoc \"\"\"\nkagi reads.\n\n    1 + 1 #=> 2\n\"\"\"\n\n@doc \"\"\"\nkagi reads.\n\n    1 + 1 #=> 2\n\"\"\"\ndef kagi()\n  {word}\nend\n"
        );
        assert_eq!(
            codes_in(Box::leak(src.into_boxed_str()), &[], None, Some("kagi")),
            Vec::<Code>::new(),
            "{word}"
        );
    }
}

/// A test's `allow:` names host capabilities; any other word is B0069.
#[test]
fn an_allow_naming_no_host_capability_is_refused() {
    assert_eq!(
        codes_of("test \"t\", {kind: :integration, allow: [:telepathy]}\n  assert true\nend\n"),
        vec![Code::B0069]
    );
    assert_eq!(
        codes_of(
            "test \"t\", {kind: :integration, allow: %i[comm_flash network]}\n  assert true\nend\n"
        ),
        Vec::<Code>::new()
    );
}

/// **A waiver of an integration point is judged only where points are
/// found.** A door that checks no tests (`blue run`, a compiler reading the
/// file) runs no point rule, so it neither applies the waiver nor calls it
/// stale.
///
/// Red run (2026-11-13): obligation waivers applied on every door:
/// `[B0008]` from the program check of a waived point.
#[test]
fn an_obligation_waiver_is_judged_only_where_tests_are_checked() {
    let src = KAGI_HEAD.replacen(
        "@doc \"\"\"\nkagi runs",
        "# waive B0083: the fixture's debt\n@doc \"\"\"\nkagi runs",
        1,
    );
    let surface = FullSurface::new();
    let path = surface.0.join("kagi.b");
    for checking in [Checking::Program, Checking::WithTests] {
        let checked = check_entry(
            Entry {
                path: Some(&path),
                text: &src,
            },
            &Imports(&[], None, Some("kagi"), None),
            None,
            checking,
        )
        .expect("checks");
        let codes: Vec<Code> = checked.outcome.diagnostics.iter().map(|d| d.code).collect();
        assert_eq!(codes, Vec::<Code>::new());
        assert_eq!(
            checked.outcome.waived.len(),
            usize::from(checking == Checking::WithTests)
        );
    }
}

/// **A project point is discharged by a test of its kind and by nothing
/// else.** A generator owes a rendering test, a service an end-to-end test,
/// and a service with a binding a contract test as well.
///
/// Red run (2026-11-13): `project_points` removed from the check stage:
/// `a generator with no rendering test: []`.
#[test]
fn a_project_point_is_discharged_only_by_a_test_of_its_kind() {
    let main = "def main()\n  1\nend\n\n";
    let with = |kind: &str| -> &'static str {
        Box::leak(
            format!("{main}test \"t\", {{kind: :{kind}}}\n  assert main == 1\nend\n")
                .into_boxed_str(),
        )
    };
    assert_eq!(
        codes_as(with("unit"), &[], None, None, Some("generator")),
        vec![Code::B0085],
        "a generator with no rendering test"
    );
    assert_eq!(
        codes_as(with("rendering"), &[], None, None, Some("generator")),
        Vec::<Code>::new()
    );
    assert_eq!(
        codes_as(with("e2e"), &[], None, None, Some("service")),
        Vec::<Code>::new()
    );
    assert_eq!(
        codes_as(with("contract"), &[], None, None, Some("binding")),
        vec![Code::B0086]
    );
    assert_eq!(
        codes_as(with("rendering"), &[], None, None, None),
        Vec::<Code>::new(),
        "a file no row names owes nothing"
    );
}

/// **A check row's program is refused until its row declares a stage.** The
/// row's stage, not the tests in the file, discharges B0092, so a staged row
/// is clean whatever its tests declare, and a file no row names owes nothing.
///
/// Red run (2026-11-13): `unstaged_gates` removed from the check stage: `a
/// check row with no stage: []`.
#[test]
fn a_check_row_is_discharged_by_its_declared_stage() {
    let gate = "def gate()\n  1\nend\n\ntest \"gate\"\n  assert gate == 1\nend\n";
    assert_eq!(
        codes_as(gate, &[], None, None, Some("gate")),
        vec![Code::B0092],
        "a check row with no stage"
    );
    assert_eq!(
        codes_as(gate, &[], None, None, Some("staged-gate")),
        Vec::<Code>::new(),
        "a check row with stage: :push"
    );
    assert_eq!(codes_as(gate, &[], None, None, None), Vec::<Code>::new());
    let waived = "# waive B0092: the row's stage waits on its first timing\ndef gate()\n  1\nend\n\ntest \"gate\"\n  assert gate == 1\nend\n";
    assert_eq!(
        codes_as(waived, &[], None, None, Some("gate")),
        Vec::<Code>::new(),
        "a waiver above the first form holds the file's debt"
    );
}

const COVERED_HEAD: &str =
    "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi(1) #=> 1\n\"\"\"\n\n";

fn kagi_with(body: &str, keep: Code) -> Vec<Code> {
    let src: &'static str = Box::leak(format!("{COVERED_HEAD}{body}").into_boxed_str());
    quiet(codes_as(src, &[], None, Some("kagi"), None), Some(keep))
        .into_iter()
        .filter(|c| *c == keep)
        .collect()
}

/// **Each static coverage obligation fires on its gap and is discharged by
/// the test that closes it**: an assertion on literals (B0093) by one that
/// reads code, an unbuilt union arm (B0094) by a test that builds it, one
/// optional shape (B0095) by a call of the other, one flag state (B0096) by
/// a test of the other.
///
/// Red run (2026-11-14): each detector answering none: `an assertion on
/// literals: []`.
#[test]
fn each_static_coverage_gap_is_discharged_by_the_test_that_closes_it() {
    let def = "@doc \"\"\"\nkagi is its argument.\n\n    kagi(1) #=> 1\n\"\"\"\ndef kagi(a, b?)\n  if b.nil?\n    a\n  else\n    a + b\n  end\nend\n\n";
    let literal = format!("{def}test \"t\"\n  assert kagi(1, 2) == 3\n  assert kagi(1) == 1\n  xs = [1, 2]\n  assert xs == [1, 2]\nend\n");
    assert_eq!(
        kagi_with(&literal, Code::B0093),
        vec![Code::B0093],
        "an assertion on literals"
    );
    let read = format!("{def}test \"t\"\n  assert kagi(1, 2) == 3\n  xs = [kagi(1), 2]\n  assert xs == [1, 2]\nend\n");
    assert_eq!(kagi_with(&read, Code::B0093), Vec::<Code>::new());
    let one_shape = format!("{def}test \"t\"\n  assert kagi(1) == 1\nend\n");
    assert_eq!(
        kagi_with(&one_shape, Code::B0095),
        vec![Code::B0095],
        "only the absent shape"
    );
    let both = format!("{def}test \"t\"\n  assert kagi(1) == 1\n  assert kagi(1, 2) == 3\nend\n");
    assert_eq!(kagi_with(&both, Code::B0095), Vec::<Code>::new());
    let union = "@doc \"\"\"\nshape is a circle or a square.\n\n    circle(1).r #=> 1\n\"\"\"\nunion shape = circle(r) | square(s)\n\n";
    let one_arm = format!("{union}test \"t\"\n  assert circle(1).r == 1\nend\n");
    assert_eq!(
        kagi_with(&one_arm, Code::B0094),
        vec![Code::B0094],
        "square unbuilt"
    );
    let every_arm =
        format!("{union}test \"t\"\n  assert circle(1).r == 1\n  assert square(2).s == 2\nend\n");
    assert_eq!(kagi_with(&every_arm, Code::B0094), Vec::<Code>::new());
    let flag = "@doc \"\"\"\nkagi runs when enabled.\n\n    kagi({enabled: true}) #=> 1\n\"\"\"\ndef kagi(cfg)\n  if cfg[:enabled]\n    1\n  else\n    0\n  end\nend\n\n";
    let on_only = format!("{flag}test \"t\"\n  assert kagi({{enabled: true}}) == 1\nend\n");
    assert_eq!(
        kagi_with(&on_only, Code::B0096),
        vec![Code::B0096],
        "only on"
    );
    let on_and_off = format!("{flag}test \"t\"\n  assert kagi({{enabled: true}}) == 1\n  assert kagi({{enabled: false}}) == 0\nend\n");
    assert_eq!(kagi_with(&on_and_off, Code::B0096), Vec::<Code>::new());
}

#[test]
fn an_untargeted_definition_is_placed_at_its_name_whatever_it_defines() {
    let src = format!(
        "{COVERED_HEAD}@doc \"\"\"\npoint is a place.\n\n    point(1, 2).x #=> 1\n\"\"\"\nrecord point(x, y)\n\n@doc \"\"\"\nshape is a circle or a square.\n\n    circle(1).r #=> 1\n\"\"\"\nunion shape = circle(r) | square(s)\n\n@doc \"\"\"\nboth gives its argument back.\n\n    both(1) #=> 1\n\"\"\"\ndefmacro both(x)\n  quote\n    unquote(x)\n  end\nend\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n"
    );
    let surface = FullSurface::new();
    let path = surface.0.join("kagi.b");
    let checked = check_entry(
        Entry {
            path: Some(&path),
            text: &src,
        },
        &Imports(&[], None, Some("kagi"), None),
        None,
        Checking::WithTests,
    )
    .expect("checks");
    let mut placed: Vec<usize> = checked
        .outcome
        .diagnostics
        .iter()
        .chain(&checked.outcome.census)
        .filter(|d| d.code == Code::B0090)
        .map(|d| d.span.start)
        .collect();
    placed.sort_unstable();
    let name = |written: &str| {
        src.find(written).expect(written) + written.rfind(' ').map_or(0, |space| space + 1)
    };
    assert_eq!(
        placed,
        [
            name("record point"),
            name("union shape"),
            name("= circle"),
            name("| square"),
            name("defmacro both"),
            name("def kagi"),
        ]
    );
}

fn fake_codes(body: &str, imports: &'static [(&'static str, &'static str)]) -> Vec<Code> {
    let src: &'static str = Box::leak(format!("{COVERED_HEAD}{body}").into_boxed_str());
    codes_as(src, imports, None, Some("kagi"), None)
        .into_iter()
        .filter(|c| *c == Code::B0097)
        .collect()
}

/// **A declared fake stands in for a point its test reaches.** A test that
/// declares `fakes:` and reaches nothing that meets the host is B0097; one
/// that reaches a seam through an imported word, or an effect of its own
/// file, through a caller, is clean, and a test with no `fakes:` owes
/// nothing.
///
/// Red run (2026-11-14): `fakes` removed from the check stage: `a fake with
/// no seam: []`.
#[test]
fn a_declared_fake_is_discharged_only_by_a_point_its_test_reaches() {
    let pure = "@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\n";
    assert_eq!(
        fake_codes(
            &format!("{pure}test \"t\", {{fakes: [:valkey]}}\n  assert kagi == 1\nend\n"),
            &[]
        ),
        vec![Code::B0097],
        "a fake with no seam"
    );
    assert_eq!(
        fake_codes(&format!("{pure}test \"t\"\n  assert kagi == 1\nend\n"), &[]),
        Vec::<Code>::new(),
        "no fakes declared"
    );
    let seam = "use(\"hito\", [:ask])\n\n@doc \"\"\"\nkagi answers what hito asked.\n\n    1 + 1 #=> 2\n\"\"\"\ndef kagi()\n  ask\nend\n\n@doc \"\"\"\nouter calls kagi.\n\n    1 + 1 #=> 2\n\"\"\"\ndef outer()\n  kagi\nend\n\n";
    assert_eq!(
        fake_codes(
            &format!("{seam}test \"t\", {{kind: :integration, allow: [:process], fakes: [:date]}}\n  assert outer != \"\"\nend\n"),
            &[("hito", "def ask()\n  exec_capture(\"date\")\nend\n")]
        ),
        Vec::<Code>::new(),
        "a seam reached through a caller"
    );
    let effect = "@doc \"\"\"\nkagi reads a date.\n\n    1 + 1 #=> 2\n\"\"\"\ndef kagi()\n  exec_capture(\"date\")\nend\n\n";
    assert_eq!(
        fake_codes(
            &format!("{effect}test \"t\", {{kind: :integration, allow: [:process], fakes: [:date]}}\n  assert kagi != \"\"\nend\n"),
            &[]
        ),
        Vec::<Code>::new(),
        "an effect of its own file"
    );
}

struct Taught {
    at: String,
    text: String,
    own: Option<Code>,
}

fn taught() -> Vec<Taught> {
    let mut out = Vec::new();
    let mut push = |at: String, text: &str, own: Option<Code>| {
        out.push(Taught {
            at,
            text: text.to_string(),
            own,
        });
    };
    for f in blue_lang_syntax::FORMS {
        push(format!("the form `{}`", f.example), f.doc, None);
    }
    for o in blue_lang_syntax::INFIX {
        push(format!("the operator `{}`", o.op), o.doc, None);
    }
    for w in blue_lang_syntax::SURFACE_KEYWORDS
        .iter()
        .chain(blue_lang_syntax::BLOCK_KEYWORDS)
        .chain(blue_lang_syntax::OPERATOR_KEYWORDS)
    {
        push(
            format!("the keyword `{w}`"),
            blue_lang_syntax::keyword_doc(w),
            None,
        );
    }
    for n in blue_lang_runtime::docs::NAMES {
        push(format!("the name `{}`", n.name), n.doc, None);
    }
    for r in RULES {
        push(format!("{}'s law", r.code), r.law, Some(r.code));
        push(
            format!("{}'s explanation", r.code),
            r.explanation,
            Some(r.code),
        );
        let shown =
            diagnostics_as(r.witness, r.imports, r.frontend, r.package, r.role).unwrap_or_default();
        for d in shown.iter().filter(|d| d.code == r.code) {
            let said = format!("{}\n{}", d.message, d.help.clone().unwrap_or_default());
            push(format!("{}'s diagnostic", r.code), &said, Some(r.code));
        }
    }
    out
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn code_spans(text: &str) -> (Vec<String>, String) {
    let mut spans = Vec::new();
    let mut prose = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        prose.push_str(&rest[..open]);
        prose.push(' ');
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            rest = after;
            break;
        };
        spans.push(collapse(&after[..close]));
        rest = &after[close + 1..];
    }
    prose.push_str(rest);
    (spans, prose)
}

fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn call_end(cs: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    let mut i = open;
    while i < cs.len() {
        let c = cs[i];
        if quoted {
            if c == '\\' {
                i += 1;
            } else if c == '"' {
                quoted = false;
            }
        } else if c == '"' {
            quoted = true;
        } else if matches!(c, '(' | '[' | '{') {
            depth += 1;
        } else if matches!(c, ')' | ']' | '}') {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

fn prose_calls(prose: &str) -> Vec<String> {
    let cs: Vec<char> = prose.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let starts = (cs[i].is_ascii_alphabetic() || cs[i] == '_')
            && (i == 0 || !(name_char(cs[i - 1]) || matches!(cs[i - 1], ':' | '.' | '"' | '\'')));
        if !starts {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < cs.len()
            && (name_char(cs[j])
                || (cs[j] == ':' && cs.get(j + 1) == Some(&':'))
                || (cs[j] == ':' && j > 0 && cs[j - 1] == ':'))
        {
            j += 1;
        }
        if j < cs.len() && matches!(cs[j], '?' | '!') {
            j += 1;
        }
        let Some(end) = (cs.get(j) == Some(&'('))
            .then(|| call_end(&cs, j))
            .flatten()
        else {
            i = j.max(i + 1);
            continue;
        };
        let mut end = end;
        if cs[i..j].iter().collect::<String>() == "fn" {
            let tail: String = cs[end..].iter().collect();
            if let Some(e) = tail.find(" end") {
                end += tail[..e + 4].chars().count();
            }
        }
        out.push(collapse(&cs[i..end].iter().collect::<String>()));
        i = end;
    }
    out
}

fn judged(span: &str) -> bool {
    let word = !span.contains(char::is_whitespace);
    let kebab = span
        .as_bytes()
        .windows(3)
        .any(|w| w[0].is_ascii_alphabetic() && w[1] == b'-' && w[2].is_ascii_alphabetic());
    let assignment = span.split_once('=').is_some_and(|(k, _)| {
        !k.is_empty()
            && k.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    });
    !(span.contains('…')
        || span.contains("...")
        || (word && (span.contains('/') || kebab))
        || assignment)
        && blue_lang_syntax::parse_program(span).is_ok()
}

fn written(span: &str, surface: &std::path::Path) -> Option<String> {
    blue_lang_pkg::canonical::format_with(
        &Imports(&[], None, None, None),
        &surface.join("doc.b"),
        span,
    )
    .ok()
}

fn cites(text: &str, code: Code) -> bool {
    text.contains(code.as_str())
}

fn misteaching(t: &Taught, span: &str, whole: bool, surface: &std::path::Path) -> Option<String> {
    let blue = written(span, surface)?;
    let same = if whole {
        blue.trim_end() == span.trim_end()
    } else {
        collapse(&blue) == collapse(span)
    };
    if same {
        return None;
    }
    let read = diagnostics_as(span, &[], None, None, None)
        .unwrap_or_default()
        .iter()
        .any(|d| Some(d.code) == t.own || cites(&t.text, d.code));
    (!read).then(|| {
        let (was, is) = if whole {
            (format!("{span:?}"), format!("{:?}", blue.trim_end()))
        } else {
            (format!("`{span}`"), format!("`{}`", collapse(&blue)))
        };
        format!(
            "{}: {was} is written {is}; teach the spelling blue writes, or cite the rule that rewrites it",
            t.at
        )
    })
}

fn misteachings(texts: &[Taught], examples: &[(&Taught, &str)]) -> Vec<String> {
    let surface = FullSurface::new();
    let mut out = Vec::new();
    for t in texts {
        let (spans, prose) = code_spans(&t.text);
        for span in spans.into_iter().chain(prose_calls(&prose)) {
            if judged(&span) {
                out.extend(misteaching(t, &span, false, &surface.0));
            }
        }
    }
    for (t, example) in examples {
        out.extend(misteaching(t, example, true, &surface.0));
    }
    out
}

#[test]
fn every_spelling_a_doc_teaches_is_one_blue_writes() {
    let texts = taught();
    let rows: Vec<Taught> = blue_lang_syntax::FORMS
        .iter()
        .map(|f| Taught {
            at: format!("the form `{}`'s example", f.example),
            text: f.doc.to_string(),
            own: None,
        })
        .collect();
    let examples: Vec<(&Taught, &str)> = rows
        .iter()
        .zip(blue_lang_syntax::FORMS)
        .map(|(t, f)| (t, f.example))
        .collect();
    let wrong = misteachings(&texts, &examples);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_doc_gate_refuses_a_planted_spelling_and_passes_a_cited_one() {
    let at = |text: &str| Taught {
        at: "a planted doc".to_string(),
        text: text.to_string(),
        own: None,
    };
    for planted in [
        "Pass `fn(x) x * 2 end` as the function.",
        "Read the first with nth(0, xs).",
        "Takes numbers: apply(max, xs).",
        "List the names: `use(\"retsu\", [:first, :size])`.",
        "Pass it as a value: fn() now_ms end.",
    ] {
        assert_eq!(
            misteachings(&[at(planted)], &[]).len(),
            1,
            "the gate let `{planted}` through"
        );
    }
    for taught in [
        "Pass `(x) -> x * 2` as the function.",
        "`nth(0, xs)` is written `xs[0]` (B0066).",
        "A one-line `fn(x) x * 2 end` is written as the arrow (B0024).",
        "The path `kaaneru/bpf` and `BLUE_LAYOUT=judge` are not blue.",
    ] {
        assert_eq!(misteachings(&[at(taught)], &[]), Vec::<String>::new());
    }
    let row = at("A definition.");
    assert_eq!(
        misteachings(&[], &[(&row, "def f()\n  1\nend")]),
        Vec::<String>::new()
    );
    assert_eq!(misteachings(&[], &[(&row, "def f() 1 end")]).len(), 1);
}

#[test]
fn the_use_a_fix_adds_is_written_as_blue_writes_it() {
    const P: &[(&str, &str)] = &[
        ("kagi_a", "def kagi()\n  1\nend\n\ndef kagj()\n  2\nend\n"),
        (
            "kagi_b",
            "use(\"kagi_a\")\n\ndef b()\n  kagi_a::kagi\nend\n",
        ),
    ];
    let shown = diagnostics_as("use(\"kagi_b\")\n\nkagi + kagj\n", P, None, None, None)
        .expect("the program is checked");
    let added: Vec<&str> = shown
        .iter()
        .filter(|d| d.code == Code::B0012)
        .flat_map(|d| &d.fixes)
        .flat_map(|f| &f.edits)
        .map(|e| e.replacement.as_str())
        .filter(|r| r.contains("use("))
        .collect();
    assert!(!added.is_empty(), "no B0012 fix adds a use: {shown:?}");
    for line in added {
        assert!(
            line.starts_with("use(\"kagi_a\", %i[kagi kagj])"),
            "the fix adds `{}`",
            line.trim_end()
        );
    }
}

const CANONICAL_FORMS: &str = include_str!("../../../docs/CANONICAL-FORMS.md");

fn markdown_cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = row.strip_prefix('|').unwrap_or(row).chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cell).trim().to_string()),
            _ => cell.push(c),
        }
    }
    if !cell.trim().is_empty() {
        cells.push(cell.trim().to_string());
    }
    cells
}

fn markdown_units(doc: &str, text: &str) -> Vec<Taught> {
    let unit = |at: String, text: String| Taught {
        at,
        text,
        own: None,
    };
    let mut out = Vec::new();
    let mut block: Option<(usize, String)> = None;
    let mut header: Option<Vec<String>> = None;
    let mut front = false;
    let mut fenced = false;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        if n == 1 && line == "---" {
            front = true;
            continue;
        }
        if front {
            front = line != "---";
            continue;
        }
        let trimmed = line.trim_start();
        let fence = trimmed.starts_with("```");
        let ordered = trimmed
            .split_once(". ")
            .is_some_and(|(d, _)| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()));
        let item = trimmed.starts_with("- ") || ordered;
        let prose = !fenced && !fence && !trimmed.is_empty() && !trimmed.starts_with(['#', '|']);
        if !prose || item {
            if let Some((at, b)) = block.take() {
                out.push(unit(format!("{doc}:{at}"), b));
            }
        }
        if fence {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if trimmed.starts_with('|') {
            let cells = markdown_cells(trimmed);
            if cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':')))
            {
                continue;
            }
            let Some(names) = &header else {
                header = Some(cells);
                continue;
            };
            let canonical = names.iter().position(|c| c == "canonical");
            let mut rest = Vec::new();
            for (k, cell) in cells.into_iter().enumerate() {
                if Some(k) == canonical {
                    out.push(unit(format!("{doc}:{n}, the canonical column"), cell));
                } else {
                    rest.push(cell);
                }
            }
            out.push(unit(format!("{doc}:{n}"), rest.join(" | ")));
            continue;
        }
        header = None;
        if prose {
            match &mut block {
                Some((_, b)) => {
                    b.push('\n');
                    b.push_str(trimmed);
                }
                None => block = Some((n, trimmed.to_string())),
            }
        }
    }
    if let Some((at, b)) = block {
        out.push(unit(format!("{doc}:{at}"), b));
    }
    out
}

#[test]
fn the_canonical_forms_inventory_teaches_only_what_blue_writes() {
    let units = markdown_units("docs/CANONICAL-FORMS.md", CANONICAL_FORMS);
    assert!(
        units.iter().any(|u| u.at.ends_with("the canonical column")),
        "the inventory has no canonical column to judge"
    );
    let wrong = misteachings(&units, &[]);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_markdown_reader_judges_the_canonical_column_alone_and_each_item_whole() {
    let doc = "---\nkind: reference\n---\n\n# T\n\n| written | canonical | rule |\n|---|---|---|\n| `nth(0, xs)` | `xs[0]` | B0066 |\n| `get(m, :k)` | `get(m, :k)` | B0066 |\n\n- **Reads**: `m[:k]` reads a key.\n- **Stale**: `nth(0, xs)` reads a position.\n- **Cited**: `nth(0, xs)` is written\n  `xs[0]` (B0066).\n";
    let wrong = misteachings(&markdown_units("planted.md", doc), &[]);
    assert_eq!(wrong.len(), 2, "{}", wrong.join("\n"));
    assert!(
        wrong[0]
            .starts_with("planted.md:10, the canonical column: `get(m, :k)` is written `m[:k]`"),
        "{}",
        wrong[0]
    );
    assert!(
        wrong[1].starts_with("planted.md:13: `nth(0, xs)` is written `xs[0]`"),
        "{}",
        wrong[1]
    );
}
