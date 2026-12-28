use blue_lang_check::{Code, FixKind, RULES};
use blue_lang_pkg::witness::{all_diagnostics, codes, repaired, Imports};
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::Entry;
use std::path::Path;

const FIRST_SPELLING_RULE: &str = "B0023";

/// Machine-fixed rules past the first spelling rule whose fix is an edit the
/// diagnostic carries, which `blue check --fix` applies, not a spelling
/// `blue fmt --write` derives: B0074 rewrites a moved bidama's path, read
/// from the root's Bluefile, as B0021 rewrites a renamed word. B0076, B0077
/// and B0078 rewrite a name or an import from what resolution found: the
/// level a qualifier reaches, the levels a `use` form imports.
const CHECK_FIX_RULES: &[Code] = &[
    Code::B0074,
    Code::B0076,
    Code::B0077,
    Code::B0078,
    Code::B0101,
];

#[test]
fn every_machine_fixed_spelling_rule_is_fixed_by_fmt_write() {
    let mut failures = Vec::new();
    for r in RULES.iter().filter(|r| {
        r.fix == FixKind::Machine
            && r.code.as_str() >= FIRST_SPELLING_RULE
            && !blue_lang_check::data_laws::CODES.contains(&r.code)
            && r.package.is_none()
            && !CHECK_FIX_RULES.contains(&r.code)
    }) {
        let loader = Imports(r.imports, r.frontend, None, r.role);
        let path = Path::new("witness.b");
        let written = match blue_lang_pkg::canonical::format_with(&loader, path, r.witness) {
            Ok(w) => w,
            Err(e) => {
                failures.push(format!("{}: fmt refused the witness: {e}", r.code));
                continue;
            }
        };
        if written.trim_end() == r.witness.trim_end() {
            failures.push(format!(
                "{}: fmt --write left the witness unchanged",
                r.code
            ));
            continue;
        }
        let after = codes(&written, &loader);
        if after.contains(&r.code) {
            failures.push(format!(
                "{}: still fires after fmt --write: {after:?}\n{written}",
                r.code
            ));
        }
        let again = blue_lang_pkg::canonical::format_with(&loader, path, &written)
            .unwrap_or_else(|e| panic!("{}: second fmt refused: {e}", r.code));
        if again.trim_end() != written.trim_end() {
            failures.push(format!(
                "{}: fmt --write is not idempotent on its witness:\n{written}---\n{again}",
                r.code
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_rule_that_owes_its_fix_offers_no_rewrite_of_its_witness() {
    for r in RULES.iter().filter(|r| r.fix == FixKind::Owed) {
        let loader = Imports(r.imports, r.frontend, r.package, r.role);
        let Ok(written) =
            blue_lang_pkg::canonical::format_with(&loader, Path::new("witness.b"), r.witness)
        else {
            continue;
        };
        assert!(
            codes(&written, &loader).contains(&r.code),
            "{}: a rule with no fix stopped firing after fmt --write",
            r.code
        );
    }
}

fn diagnostics(src: &str, loader: &Imports) -> Vec<blue_lang_check::Diagnostic> {
    check_entry(
        Entry {
            path: Some(Path::new("witness.b")),
            text: src,
        },
        loader,
        None,
        Checking::WithTests,
    )
    .map(|c| c.outcome.diagnostics)
    .unwrap_or_else(|e| panic!("{src:?}: {e}"))
}

#[test]
fn every_carried_machine_fix_repairs_its_witness() {
    let mut failures = Vec::new();
    let mut seen = 0;
    for r in RULES.iter().filter(|r| r.fixes.is_some()) {
        seen += 1;
        let src = r.fixes.unwrap_or_default();
        let loader = Imports(r.imports, r.frontend, r.package, r.role);
        let path = Path::new("witness.b");
        let found = diagnostics(src, &loader);
        let carried = found.iter().any(|d| {
            d.code == r.code
                && d.fixes
                    .iter()
                    .any(|f| f.applicability == blue_lang_check::Applicability::MachineApplicable)
        });
        if !carried {
            failures.push(format!(
                "{}: no machine fix on its fix witness: {found:?}",
                r.code
            ));
            continue;
        }
        let (fixed, applied) = blue_lang_check::fixes::apply_machine_fixes(&found, &|_| true, src);
        if applied == 0 {
            failures.push(format!("{}: the fix did not apply", r.code));
            continue;
        }
        let written = blue_lang_pkg::canonical::format_with(&loader, path, &fixed)
            .unwrap_or_else(|e| panic!("{}: fmt refused the fixed witness: {e}\n{fixed}", r.code));
        if written != fixed {
            failures.push(format!(
                "{}: the fixed witness is not canonical:\n{fixed}---\n{written}",
                r.code
            ));
        }
        let after = codes(&fixed, &loader);
        if after.contains(&r.code) {
            failures.push(format!(
                "{}: still fires after --fix: {after:?}\n{fixed}",
                r.code
            ));
        }
    }
    assert!(seen > 0, "no rule names a fix witness");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_rule_outside_the_census_is_repaired_by_its_own_diagnostic() {
    let mut failures = Vec::new();
    for r in RULES {
        match (repaired(r), blue_lang_check::fixes::unrepaired(r.code)) {
            (Err(e), false) => failures.push(format!(
                "{}: its diagnostic is not a complete repair ({e}); give it one that is",
                r.code
            )),
            (Ok(_), true) => failures.push(format!(
                "{}: its diagnostic now repairs its witness; its row says so, and PARTIAL and OWED leave it out",
                r.code
            )),
            _ => {}
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_printed_fix_command_does_what_it_says() {
    let mut failures = Vec::new();
    for r in RULES.iter().filter(|r| r.code != Code::B0019) {
        let loader = Imports(r.imports, r.frontend, r.package, r.role);
        let found = all_diagnostics(r.witness, &loader);
        let printed = found.iter().any(|d| {
            d.code == r.code && blue_lang_check::evolution::fix_command(d, "witness.b").is_some()
        });
        if !printed {
            continue;
        }
        let (fixed, _) = blue_lang_check::fixes::apply_machine_fixes(&found, &|_| true, r.witness);
        let written =
            blue_lang_pkg::canonical::format_with(&loader, Path::new("witness.b"), &fixed)
                .unwrap_or(fixed);
        if codes(&written, &loader).contains(&r.code) {
            failures.push(format!(
                "{}: a command is printed and repairs nothing",
                r.code
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
