//! **The proof posture's wire (RG.0 of docs/RATTLE.md), through `blue check`
//! and `blue test`.** Each test writes a small project into a fresh
//! directory: a file, and a Bluefile when the project declares
//! `proof(mode)`. The judge is `zenbu/cli/rigor.b`; these read what the CLI
//! makes of its verdict.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn blue() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_blue"));
    c.env_remove("BLUE_PATH")
        .env_remove("BLUE_CONFIG")
        .env_remove("BLUE_TIER")
        .env("BLUE_TEST_CACHE", "off");
    c
}

fn project(test: &str, bluefile: Option<&str>, file: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("blue-rigor-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).expect("mkdir");
    if let Some(b) = bluefile {
        std::fs::write(dir.join("Bluefile"), b).expect("Bluefile");
    }
    let path = dir.join("rg.b");
    std::fs::write(&path, file).expect("file");
    path
}

fn run(verb: &str, file: &Path) -> Output {
    blue()
        .arg(verb)
        .arg(file)
        .current_dir(file.parent().expect("dir"))
        .output()
        .expect("spawn")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn proof_lines(o: &Output) -> Vec<String> {
    (out(o) + &err(o))
        .lines()
        .filter(|l| l.contains(" proof ") || l.starts_with("proof:"))
        .map(|l| l.rsplit("rg.b:").next().unwrap_or(l).to_string())
        .collect()
}

const ADD: &str = "@doc \"\"\"\nadd: The sum of two numbers.\n\n    add(1, 2) #=> 3\n\"\"\"\ndef add(a, b)\n  a + b\nend\n";

const KEEP: &str = "@doc \"\"\"\nkeep: The value it is given.\n\n    keep(4) #=> 4\n\"\"\"\ndef keep(x)\n  x\nend\n";

const MODULEDOC: &str =
    "@moduledoc \"\"\"\nrg: a fixture for the proof posture.\n\n    keep(4) #=> 4\n\"\"\"\n";

fn bluefile(mode: &str) -> String {
    format!("package(\"rg\", \"0.1.0\")\nproof(:{mode})\n")
}

fn file(parts: &[&str]) -> String {
    let mut s = MODULEDOC.to_string();
    for p in parts {
        s.push('\n');
        s.push_str(p);
    }
    s
}

/// Acceptance and control: under a strict project, `blue check` refuses
/// exactly the def that holds an undischarged goal, names it and its goal,
/// judges its sibling, and prints the tally with the unlowered count.
///
/// Red run (2026-12-21): `rigor::verdict` answering an empty verdict: exit 0,
/// no proof line.
#[test]
fn a_strict_project_refuses_exactly_the_unproved_def() {
    let f = project("strict", Some(&bluefile("strict")), &file(&[ADD, KEEP]));
    let o = run("check", &f);
    assert!(!o.status.success(), "{}{}", out(&o), err(&o));
    assert_eq!(
        proof_lines(&o),
        vec![
            "12: proof strict (project): add",
            "21: proof strict (project): keep",
            "proof: 2 def(s) judged, 1 refused, 1 goal(s), 0 unlowered (debt)",
            "12: proof strict: add refused: goal overflow (the result fits the number range) has no proof that fills it",
        ],
        "{}{}",
        out(&o),
        err(&o)
    );
}

/// Control under `blue test`: the refused def is a failure that names it,
/// and every test of the file, its sibling's included, still runs.
#[test]
fn a_strict_refusal_fails_blue_test_and_the_siblings_still_run() {
    let f = project("test", Some(&bluefile("strict")), &file(&[ADD, KEEP]));
    let o = run("test", &f);
    assert!(!o.status.success(), "{}{}", out(&o), err(&o));
    let all = out(&o) + &err(&o);
    assert!(all.contains("ERROR proof add"), "{all}");
    assert!(!all.contains("ERROR proof keep"), "{all}");
    assert!(all.contains("3 passed, 1 failed"), "{all}");
}

/// Independent: a def's `@proof :off` (with its reason) overrides a strict
/// project, and a def's `@proof :strict` overrides an off one; the posture
/// line `blue check` prints is the resolved one, read from the CLI's own
/// facts, a reading shaped apart from the judge's unit rows.
#[test]
fn a_def_posture_overrides_the_project_both_ways() {
    let off = "@proof :off, \"a sum that may wrap\"\n".to_string() + ADD;
    let f = project("def-off", Some(&bluefile("strict")), &file(&[&off, KEEP]));
    let o = run("check", &f);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(proof_lines(&o).contains(&"13: proof off (def): add".to_string()));
    let strict = "@proof :strict\n".to_string() + ADD;
    let f = project(
        "def-strict",
        Some(&bluefile("off")),
        &file(&[&strict, KEEP]),
    );
    let o = run("check", &f);
    assert!(!o.status.success(), "{}{}", out(&o), err(&o));
    let lines = proof_lines(&o);
    assert!(
        lines.contains(&"13: proof strict (def): add".to_string()),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"22: proof off (project): keep".to_string()),
        "{lines:?}"
    );
}

/// The file level: `@proof` over the `@moduledoc` holds every def of the
/// file, with no Bluefile.
#[test]
fn a_file_posture_holds_every_def() {
    let src = "@proof :strict\n".to_string() + &file(&[ADD, KEEP]);
    let f = project("file", None, &src);
    let o = run("check", &f);
    assert!(!o.status.success(), "{}{}", out(&o), err(&o));
    let lines = proof_lines(&o);
    assert!(
        lines.contains(&"13: proof strict (file): add".to_string()),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l.contains("add refused")), "{lines:?}");
}

