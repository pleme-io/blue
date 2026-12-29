//! `blue check --fix`: every MACHINE-APPLICABLE fix a check found, applied to
//! one file's text. One function, so the CLI's `--fix` and an editor's "fix
//! all" rewrite a file identically.

use crate::{Applicability, Code, Diagnostic, Edit, Fix, Home};
use tatara_lisp::Span;

/// Apply every machine-applicable fix of `diagnostics` whose diagnostic
/// `in_file` says belongs to `text`'s file, by top-level index.
///
/// An edit applies only when its span still holds `original`, and only when it
/// overlaps no edit already taken; the rest are skipped, never forced. Returns
/// the rewritten text and the number of fixes applied.
#[must_use]
pub fn apply_machine_fixes(
    diagnostics: &[Diagnostic],
    in_file: &dyn Fn(usize) -> bool,
    text: &str,
) -> (String, usize) {
    apply_fixes(
        diagnostics
            .iter()
            .map(|d| (d.top_level, d.fixes.as_slice())),
        in_file,
        text,
    )
}

/// `text` after every one of `fixes`, whatever its applicability: a fix is
/// shown by what it leaves. An edit two of them share is made once.
///
/// # Errors
///
/// No edit to make, or one that does not fit the text or overlaps another.
pub fn apply_each(text: &str, fixes: &[&Fix]) -> Result<String, String> {
    if fixes.iter().all(|f| f.edits.is_empty()) {
        return Err("its fix carries no edit".to_string());
    }
    apply_in(Home::Source, text, fixes)
}

/// `text`, the file `home` names, after the edits every one of `fixes` makes
/// in it: `text` itself when none does.
///
/// # Errors
///
/// An edit that does not fit the text or overlaps another.
pub fn apply_in(home: Home, text: &str, fixes: &[&Fix]) -> Result<String, String> {
    let mut edits: Vec<&Edit> = fixes
        .iter()
        .flat_map(|f| &f.edits)
        .filter(|e| e.home == home)
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse((e.span.start, e.span.end)));
    edits.dedup_by(|a, b| a.span == b.span && a.replacement == b.replacement);
    let mut out = text.to_string();
    let mut floor = usize::MAX;
    for e in edits {
        if e.span.end > floor || out.get(e.span.start..e.span.end) != Some(e.original.as_str()) {
            return Err(format!("an edit does not apply: {:?}", e.original));
        }
        out.replace_range(e.span.start..e.span.end, &e.replacement);
        floor = e.span.start;
    }
    Ok(out)
}

/// [`apply_machine_fixes`] over any reported fixes, each with the top-level
/// form it arose in: a registry diagnostic's, or a project rule's finding's.
#[must_use]
pub fn apply_fixes<'a>(
    reported: impl IntoIterator<Item = (usize, &'a [Fix])>,
    in_file: &dyn Fn(usize) -> bool,
    text: &str,
) -> (String, usize) {
    let mut edits: Vec<(Span, &str)> = Vec::new();
    let mut applied = 0;
    for (top_level, fixes) in reported {
        if !in_file(top_level) {
            continue;
        }
        for fix in fixes
            .iter()
            .filter(|f| f.applicability == Applicability::MachineApplicable)
            .filter(|f| !f.edits.is_empty() && !at_the_door(f))
        {
            // An edit another fix already queued, exactly (two moved names
            // adding the same `use`), is shared rather than a conflict.
            let queued = |e: &Edit, edits: &[(Span, &str)]| {
                edits
                    .iter()
                    .any(|(s, r)| *s == e.span && *r == e.replacement.as_str())
            };
            let fits = fix.edits.iter().all(|e| {
                queued(e, &edits)
                    || (text.get(e.span.start..e.span.end) == Some(e.original.as_str())
                        && !edits
                            .iter()
                            .any(|(s, _)| e.span.start < s.end && s.start < e.span.end))
            });
            if !fits {
                continue;
            }
            for e in &fix.edits {
                if !queued(e, &edits) {
                    edits.push((e.span, e.replacement.as_str()));
                }
            }
            applied += 1;
            // One fix per diagnostic: the best one.
            break;
        }
    }
    edits.sort_by_key(|(s, _)| std::cmp::Reverse(s.start));
    let mut out = text.to_string();
    for (span, replacement) in edits {
        out.replace_range(span.start..span.end, replacement);
    }
    (out, applied)
}

/// Does applying `fix` write more than the file its finding is in: the
/// Bluefile, or the lock? `blue check --fix` does that at its door, after the
/// file's own edits.
#[must_use]
pub fn at_the_door(fix: &Fix) -> bool {
    fix.relock || fix.edits.iter().any(|e| e.home != Home::Source)
}

/// What a rewrite fix says it does.
pub const REWRITE: &str = "rewrite the file as `blue fmt --write` writes it";

/// Give each diagnostic `in_file` of a rule whose fix is the formatter's, and
/// that carries no edit of its own, one machine-applicable fix: a single edit
/// that replaces `text` with `rewritten`, the file as `blue fmt --write`
/// writes it. So every such diagnostic carries a concrete edit a reader can
/// apply from the diagnostic alone. Nothing is added when `rewritten` is
/// `text`.
pub fn complete_with_rewrite(
    diagnostics: &mut [Diagnostic],
    in_file: &dyn Fn(usize) -> bool,
    text: &str,
    rewritten: &str,
) {
    if rewritten == text {
        return;
    }
    for d in diagnostics.iter_mut() {
        if d.code.rule().fix != crate::FixKind::Machine
            || !in_file(d.top_level)
            || d.fixes.iter().any(|f| !f.edits.is_empty())
        {
            continue;
        }
        d.fixes.push(Fix {
            relock: false,
            message: REWRITE.to_string(),
            edits: vec![Edit {
                home: crate::Home::Source,
                span: Span::new(0, text.len()),
                original: text.to_string(),
                replacement: rewritten.to_string(),
            }],
            applicability: Applicability::MachineApplicable,
        });
    }
}

/// The rules (HORIZON H9) that have a fix which is not yet a complete repair
/// of their own witness. With the rules that still owe one
/// ([`crate::rules::OWED`]) they are the repair census: it only shrinks
/// (`every_rule_outside_the_census_is_repaired_by_its_own_diagnostic`).
pub const PARTIAL: &[Code] = &[
    Code::B0019,
    Code::B0056,
    Code::B0057,
    Code::B0058,
    Code::B0062,
];

const _: () = {
    let mut i = 0;
    while i < PARTIAL.len() {
        assert!(
            PARTIAL[i] as usize <= crate::rules::LAST_OWED as usize,
            "a new rule's fix repairs its witness"
        );
        i += 1;
    }
};

/// Is `code` in the repair census?
#[must_use]
pub fn unrepaired(code: Code) -> bool {
    code.rule().owes_its_fix() || PARTIAL.contains(&code)
}
