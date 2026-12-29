use std::path::PathBuf;
use std::process::{Command, Output};

fn blue(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_blue"))
        .args(args)
        .env_remove("BLUE_PATH")
        .env_remove("BLUE_DIST")
        .output()
        .expect("blue runs")
}

fn loose(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("blue-fix-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    let file = dir.join("loose.b");
    std::fs::write(&file, text).expect("the file");
    file
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn the_command_a_missing_use_prints_repairs_a_loose_file() {
    let file = loose(
        "missing-use",
        "def f(xs)\n  retsu::first(xs)\nend\n\nf([7])\n",
    );
    let path = file.to_str().expect("utf-8");
    let before = said(&blue(&["check", path]));
    assert!(before.contains("error[B0010]"), "{before}");
    assert!(
        before.contains(&format!("; run blue check --fix {path}\n")),
        "{before}"
    );

    blue(&["check", "--fix", path]);
    let text = std::fs::read_to_string(&file).expect("the file");
    assert!(text.starts_with("use(\"retsu\""), "{text}");
    let after = blue(&["check", path]);
    assert!(after.status.success(), "{text}\n{}", said(&after));
}

#[test]
fn a_use_is_added_below_the_moduledoc() {
    let doc = "@moduledoc \"\"\"\nloose takes the first of a list.\n\n    f([7]) #=> 7\n\"\"\"\n";
    let file = loose(
        "below-doc",
        &format!("{doc}\ndef f(xs)\n  retsu::first(xs)\nend\n"),
    );
    let path = file.to_str().expect("utf-8");
    blue(&["check", "--fix", path]);
    let text = std::fs::read_to_string(&file).expect("the file");
    assert!(text.starts_with(doc), "{text}");
    assert!(text.contains("use(\"retsu\""), "{text}");
    let after = blue(&["check", path]);
    assert!(after.status.success(), "{text}\n{}", said(&after));
}

#[test]
fn a_guess_is_shown_and_never_applied() {
    let text = "def f(a, b)\n  a + b\nend\n\nf(1)\n";
    let file = loose("guess", text);
    let path = file.to_str().expect("utf-8");
    let json = said(&blue(&["check", "--format", "json", path]));
    assert!(json.contains("maybe-incorrect"), "{json}");
    let shown = said(&blue(&["check", path]));
    assert!(!shown.contains("run blue check --fix"), "{shown}");
    assert!(
        shown.contains("\n  fix: ")
            && shown.contains("(a suggestion: --fix writes it only once proved)"),
        "{shown}"
    );
    blue(&["check", "--fix", path]);
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), text);
}

#[test]
fn a_lost_closer_is_named_at_the_end_of_the_line_it_left() {
    for (tag, text, fix, right) in [
        (
            "call",
            "def f(xs)\n  map((x) -> x + 1, xs\nend\n",
            "close it with `)`",
            "def f(xs)\n  map((x) -> x + 1, xs)\nend\n",
        ),
        (
            "list",
            "h = [1, 2\nh\n",
            "close it with `]`",
            "h = [1, 2]\nh\n",
        ),
        (
            "argument",
            "h = f(1, 2\nh\n",
            "close it with `)`",
            "h = f(1, 2)\nh\n",
        ),
        (
            "map",
            "h = {a: 1\nh\n",
            "close it with `}`",
            "h = {a: 1}\nh\n",
        ),
    ] {
        let file = loose(tag, text);
        let path = file.to_str().expect("utf-8");
        let shown = said(&blue(&["check", path]));
        assert_eq!(shown.matches("\n  fix: ").count(), 1, "{shown}");
        assert!(
            shown.contains(&format!("  fix: {fix} (a suggestion")),
            "{shown}"
        );
        let json = said(&blue(&["check", "--format", "json", path]));
        let found: serde_json::Value =
            serde_json::from_str(json.lines().next().expect("a finding")).expect("json");
        let edit = &found["fixes"][0]["edits"][0];
        let at = |k: &str| usize::try_from(edit[k].as_u64().expect("a place")).expect("small");
        let mut fixed = text.to_string();
        fixed.replace_range(
            at("byte_start")..at("byte_end"),
            edit["replacement"].as_str().expect("text"),
        );
        assert_eq!(fixed, right, "{json}");
    }
}

#[test]
fn a_name_of_a_nested_bidama_is_qualified_by_its_full_path() {
    let file = loose(
        "nested",
        "use(\"aizuchi/repair\")\n\ndef told(x)\n  says(x)\nend\n\ntold(1)\n",
    );
    let dist = file.parent().expect("a directory").join("dist");
    let level = dist.join("aizuchi/repair");
    std::fs::create_dir_all(&level).expect("the level");
    std::fs::write(
        dist.join("aizuchi/Bluefile"),
        "package(\"aizuchi\", \"0.1.0\")\n",
    )
    .expect("the Bluefile");
    std::fs::write(
        dist.join("aizuchi/aizuchi.b"),
        "def nods(x)\n  [x, \"nod\"]\nend\n",
    )
    .expect("the bidama");
    std::fs::write(
        level.join("repair.b"),
        "def says(x)\n  [x, \"said\"]\nend\n",
    )
    .expect("the level's file");
    let with_dist = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_blue"))
            .args(args)
            .env("BLUE_PATH", &dist)
            .env_remove("BLUE_DIST")
            .output()
            .expect("blue runs")
    };
    let path = file.to_str().expect("utf-8");
    let before = said(&with_dist(&["check", path]));
    assert!(before.contains("error[B0012]"), "{before}");
    with_dist(&["check", "--fix", path]);
    let text = std::fs::read_to_string(&file).expect("the file");
    assert!(text.contains("\n  aizuchi::repair::says(x)\n"), "{text}");
    let after = with_dist(&["check", path]);
    assert!(after.status.success(), "{text}\n{}", said(&after));
}
