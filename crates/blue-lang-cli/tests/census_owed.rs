//! RG.31, owed tests (docs/OBLIGATION-ENGINES.md section 7): `blue census`
//! holds an exact count of owed stubs per ledger unit against owed.baseline,
//! refuses by name a unit no ledger holds, and `blue test` reports a stub
//! owed while a paid test fails like any.

use std::path::{Path, PathBuf};
use std::process::Output;

fn blue(dir: &Path, args: &[&str], ledger: Option<&Path>) -> Output {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_blue"));
    cmd.env_remove("BLUE_CONFIG")
        .env_remove("BLUE_TIER")
        .env_remove("BLUE_DIST")
        .env_remove("BLUE_SCRIPTS")
        .env_remove("BLUE_LEDGER")
        .env(
            "BLUE_PATH",
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bidamas"),
        )
        .current_dir(dir)
        .args(args);
    if let Some(l) = ledger {
        cmd.env("BLUE_LEDGER", l);
    }
    cmd.output().expect("spawn")
}

fn tree(files: &[(&str, &str)]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "blue-census-owed-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, text) in files {
        let at = dir.join(name);
        std::fs::create_dir_all(at.parent().expect("a parent")).expect("mkdir");
        std::fs::write(at, text).expect("write");
    }
    dir
}

struct Run {
    out: String,
    err: String,
}

impl Run {
    fn owed_held(&self) -> bool {
        !self
            .err
            .lines()
            .any(|l| l.contains("owed stub(s)") || l.contains("names no ledger unit"))
    }
}

