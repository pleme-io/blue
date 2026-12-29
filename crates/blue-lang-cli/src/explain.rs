//! `blue explain CODE`: a rule, the program that breaks it and that program
//! after the rule's own fix. A registry row and a project's rule are one JSON
//! shape, and the text is read off it.

use blue_lang_pkg::project_rules::{discover, repaired};
use blue_lang_pkg::witness::Repaired;
use serde_json::{json, Value as Json};

use crate::CliError;

fn with_repair(mut shown: Json, repaired: Result<Repaired, String>) -> Json {
    let (after, applicability, fix, why) = match repaired {
        Ok(r) => (
            Some(r.after),
            Some(r.applicability.label()),
            Some(r.message),
            None,
        ),
        Err(why) => (None, None, None, Some(why)),
    };
    shown["after"] = json!(after);
    shown["applicability"] = json!(applicability);
    shown["fix"] = json!(fix);
    shown["why"] = json!(why);
    shown
}

/// A row of blue's registry.
pub fn rule(r: &blue_lang_check::Rule) -> Json {
    let owed = r.owes_its_fix();
    let shown = json!({
        "code": r.code.as_str(),
        "slug": r.slug,
        "severity": r.severity.label(),
        "law": r.law,
        "explanation": r.explanation,
        "file": null,
        "owed": owed,
        "before": blue_lang_pkg::witness::shown(r),
    });
    let repaired = if owed {
        Err("this rule has no fix yet".to_string())
    } else {
        blue_lang_pkg::witness::repaired(r)
            .map_err(|_| "its fix does not repair this witness by itself".to_string())
    };
    with_repair(shown, repaired)
}

/// The project's rule `code`, read from the Bluefiles at and above the
/// working directory; `None` when none declares it.
pub fn project(code: &str) -> Result<Option<Json>, CliError> {
    let here = std::path::Path::new(blue_lang_pkg::MANIFEST_FILE);
    let rules = discover(here).map_err(|e| CliError::Pkg(e.to_string()))?;
    let Some(r) = rules.iter().find(|r| r.code.as_str() == code) else {
        return Ok(None);
    };
    let shown = json!({
        "code": r.code.as_str(),
        "slug": r.def.replace('_', "-"),
        "severity": r.severity.label(),
        "law": null,
        "explanation": null,
        "file": r.file.display().to_string(),
        "owed": false,
        "before": r.witness,
    });
    let loader = blue_lang_pkg::load_path::LoadPath::for_entry(&r.file);
    let steps = blue_lang_runtime::project_rules::RULE_STEPS;
    let repaired = match repaired(r, &loader, steps) {
        Ok(Some(done)) => Ok(done),
        Ok(None) => Err("its `rule` row declares no witness".to_string()),
        Err(failure) => Err(failure.to_string()),
    };
    Ok(Some(with_repair(shown, repaired)))
}

fn block(out: &mut Vec<String>, title: &str, program: &str) {
    out.extend([String::new(), title.to_string(), String::new()]);
    out.extend(program.lines().map(|l| format!("    {l}")));
}

/// What a person reads.
pub fn text(shown: &Json) -> String {
    let said = |key: &str| shown[key].as_str();
    let mut out = vec![format!(
        "{} {} ({})",
        said("code").unwrap_or_default(),
        said("slug").unwrap_or_default(),
        said("severity").unwrap_or_default()
    )];
    for (label, key) in [
        ("Law: ", "law"),
        ("", "explanation"),
        ("Rule file: ", "file"),
    ] {
        if let Some(line) = said(key) {
            out.extend([String::new(), format!("{label}{line}")]);
        }
    }
    if let Some(before) = said("before") {
        block(&mut out, "Example that violates it:", before);
    }
    if let Some(after) = said("after") {
        let does = said("fix").unwrap_or_default();
        let who = if said("applicability") == Some("machine-applicable") {
            "`blue check --fix` applies it"
        } else {
            "a suggestion, never applied by `blue check --fix`"
        };
        block(&mut out, &format!("After its fix ({does}; {who}):"), after);
    }
    if let Some(why) = said("why") {
        out.extend([String::new(), format!("No repair to show: {why}.")]);
    }
    out.push(String::new());
    out.join("\n")
}
