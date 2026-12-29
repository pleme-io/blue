//! Fixes that write a file other than the one their finding is in, and
//! findings only a project has: each from the JSON of the real binary, over
//! files on disk, applied, and checked again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

type Files = &'static [(&'static str, &'static str)];

struct Case {
    name: &'static str,
    code: &'static str,
    says: &'static str,
    /// The file the fix writes, and what it holds after.
    writes: (&'static str, &'static str),
    files: Files,
    /// The project is locked first: a program's role is read from its lock.
    locked: bool,
}

const DANPEN: (&str, &str) = (
    "bidamas/danpen/danpen.b",
    "@moduledoc \"\"\"\ndanpen holds a fragment.\n\n    fragment(:a, {}) #=> [:a, {}]\n\"\"\"\n\n@doc \"\"\"\nfragment is a name and its fields.\n\n    fragment(:a, {}) #=> [:a, {}]\n\"\"\"\ndef fragment(name, spec)\n  [name, spec]\nend\n",
);
const DANPEN_ROW: (&str, &str) = (
    "bidamas/danpen/Bluefile",
    "package(\"danpen\", \"0.1.1\")\n",
);
const CARDS_ROW: (&str, &str) = (
    "bidamas/cards/Bluefile",
    "package(\"cards\", \"0.1.1\")\n\nneeds(\"danpen\", \"^0.1\")\n",
);
const CARDS: (&str, &str) = (
    "bidamas/cards/cards.b",
    "use(\"danpen\")\n\nCARD = danpen::fragment(:user_card, {on: \"User\", fields: %i[id age]})\n\nPAGE = danpen::fragment(:profile, {on: \"Query\", fields: [{user: %i[id age]}]})\n",
);
const ROOT: (&str, &str) = (
    "Bluefile",
    "package(\"app\", \"0.1.0\")\n\npackages(\"bidamas\")\n",
);

const CASES: &[Case] = &[
    Case {
        name: "field",
        code: "B0048",
        says: "`name` is not declared by",
        writes: ("bidamas/cards/cards.b", "%i[id age name]"),
        files: &[
            ROOT, DANPEN, DANPEN_ROW, CARDS_ROW, CARDS,
            (
                "view.b",
                "use(\"cards\")\n\ndef user_card(user: UserCard)\n  user.name\nend\n\nputs_of = [cards::CARD, user_card({name: 1})]\n",
            ),
        ],
        locked: false,
    },
    Case {
        name: "spread",
        code: "B0049",
        says: "does not spread `...user_card`",
        writes: ("bidamas/cards/cards.b", "[:id, :age, \"...user_card\"]"),
        files: &[
            ROOT, DANPEN, DANPEN_ROW, CARDS_ROW, CARDS,
            (
                "view.b",
                "use(\"cards\")\n\ndef user_card(user: UserCard)\n  user.id\nend\n\ndef profile(data: Profile)\n  user_card(data.user)\nend\n\npages = [cards::PAGE, profile({user: {id: 1}})]\n",
            ),
        ],
        locked: false,
    },
    Case {
        name: "stage",
        code: "B0092",
        says: "declares no `stage:`",
        writes: ("Bluefile", "stage:"),
        files: &[
            (
                "Bluefile",
                "package(\"app\", \"0.1.0\")\n\nname = \"gate\"\n\ncheck(name, \"gate.b\", [\"gate.b\"])\n",
            ),
            (
                "gate.b",
                "def gate()\n  1\nend\n\ntest \"gate\"\n  assert gate == 1\nend\n",
            ),
        ],
        locked: true,
    },
    Case {
        name: "unknown",
        code: "B0007",
        says: "no project rule has the code KX0009",
        writes: ("waived.b", "def f(x)"),
        files: &[
            RULED,
            RULES,
            ("waived.b", "# waive KX0009: why\ndef f(x)\n  x\nend\n"),
        ],
        locked: false,
    },
    Case {
        name: "reason",
        code: "B0007",
        says: "the waiver of FX0001 gives no reason",
        writes: ("waived.b", "def f(x)"),
        files: &[
            RULED,
            RULES,
            ("waived.b", "# waive FX0001\ndef f(x)\n  x\nend\n"),
        ],
        locked: false,
    },
    Case {
        name: "unused",
        code: "B0008",
        says: "this waiver of FX0001 suppresses nothing",
        writes: ("waived.b", "def f(x)"),
        files: &[
            RULED,
            RULES,
            ("waived.b", "# waive FX0001: why\ndef f(x)\n  x\nend\n"),
        ],
        locked: false,
    },
];