/// Empty: a program with no partial op passes every posture at every
/// level, and nothing declared says nothing: the implicit default is off.
#[test]
fn a_program_with_no_partial_op_passes_every_posture() {
    for mode in ["off", "audit", "strict"] {
        let f = project(
            &format!("empty-{mode}"),
            Some(&bluefile(mode)),
            &file(&[KEEP]),
        );
        let o = run("check", &f);
        assert!(o.status.success(), "{mode}: {}{}", out(&o), err(&o));
        let at = format!("@proof :{mode}, \"a row\"\n") + KEEP;
        let f = project(&format!("empty-def-{mode}"), None, &file(&[&at]));
        assert!(run("check", &f).status.success(), "{mode}");
    }
    let f = project("implicit", None, &file(&[ADD, KEEP]));
    let o = run("check", &f);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert_eq!(proof_lines(&o), Vec::<String>::new());
}

/// Identity: the same program and posture give the same verdict and the
/// same goal list; audit lists every goal and refuses nothing.
#[test]
fn the_same_program_and_posture_give_the_same_verdict() {
    let f = project("identity", Some(&bluefile("audit")), &file(&[ADD, KEEP]));
    let a = run("check", &f);
    let b = run("check", &f);
    assert!(a.status.success(), "{}{}", out(&a), err(&a));
    assert_eq!(proof_lines(&a), proof_lines(&b));
    assert!(proof_lines(&a).contains(
        &"12: proof audit: add goal overflow: the result fits the number range".to_string()
    ));
}

/// A goal the function's own test answers is proved, so a strict project
/// takes the def as it is; without the test the same def is refused, and a
/// test of the wrong value pays nothing.
#[test]
fn a_def_whose_own_test_answers_its_goal_is_not_refused() {
    let share = |guard: &str| {
        format!("@doc \"\"\"\nshare: a over b, or nil when there is no share.\n\n    share(6, 3) #=> 2\n\"\"\"\ndef share(a, b)\n  if {guard}\n    a / b\n  end\nend\n")
    };
    let f = project(
        "proved",
        Some(&bluefile("strict")),
        &file(&[KEEP, &share("b != 0")]),
    );
    let o = run("check", &f);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(
        proof_lines(&o).contains(
            &"proof: 2 def(s) judged, 0 refused, 0 goal(s), 1 proved, 0 unlowered (debt)"
                .to_string()
        ),
        "{:?}",
        proof_lines(&o)
    );
    let f = project(
        "unproved",
        Some(&bluefile("strict")),
        &file(&[KEEP, &share("a != 0")]),
    );
    let o = run("check", &f);
    assert!(!o.status.success(), "{}{}", out(&o), err(&o));
    assert!(
        proof_lines(&o)
            .iter()
            .any(|l| l.contains("share refused: goal nonzero")),
        "{:?}",
        proof_lines(&o)
    );
}

/// A def the IR cannot lower is counted as debt under a strict project,
/// never refused.
#[test]
fn an_unlowered_def_is_debt_and_not_a_refusal() {
    let go = "@doc \"\"\"\ngo: A process that answers x.\n\n    go(1).nil? #=> false\n\"\"\"\ndef go(x)\n  spawn(() -> x)\nend\n";
    let f = project("unlowered", Some(&bluefile("strict")), &file(&[go, KEEP]));
    let o = run("check", &f);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let lines = proof_lines(&o);
    assert!(
        lines.contains(
            &"proof: 2 def(s) judged, 0 refused, 0 goal(s), 1 unlowered (debt)".to_string()
        ),
        "{lines:?}"
    );
}

/// A bare blue, with no distribution, as a bidama's build runs it: a file
/// nothing declares a posture for is checked and asks no judge.
///
/// Red run (2026-12-25): with the judge asked for every file, each bidama's
/// build was refused by "the proof judge failed".
#[test]
fn a_bare_blue_checks_a_file_that_declares_no_posture() {
    let f = project("bare", None, &file(&[KEEP]));
    let o = blue()
        .env("BLUE_LAUNCH", "off")
        .env_remove("BLUE_DIST")
        .arg("check")
        .arg(&f)
        .current_dir(f.parent().expect("dir"))
        .output()
        .expect("spawn");
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(proof_lines(&o), Vec::<String>::new());
}