fn census(files: &[(&str, &str)], ledger: Option<&str>) -> Run {
    let dir = tree(files);
    let at = ledger.map(|text| {
        let p = dir.join("ledger.txt");
        std::fs::write(&p, text).expect("write the ledger");
        p
    });
    let out = blue(&dir, &["census", "."], at.as_deref());
    let _ = std::fs::remove_dir_all(&dir);
    Run {
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn owed_lines(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("owed")).collect()
}

fn stub(name: &str, unit: &str) -> String {
    format!("test \"{name}\", {{owes: \"{unit}\"}}\n  nil\nend\n")
}

const PLAIN: &str = "test \"two is two\"\n  assert 1 + 1 == 2\nend\n";

fn stubs() -> (String, String) {
    let a = [
        stub("a one", "RG.0f"),
        "\n".to_string(),
        stub("a two", "RG.0f"),
        "\n".to_string(),
        PLAIN.to_string(),
    ]
    .concat();
    let b = [
        stub("b one", "RG.0f"),
        "\n".to_string(),
        stub("b two", "BP.1"),
        "\n".to_string(),
        "test \"b paid\", {owes: \"RG.0f\"}\n  assert 2 * 2 == 4\nend\n".to_string(),
    ]
    .concat();
    (a, b)
}

const BASELINE: &str = "owed: BP.1 1\nowed: RG.0f 3\n";

#[test]
fn empty_a_tree_with_no_owes_test_has_an_owed_count_of_zero_and_holds() {
    let r = census(&[("a.b", PLAIN)], None);
    assert!(r.owed_held(), "{}\n{}", r.out, r.err);
    assert_eq!(
        owed_lines(&r.out),
        ["owed: 0 stub(s), 0 paid, over 0 unit(s); no ledger read (BLUE_LEDGER unset): a unit is known by its row in ./owed.baseline"]
    );
}

#[test]
fn identity_the_owed_counts_are_byte_identical_over_two_runs() {
    let (a, b) = stubs();
    let files = [("a.b", &*a), ("sub/b.b", &*b), ("owed.baseline", BASELINE)];
    let once = census(&files, None);
    let twice = census(&files, None);
    assert!(once.owed_held(), "{}\n{}", once.out, once.err);
    assert_eq!(owed_lines(&once.out), owed_lines(&twice.out));
    assert_eq!(
        owed_lines(&once.out),
        [
            "owed: 4 stub(s), 1 paid, over 2 unit(s); no ledger read (BLUE_LEDGER unset): a unit is known by its row in ./owed.baseline",
            "owed BP.1  measured 1  held 1",
            "owed RG.0f  measured 3  held 3",
        ]
    );
}

#[test]
fn independent_the_owed_count_per_unit_equals_the_stubs_a_text_search_finds() {
    let (a, b) = stubs();
    let files = [("a.b", &*a), ("sub/b.b", &*b), ("owed.baseline", BASELINE)];
    let r = census(&files, None);
    for unit in ["RG.0f", "BP.1"] {
        let needle = format!("{{owes: \"{unit}\"}}\n  nil\nend");
        let found: usize = [&a, &b].iter().map(|t| t.matches(&needle).count()).sum();
        let line = format!("owed {unit}  measured {found}  held {found}");
        assert!(r.out.contains(&line), "{unit}: {line}\n{}", r.out);
    }
}

#[test]
fn control_a_stub_removed_without_its_count_edited_turns_census_red() {
    let (a, b) = stubs();
    let removed = a.replacen(&stub("a two", "RG.0f"), "", 1);
    let r = census(
        &[
            ("a.b", &*removed),
            ("sub/b.b", &*b),
            ("owed.baseline", BASELINE),
        ],
        None,
    );
    assert!(!r.owed_held(), "{}", r.out);
    assert!(
        r.err
            .contains("blue census: RG.0f measured 2 owed stub(s), ./owed.baseline holds 3"),
        "{}",
        r.err
    );
    let edited = census(
        &[
            ("a.b", &*removed),
            ("sub/b.b", &*b),
            ("owed.baseline", "owed: BP.1 1\nowed: RG.0f 2\n"),
        ],
        None,
    );
    assert!(edited.owed_held(), "{}\n{}", edited.out, edited.err);
}

#[test]
fn control_an_owes_naming_no_ledger_unit_is_refused_by_name() {
    let text = [
        stub("nope", "NOPE.1"),
        "\n".to_string(),
        stub("real", "RG.0f"),
    ]
    .concat();
    let r = census(
        &[("a.b", &*text), ("owed.baseline", "owed: RG.0f 1\n")],
        None,
    );
    assert!(!r.owed_held(), "{}", r.out);
    assert!(
        r.err
            .contains("blue census: owes: \"NOPE.1\" names no ledger unit: a.b:1 test \"nope\""),
        "{}",
        r.err
    );
    assert!(
        r.out.contains("owed RG.0f  measured 1  held 1"),
        "{}",
        r.out
    );
    let ledger = "    {\n      id: \"RG.0f\",\n    },\n";
    let held = census(
        &[
            ("a.b", &*text),
            ("owed.baseline", "owed: NOPE.1 1\nowed: RG.0f 1\n"),
        ],
        Some(ledger),
    );
    assert!(!held.owed_held(), "{}", held.out);
    assert!(
        held.err.contains("\"NOPE.1\" names no ledger unit"),
        "{}",
        held.err
    );
    assert!(held.out.contains("ledger holds 1 unit(s)"), "{}", held.out);
}

#[test]
fn control_a_stub_reports_owed_and_a_paid_test_turned_red_fails_like_any() {
    let text = [
        stub("still owed", "RG.0f"),
        "\n".to_string(),
        "test \"paid\", {owes: \"RG.0f\"}\n  assert 1 + 1 == 2\nend\n".to_string(),
    ]
    .concat();
    let dir = tree(&[("t.b", &*text)]);
    let green = blue(&dir, &["test", "t.b"], None);
    let said = String::from_utf8_lossy(&green.stdout).into_owned()
        + &String::from_utf8_lossy(&green.stderr);
    assert!(green.status.success(), "{said}");
    assert!(said.contains("OWED still owed: owed to RG.0f"), "{said}");
    assert!(
        said.contains("2 test(s): 1 passed, 0 failed, 1 owed"),
        "{said}"
    );
    std::fs::write(dir.join("t.b"), text.replace("1 + 1 == 2", "1 + 1 == 3")).expect("write");
    let red = blue(&dir, &["test", "t.b"], None);
    let said =
        String::from_utf8_lossy(&red.stdout).into_owned() + &String::from_utf8_lossy(&red.stderr);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!red.status.success(), "{said}");
    assert!(said.contains("FAIL paid"), "{said}");
    assert!(
        said.contains("2 test(s): 0 passed, 1 failed, 1 owed"),
        "{said}"
    );
}