const RULED: (&str, &str) = (
    "Bluefile",
    "package(\"app\", \"0.1.0\")\n\nrule(\"FX0001\", \"rules.b\", \"none\")\n",
);
const RULES: (&str, &str) = ("rules.b", "@moduledoc \"\"\"\nnone is a rule that finds nothing.\n\n    none(nil) #=> []\n\"\"\"\n\n@doc \"\"\"\nnone finds nothing.\n\n    none(nil) #=> []\n\"\"\"\ndef none(_form)\n  []\nend\n");

fn blue(dir: &Path, args: &[&str]) -> (bool, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_blue"))
        .args(args)
        .current_dir(dir)
        .env_remove("BLUE_PATH")
        .env_remove("BLUE_CONFIG")
        .env_remove("BLUE_TIER")
        .output()
        .expect("spawn");
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.success(), text(&o.stdout), text(&o.stderr))
}

fn written(case: &Case) -> (PathBuf, &'static str) {
    let dir = std::env::temp_dir().join(format!(
        "blue-fix-on-disk-{}-{}",
        std::process::id(),
        case.name
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).expect("mkdir");
    for (path, text) in case.files {
        let at = dir.join(path);
        std::fs::create_dir_all(at.parent().expect("a directory")).expect("mkdir");
        std::fs::write(at, text).expect("write");
    }
    if case.locked {
        let (ok, out, err) = blue(&dir, &["lock"]);
        assert!(ok, "{out}{err}");
    }
    let entry = case.files.last().expect("an entry").0;
    (dir.canonicalize().expect("a directory"), entry)
}

fn found(dir: &Path, entry: &str) -> Vec<serde_json::Value> {
    let (_, out, err) = blue(dir, &["check", "--format", "json", entry]);
    let lines: Vec<serde_json::Value> = out
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    assert!(!out.is_empty() || err.is_empty(), "{err}");
    lines
}

fn applied(dir: &Path, fix: &serde_json::Value) {
    let mut by_file: BTreeMap<PathBuf, Vec<&serde_json::Value>> = BTreeMap::new();
    for e in fix["edits"].as_array().expect("edits") {
        let file = dir.join(e["file"].as_str().expect("an edit names its file"));
        by_file.entry(file).or_default().push(e);
    }
    for (file, mut edits) in by_file {
        let at = |e: &serde_json::Value, k: &str| {
            usize::try_from(e[k].as_u64().expect("a place")).expect("a place")
        };
        let mut text = std::fs::read_to_string(&file).expect("read");
        edits.sort_by_key(|e| std::cmp::Reverse(at(e, "byte_start")));
        for e in edits {
            let range = at(e, "byte_start")..at(e, "byte_end");
            assert_eq!(&text[range.clone()], e["original"], "{}", file.display());
            text.replace_range(range, e["replacement"].as_str().expect("text"));
        }
        std::fs::write(&file, text).expect("write");
    }
    if fix["relock"] == true {
        let (ok, out, err) = blue(dir, &["lock"]);
        assert!(ok, "{out}{err}");
    }
}

#[test]
fn a_fix_in_another_file_is_carried_by_the_json_and_repairs_its_finding() {
    let mut failures = Vec::new();
    for case in CASES {
        let (dir, entry) = written(case);
        let before = found(&dir, entry);
        let is_it = |d: &&serde_json::Value| {
            d["code"] == case.code && d["message"].as_str().is_some_and(|m| m.contains(case.says))
        };
        let Some(d) = before.iter().find(is_it) else {
            failures.push(format!("{}: not raised: {before:#?}", case.name));
            continue;
        };
        if d["fixes"][0].is_null() {
            failures.push(format!("{}: no fix: {d:#}", case.name));
            continue;
        }
        applied(&dir, &d["fixes"][0]);
        let after = std::fs::read_to_string(dir.join(case.writes.0)).expect("read");
        if !after.contains(case.writes.1) {
            failures.push(format!("{}: {} is\n{after}", case.name, case.writes.0));
        }
        let left = found(&dir, entry);
        if left.iter().any(|d| d["code"] == case.code) {
            failures.push(format!("{}: still raised: {left:#?}\n{after}", case.name));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
