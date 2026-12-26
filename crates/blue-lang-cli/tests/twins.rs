use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("blue-twins-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        Tree(dir)
    }

    fn write(&self, file: &str, source: &str) -> &Self {
        std::fs::write(self.0.join(file), source).expect("write");
        self
    }

    fn check(&self, file: &str) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_blue"))
            .env_remove("BLUE_CONFIG")
            .env_remove("BLUE_TIER")
            .env_remove("BLUE_DIST")
            .env("BLUE_PATH", blue_lang_pkg::load_path::blue_path_of(&repo()))
            .current_dir(&self.0)
            .args(["check", file])
            .output()
            .expect("spawn");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn b0018(report: &str) -> Vec<&str> {
    report
        .lines()
        .filter(|l| l.contains("error[B0018]"))
        .collect()
}

fn census(path: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(path)
        .expect("word-shapes.tsv")
        .lines()
        .filter_map(|l| l.split('\t').nth(1))
        .filter_map(|w| w.rsplit_once("::").map(|(_, n)| n.to_string()))
        .collect()
}

fn word_census() -> BTreeSet<String> {
    census(&repo().join("bidamas/zenbu/word-shapes.tsv"))
}

const UNLOADED: &str = "xs = [1, 2]\nprint(blue::group_by(xs, (x) -> x))\n";
const LOADED: &str =
    "use(\"shuugou\", [:union])\n\nxs = union([1], [2])\nprint(blue::group_by(xs, (x) -> x))\n";

#[test]
fn empty_a_tree_that_loads_no_twin_gives_no_b0018_for_a_twinned_builtin() {
    let t = Tree::new("empty");
    t.write("b.b", UNLOADED);
    let report = t.check("b.b");
    assert_eq!(b0018(&report), Vec::<&str>::new(), "{report}");
}

#[test]
fn identity_the_census_and_the_verdict_are_the_same_twice_and_whatever_the_file_loads() {
    assert_eq!(word_census(), word_census());
    let t = Tree::new("identity");
    t.write("a.b", LOADED).write("b.b", UNLOADED);
    let loaded = b0018(&t.check("a.b")).len();
    let unloaded = b0018(&t.check("b.b")).len();
    assert_eq!((loaded, unloaded), (0, 0));
    assert_eq!(t.check("b.b"), t.check("b.b"));
}

#[test]
fn independent_every_twinned_builtin_the_census_holds_is_exempt() {
    let words = word_census();
    let t = Tree::new("independent");
    let source: String = words
        .iter()
        .enumerate()
        .map(|(i, w)| format!("v{i} = blue::{w}\n"))
        .collect();
    t.write("all.b", &source);
    let report = t.check("all.b");
    let unknown = report
        .lines()
        .filter(|l| l.contains("error[B0011]") && l.contains("names no builtin"))
        .count();
    let twins = words.len() - unknown;
    assert!(twins > 0, "{report}");
    assert!(words.contains("group_by"));
    assert_eq!(b0018(&report).len(), 0, "{twins} twins: {report}");
}

#[test]
fn control_a_planted_qualifier_with_no_twin_is_refused_by_name() {
    assert!(!word_census().contains("length"));
    let t = Tree::new("control");
    t.write("d.b", "print(blue::length([1]))\n");
    let report = t.check("d.b");
    let refused = b0018(&report);
    assert_eq!(refused.len(), 1, "{report}");
    assert!(
        refused[0].contains("`blue::length` needs no qualifier"),
        "{report}"
    );
}
