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

const PREFIXED: &str = "@moduledoc \"\"\"\nHolds three values, mg_one first.\n\n    mg_one #=> 1\n\"\"\"\n\n@doc \"\"\"\nmg_one: the first.\n\n    mg_one #=> 1\n\"\"\"\ndef mg_one()\n  1\nend\n\n@doc \"\"\"\nmg_two: one more than mg_one.\n\n    mg_two #=> mg_one + 1\n\"\"\"\ndef mg_two()\n  mg_one + 1\nend\n\n@doc \"\"\"\nmg_three: one more than mg_two.\n\n    mg_three #=> 3\n\"\"\"\ndef mg_three()\n  mg_two + 1\nend\n";

const GUARDED: &str = "@doc \"\"\"\ngo: the answer.\n\n    go #=> 1\n\"\"\"\ndef go()\n  1\nend\n\nif getenv(\"GO_MAIN\", \"\") == \"1\"\n  go\nend\n";

#[test]
fn a_name_the_formatter_changes_is_changed_in_the_docs_too() {
    for (tag, text, old, holds) in [
        ("prefixed", PREFIXED, "mg_", "two: one more than one."),
        ("guarded", GUARDED, "go", "main: the answer."),
    ] {
        for door in [&["fmt", "--write"][..], &["check", "--fix"][..]] {
            let file = loose(tag, text);
            let path = file.to_str().expect("utf-8");
            let ran = said(&blue(&[door, &[path]].concat()));
            let now = std::fs::read_to_string(&file).expect("the file");
            assert!(!now.contains(old), "{door:?}: {now}\n{ran}");
            assert!(now.contains(holds), "{door:?}: {now}\n{ran}");
            assert!(!ran.contains("pick one"), "{door:?}: {ran}");
            let after = blue(&["check", path]);
            assert!(after.status.success(), "{door:?}: {now}\n{}", said(&after));
        }
    }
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

const LEFT: &str = "# waive B0001\ndef put(m)\n  assoc(m, :a, 1)\n  m\nend\n\ndef pair(a, b)\n  first([a, b])\nend\n\npair(1)\n";

/// The choice ids of what `--fix` left under `code`, read off its JSON lines.
fn choices(path: &str, code: &str) -> Vec<String> {
    let out = blue(&["check", "--fix", "--format", "json", path]);
    let lines = String::from_utf8_lossy(&out.stdout).to_string();
    let rows = lines
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok());
    rows.filter(|r| r["left"].is_string() && r["code"] == code)
        .flat_map(|r| r["choices"].as_array().cloned().unwrap_or_default())
        .filter_map(|c| c["id"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn what_fix_leaves_is_one_list_and_a_choice_of_it_is_applied_by_its_id() {
    let file = loose("left", LEFT);
    let path = file.to_str().expect("utf-8");
    let shown = said(&blue(&["check", "--fix", path]));
    for group in [
        "pick one (",
        "needs a fact from you (",
        "never applied for you: 1",
    ] {
        assert!(shown.contains(group), "{group}: {shown}");
    }
    assert!(
        shown.contains("Which arguments does this call of `pair` take?"),
        "{shown}"
    );

    let before = choices(path, "B0053");
    let text = std::fs::read_to_string(&file).expect("the file");
    std::fs::write(&file, format!("{text}\nz = 1\n")).expect("the file");
    let ids = choices(path, "B0053");
    assert_eq!(ids, before, "an edit elsewhere keeps the id");

    blue(&["check", "--pick", &ids[0], path]);
    let text = std::fs::read_to_string(&file).expect("the file");
    assert!(text.contains("  m = assoc(m, :a, 1)\n"), "{text}");
    let again = said(&blue(&["check", "--pick", &ids[0], path]));
    assert!(again.contains("no suggestion here has the id"), "{again}");

    let never = choices(path, "B0007");
    let refused = said(&blue(&["check", "--pick", &never[0], path]));
    assert!(refused.contains("yours to write by hand"), "{refused}");
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), text);
}

#[test]
fn a_test_decides_a_fix_unless_no_test_may_run() {
    let text = "def total(n)\n  n + 1\nend\n\ntest \"total\"\n  assert totl(1) == 2\nend\n";
    let file = loose("told", text);
    let path = file.to_str().expect("utf-8");
    blue(&["check", "--fix", "--no-tests", path]);
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), text);
    let shown = said(&blue(&["check", "--fix", path]));
    assert!(
        shown.contains("decided by your tests: \"total\""),
        "{shown}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("the file"),
        text.replace("totl", "total")
    );
}

