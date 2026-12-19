//! The goals pass's contract (Track V, V2): every partial operation the
//! IR carries becomes a named obligation, and a program with no partial
//! site owes none. Drives the real pipeline like `lowering.rs` — check,
//! lower, then `goals` — so a change in what lowers to `+` or a field
//! read fails here rather than downstream.

use blue_lang_ir::{goals, lower};
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::{Entry, Loader};

struct Fixed(Vec<(&'static str, &'static str)>);

impl Loader for Fixed {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, src)| vec![(format!("{n}.b"), (*src).to_string())])
            .ok_or_else(|| format!("no package named `{name}`"))
    }
}

fn modules_of(src: &str) -> Vec<blue_lang_ir::Module> {
    let checked = check_entry(
        Entry::anonymous(src),
        &blue_lang_runtime::uses::NoLoader,
        None,
        Checking::Program,
    )
    .expect("the program checks");
    assert!(checked.outcome.ok());
    lower(&checked).expect("the program lowers")
}

#[test]
fn an_addition_owes_an_overflow_goal() {
    let found = goals(&modules_of("def f(a, b)\n  a + b\nend\n"));
    assert!(
        found.iter().any(|g| g.op == "overflow"),
        "no overflow goal for `a + b`: {found:?}"
    );
}

#[test]
fn a_field_read_owes_a_presence_goal() {
    let found = goals(&modules_of("def g(r)\n  r.x\nend\n"));
    assert!(
        found.iter().any(|g| g.op == "field_present"),
        "no presence goal for `r.x`: {found:?}"
    );
}

#[test]
fn every_goal_names_its_function() {
    let found = goals(&modules_of("def f(a, b)\n  a + b\nend\n"));
    assert!(
        found.iter().all(|g| g.function.contains("f")),
        "a goal lost its function: {found:?}"
    );
}

#[test]
fn a_total_program_owes_no_goal() {
    let found = goals(&modules_of("def h(a)\n  to_s(a)\nend\n"));
    assert!(
        found.is_empty(),
        "a program with no partial site owes goals: {found:?}"
    );
}
