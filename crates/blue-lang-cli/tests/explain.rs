use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value as Json;

fn explain(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_blue"))
        .current_dir(dir)
        .arg("explain")
        .args(args)
        .env_remove("BLUE_PATH")
        .env_remove("BLUE_DIST")
        .output()
        .expect("blue runs")
}

fn shown(dir: &Path, code: &str) -> Json {
    let out = explain(dir, &["--json", code]);
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).expect("one JSON object")
}

fn here() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn a_rule_is_shown_before_and_after_its_own_fix() {
    let sure = shown(here(), "B0010");
    assert_eq!(sure["before"], "def f(xs)\n  retsu::first(xs)\nend\n");
    let after = sure["after"].as_str().expect("after");
    assert!(after.starts_with("use(\"retsu\")\n"), "{after}");
    assert_eq!(sure["applicability"], "machine-applicable");

    let guess = shown(here(), "B0072");
    assert_eq!(guess["applicability"], "maybe-incorrect");
    assert_ne!(guess["after"], guess["before"]);

    let text = explain(here(), &["B0010"]);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("After its fix ("), "{text}");
    assert!(text.contains("    use(\"retsu\")"), "{text}");
}

#[test]
fn an_owed_rule_says_it_has_no_fix_yet() {
    let owed = shown(here(), "B0059");
    assert_eq!(owed["owed"], true);
    assert_eq!(owed["after"], Json::Null);
    assert_eq!(owed["why"], "this rule has no fix yet");
}

#[test]
fn every_rule_lists_as_one_object_of_one_shape() {
    let out = explain(here(), &["--list", "--json"]);
    let rows: Vec<Json> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).expect("one JSON object per line"))
        .collect();
    assert_eq!(rows.len(), blue_lang_check::RULES.len());
    for (row, rule) in rows.iter().zip(blue_lang_check::RULES) {
        assert_eq!(row["code"], rule.code.as_str());
        let unrepaired = blue_lang_check::fixes::unrepaired(rule.code);
        assert_eq!(row["after"].is_null(), unrepaired, "{row}");
        assert_eq!(row["applicability"].is_null(), unrepaired, "{row}");
    }
}

#[test]
fn a_project_rule_is_shown_by_its_own_witness() {
    let dir = here().join("tests/fixtures/project-rules/witnessed");
    let rule = shown(&dir, "FX0008");
    assert_eq!(rule["before"], "loud(1)\n");
    assert_eq!(rule["after"], "quiet(1)\n");
    assert_eq!(rule["applicability"], "machine-applicable");
    let broken = shown(&dir, "FX0009");
    assert_eq!(broken["after"], Json::Null);
    assert!(broken["why"]
        .as_str()
        .is_some_and(|w| w.contains("too loud")));
    assert!(!explain(&dir, &["FX4040"]).status.success());
}