/// Six misspelled calls in a file of a megabyte: four are tried over all the
/// rounds of the run, and the rest are said to be untried. A number the person
/// names replaces the limit.
#[test]
fn a_long_file_says_what_it_did_not_try() {
    let calls: String = (0..6)
        .map(|i| format!("def f{i}(xs)\n  lengt(xs) + {i}\nend\n\n"))
        .collect();
    let filler = format!("# {}\n", "x".repeat(97)).repeat(11_000);
    let file = loose("long", &format!("{calls}{filler}"));
    let path = file.to_str().expect("utf-8");
    let short = said(&blue(&["check", "--fix", path]));
    assert!(
        short.contains(
            "not tried in this run: it tries 4 on a file this long, and `--proofs N` tries more"
        ),
        "{}",
        &short[..short.len().min(4000)]
    );
    let all = said(&blue(&["check", "--fix", "--proofs", "99", path]));
    assert!(
        !all.contains("on a file this long"),
        "{}",
        &all[..all.len().min(4000)]
    );
}

/// A file that prints from its top level, from its test and from a process its
/// test starts. The proof runs all three, and the answer holds none of it.
#[test]
fn what_the_program_prints_is_not_in_the_answer() {
    let text = r#"print("said-top")

def doubled(n)
  n * 2
end

test "doubled"
  print("said-test")
  me = self
  spawn(
    fn()
      print("said-child")
      send(me, 4)
    end
  )
  got = receive()
  assert douled(2) == got
end
"#;
    let file = loose("prints", text);
    let path = file.to_str().expect("utf-8");
    let out = blue(&["check", "--fix", "--format", "json", path]);
    let shown = said(&out);
    assert!(shown.contains("decided by your tests"), "{shown}");
    assert!(!shown.contains("said-"), "{shown}");
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        assert!(line.starts_with('{') && line.ends_with('}'), "{line}");
    }
    let ran = said(&blue(&["test", path]));
    for part in ["said-top", "said-test", "said-child"] {
        assert!(ran.contains(part), "{part} in {ran}");
    }
}

#[test]
fn a_project_with_its_own_retsu_is_still_repaired() {
    let file = loose(
        "own-retsu",
        "def f(a)\n  lenght(a)\nend\n\ntest \"f\"\n  assert f([1, 2]) == 2\nend\n",
    );
    let dir = file.parent().expect("a directory");
    let own = dir.join("bidamas/retsu");
    std::fs::create_dir_all(&own).expect("a bidama");
    std::fs::write(
        dir.join("Bluefile"),
        "package(\"app\", \"0.1.0\")\n\npackages(\"bidamas\")\n",
    )
    .expect("the Bluefile");
    std::fs::write(own.join("Bluefile"), "package(\"retsu\", \"0.1.1\")\n").expect("its Bluefile");
    std::fs::write(own.join("retsu.b"), "def only()\n  1\nend\n").expect("its one word");
    let out = Command::new(env!("CARGO_BIN_EXE_blue"))
        .args(["check", "--fix", "loose.b"])
        .current_dir(dir)
        .env_remove("BLUE_DIST")
        .env("BLUE_PATH", dir.join("bidamas"))
        .output()
        .expect("blue runs");
    let text = std::fs::read_to_string(&file).expect("the file");
    assert!(text.contains("  length(a)"), "{text}\n{}", said(&out));
}
