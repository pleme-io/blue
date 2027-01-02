use blue_lang_check::Code;
use blue_lang_pkg::load_path::LoadPath;
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::Entry;
use std::path::{Path, PathBuf};

const BARE: &str = "def secret(path)\n  path\nend\n";
const TOLD: &str =
    "@doc \"\"\"\nsecret: The secret in a file.\n\"\"\"\ndef secret(path)\n  path\nend\n";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("blue-kept-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tools")).expect("a scratch directory");
    dir
}

fn codes(dir: &Path, text: &str) -> Vec<Code> {
    let path = dir.join("tools/bot.b");
    std::fs::write(&path, text).expect("writes the program");
    let entry = Entry {
        path: Some(&path),
        text,
    };
    check_entry(entry, &LoadPath::default(), None, Checking::WithTests)
        .expect("checks")
        .outcome
        .diagnostics
        .iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn a_program_a_repository_holds_says_what_its_definitions_are_for() {
    let dir = scratch("repository");
    std::fs::create_dir_all(dir.join(".git")).expect("a repository");
    assert_eq!(codes(&dir, BARE), vec![Code::B0104]);
    assert_eq!(codes(&dir, TOLD), vec![]);
    assert_eq!(codes(&dir, "N = 3\n"), vec![Code::B0104]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_program_a_locked_project_holds_does_too() {
    let dir = scratch("project");
    std::fs::write(dir.join("Bluefile.lock"), "{}").expect("a lock");
    assert_eq!(codes(&dir, BARE), vec![Code::B0104]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_nobody_keeps_is_free_to_say_nothing() {
    let dir = scratch("loose");
    assert_eq!(codes(&dir, BARE), vec![]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_waiver_with_its_reason_stands() {
    let dir = scratch("waived");
    std::fs::create_dir_all(dir.join(".git")).expect("a repository");
    let text = format!("# waive B0104: a recorded answer, kept as it was given\n{BARE}");
    assert_eq!(codes(&dir, &text), vec![]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_name_built_up_line_by_line_is_described_once() {
    let dir = scratch("built-up");
    std::fs::create_dir_all(dir.join(".git")).expect("a repository");
    let built = "n = 1\n\nn = n + 1\n";
    let told = format!("@doc \"\"\"\nn: A count, built up below.\n\"\"\"\n{built}");
    assert_eq!(codes(&dir, built), vec![Code::B0104]);
    assert_eq!(codes(&dir, &told), vec![]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_text_with_no_file_behind_its_name_is_not_kept_yet() {
    let dir = scratch("draft");
    std::fs::create_dir_all(dir.join(".git")).expect("a repository");
    let path = dir.join("tools/draft.b");
    let entry = Entry {
        path: Some(&path),
        text: BARE,
    };
    let checked = check_entry(entry, &LoadPath::default(), None, Checking::WithTests);
    assert!(checked.expect("checks").outcome.diagnostics.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
