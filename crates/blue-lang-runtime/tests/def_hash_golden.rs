use std::path::{Path, PathBuf};

use blue_lang_runtime::def_hash::{hash_program, DOMAIN};
use blue_lang_runtime::pipeline::{check_entry, lower, Checking};
use blue_lang_runtime::uses::{Entry, NoLoader};

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
}

fn golden_path(domain: &str) -> PathBuf {
    golden_dir().join(format!("def_hash.{}.tsv", domain.replace(' ', "-")))
}

fn corpus(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("golden corpus {} unreadable: {e}", dir.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("b"))
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?.to_string();
            Some((name, std::fs::read_to_string(&p).ok()?))
        })
        .collect();
    out.sort();
    assert!(
        out.len() >= 6,
        "the golden corpus shrank to {} files",
        out.len()
    );
    out
}

fn hash_lines(name: &str, src: &str) -> Vec<String> {
    let checked = check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program)
        .unwrap_or_else(|e| panic!("{name} does not check: {e:?}"));
    assert!(
        checked.outcome.ok(),
        "{name}: {:?}",
        checked.outcome.diagnostics
    );
    let hashes = hash_program(&lower(&checked.program, &checked.names));
    let mut lines: Vec<String> = hashes
        .defs()
        .iter()
        .map(|d| format!("{name}\t{}\t{}", d.key, d.hash.hex()))
        .collect();
    lines.sort();
    lines
}

fn computed() -> String {
    let mut text = format!("# domain: {DOMAIN}\n");
    for (name, src) in corpus(&golden_dir().join("corpus")) {
        for line in hash_lines(&name, &src) {
            text.push_str(&line);
            text.push('\n');
        }
    }
    text
}

fn verdict(domain: &str, golden: Option<&str>, computed: &str) -> Result<(), String> {
    let Some(golden) = golden else {
        return Err(format!(
            "no golden for domain {domain:?}: a new domain needs its own golden; write {} with:\n{computed}",
            golden_path(domain).display()
        ));
    };
    if golden == computed {
        return Ok(());
    }
    let changed: Vec<String> = golden
        .lines()
        .zip(computed.lines())
        .filter(|(g, c)| g != c)
        .map(|(g, c)| format!("  golden   {g}\n  computed {c}"))
        .take(10)
        .collect();
    Err(format!(
        "def_hash changed under domain {domain:?} without a domain bump. A definition's hash is its identity across releases, so a change to hashing bumps DOMAIN in crates/blue-lang-runtime/src/def_hash.rs and adds that domain's golden; the old golden stays.\n{}\nthe whole computed golden:\n{computed}",
        changed.join("\n")
    ))
}

fn golden_text(domain: &str) -> Option<String> {
    std::fs::read_to_string(golden_path(domain)).ok()
}

#[test]
fn the_golden_set_is_unchanged_across_releases() {
    if let Err(why) = verdict(DOMAIN, golden_text(DOMAIN).as_deref(), &computed()) {
        panic!("{why}");
    }
}

#[test]
fn an_empty_def_has_a_fixed_hash() {
    let golden = golden_text(DOMAIN).expect("the current domain's golden");
    let recorded = golden
        .lines()
        .find(|l| l.starts_with("empty.b\t%root/nothing\t"))
        .expect("the golden records the empty def");
    let now = hash_lines("empty.b", "def nothing()\nend\n");
    assert_eq!(now, vec![recorded.to_string()]);
}

#[test]
fn a_second_independent_computation_agrees() {
    let first = computed();
    let second = std::thread::spawn(computed)
        .join()
        .expect("second computation");
    assert_eq!(first, second);
}

#[test]
fn a_hash_change_without_a_domain_bump_is_refused() {
    let now = computed();
    assert_eq!(verdict(DOMAIN, Some(&now), &now), Ok(()));
    let drifted = now.replacen("\t", "\tx", 1);
    let why = verdict(DOMAIN, Some(&drifted), &now).unwrap_err();
    assert!(why.contains("without a domain bump"), "{why}");
    let bumped = verdict("blue def_hash v2", None, &now).unwrap_err();
    assert!(bumped.contains("no golden for domain"), "{bumped}");
}
