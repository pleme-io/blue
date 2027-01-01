use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::{Entry, NoLoader};
use std::path::Path;

fn messages(path: &Path, text: &str) -> Vec<String> {
    let entry = Entry {
        path: Some(path),
        text,
    };
    let checked = check_entry(entry, &NoLoader, None, Checking::WithTests).expect("checks");
    checked
        .outcome
        .diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn a_bluefile_binds_the_manifest_vocabulary() {
    let ms = messages(
        Path::new("/repo/Bluefile"),
        "package(\"demo\", \"0.1.0\", :public)\nsource(\"bidama-demo\", \"github:pleme-io/bidama-demo\", \"bidamas\")\n",
    );
    let unbound: Vec<&String> = ms.iter().filter(|m| m.contains("unbound name")).collect();
    assert!(
        unbound.is_empty(),
        "manifest words unbound in a Bluefile: {unbound:?}"
    );
}
#[test]
fn a_program_calling_a_manifest_word_stays_unbound() {
    let ms = messages(
        Path::new("/repo/main.b"),
        "source(\"bidama-demo\", \"github:pleme-io/bidama-demo\", \"bidamas\")\n",
    );
    assert!(
        ms.iter().any(|m| m.contains("unbound name `source`")),
        "a program gained the manifest vocabulary: {ms:?}"
    );
}
