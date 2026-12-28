//! A rule shown by its own witness: the program that breaks it, and the same
//! program after the rule's own fix, computed by applying the fix. The judge
//! of every row (`tests/autofix.rs`) and `blue explain` read this one answer.

use std::path::Path;

use blue_lang_check::{Applicability, Code, Diagnostic, Fix, Rule};
use blue_lang_runtime::pipeline::{check_entry, form_diagnostics, syntax_diagnostic, Checking};
use blue_lang_runtime::uses::{Entry, Loader};

/// The world a rule's witness is checked in: the bidamas it imports, its
/// frontend table, the bidama it is the source of and its role.
pub struct Imports(
    pub &'static [(&'static str, &'static str)],
    pub Option<&'static str>,
    pub Option<&'static str>,
    pub Option<&'static str>,
);

impl Loader for Imports {
    fn roles(&self, _entry: &Path) -> Vec<blue_lang_runtime::uses::Role> {
        blue_lang_runtime::uses::Role::named(self.3.unwrap_or(""), "witness")
    }

    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, src)| vec![(format!("{n}.b"), (*src).to_string())])
            .ok_or_else(|| format!("no bidama named \"{name}\""))
    }

    fn needs(
        &self,
        _package: &str,
        _entry_dir: Option<&Path>,
    ) -> Option<std::collections::BTreeSet<String>> {
        Some(std::collections::BTreeSet::new())
    }

    fn children(&self, name: &str) -> Vec<String> {
        let below = format!("{name}/");
        let levels = self.0.iter().filter(|(n, _)| n.starts_with(&below));
        levels.map(|(n, _)| (*n).to_string()).collect()
    }

    fn version(&self, _package: &str, _entry_dir: Option<&Path>) -> Option<String> {
        Some("0.1.1".to_string())
    }

    fn entry_package(&self, _path: &Path) -> Option<String> {
        self.2.map(str::to_string)
    }

    fn repairs(
        &self,
        text: &str,
        found: &[&blue_lang_check::Diagnostic],
        package: bool,
    ) -> Vec<(usize, blue_lang_check::Fix)> {
        crate::repairs::repairs(text, found, package, self).unwrap_or_default()
    }

    fn moved(&self, name: &str) -> Option<blue_lang_runtime::uses::PackageMove> {
        if self.0.iter().any(|(n, _)| *n == name) {
            return None;
        }
        let tail = format!("/{name}");
        let (new, _) = self.0.iter().find(|(n, _)| n.ends_with(&tail))?;
        Some(blue_lang_runtime::uses::PackageMove {
            old: name.to_string(),
            new: (*new).to_string(),
            since: "0.1.1".to_string(),
            version: Some("0.1.1".to_string()),
        })
    }

    fn frontend(&self, _entry: &Path) -> Option<blue_lang_runtime::uses::Frontend> {
        self.1.map(|t| blue_lang_runtime::uses::Frontend {
            table: Some(("schema.table".to_string(), t.to_string())),
            view: true,
        })
    }
}

/// The codes that fire on `src`.
#[must_use]
pub fn codes(src: &str, loader: &Imports) -> Vec<Code> {
    if let Some(d) = syntax_diagnostic(src) {
        return vec![d.code];
    }
    let Ok(checked) = check_entry(
        Entry {
            path: Some(Path::new("witness.b")),
            text: src,
        },
        loader,
        None,
        Checking::WithTests,
    ) else {
        return Vec::new();
    };
    checked
        .outcome
        .diagnostics
        .iter()
        .chain(&checked.outcome.census)
        .chain(&form_diagnostics(src))
        .map(|d| d.code)
        .collect()
}

/// Every diagnostic of `src`, reported, counted or the formatter's.
#[must_use]
pub fn all_diagnostics(src: &str, loader: &Imports) -> Vec<blue_lang_check::Diagnostic> {
    if let Some(mut d) = syntax_diagnostic(src) {
        blue_lang_runtime::uses::repair(loader, src, false, vec![&mut d]);
        return vec![d];
    }
    let Ok(checked) = check_entry(
        Entry {
            path: Some(Path::new("witness.b")),
            text: src,
        },
        loader,
        None,
        Checking::WithTests,
    ) else {
        return Vec::new();
    };
    let mut counted = checked.outcome.census;
    let package = loader.2.is_some();
    blue_lang_runtime::uses::repair(loader, src, package, counted.iter_mut().collect());
    let mut all = checked.outcome.diagnostics;
    all.extend(counted);
    all.extend(form_diagnostics(src));
    all
}

/// A witness repaired by the fix of the rule it breaks.
#[derive(Clone, Debug, PartialEq)]
pub struct Repaired {
    /// What the fix says it does.
    pub message: String,
    pub applicability: Applicability,
    /// The program the fix leaves, formatted.
    pub after: String,
}

impl Repaired {
    /// Apply `fixes`, one per finding, to `text`.
    ///
    /// # Errors
    ///
    /// Why they do not apply.
    pub fn of(text: &str, fixes: &[&Fix]) -> Result<Self, String> {
        let machine = |f: &&Fix| f.applicability == Applicability::MachineApplicable;
        Ok(Self {
            message: fixes
                .first()
                .map_or_else(String::new, |f| f.message.clone()),
            applicability: if fixes.iter().all(machine) {
                Applicability::MachineApplicable
            } else {
                Applicability::MaybeIncorrect
            },
            after: blue_lang_check::fixes::apply_each(text, fixes)?,
        })
    }
}

/// The witness of `r` after the first fix of each of its findings, with
/// neither `r` nor a rule the witness did not break firing on it. What the
/// fix uncovers may be cleared by its own machine fix, as `blue check --fix`
/// does when it checks the file again.
///
/// # Errors
///
/// Why the rule's own fix is not a complete repair of its witness.
pub fn repaired(r: &Rule) -> Result<Repaired, String> {
    let loader = Imports(r.imports, r.frontend, r.package, r.role);
    let path = Path::new("witness.b");
    let mut found = all_diagnostics(r.witness, &loader);
    found.retain(|d| d.code == r.code);
    if let Ok(rewritten) = crate::canonical::format_with(&loader, path, r.witness) {
        blue_lang_check::fixes::complete_with_rewrite(&mut found, &|_| true, r.witness, &rewritten);
    }
    if found.is_empty() {
        return Err("does not fire on its witness".to_string());
    }
    let best: Vec<&Fix> = found.iter().filter_map(|d| d.fixes.first()).collect();
    if best.len() < found.len() {
        return Err("a diagnostic carries no fix".to_string());
    }
    let mut out = Repaired::of(r.witness, &best)?;
    let fires = |text: &str| {
        all_diagnostics(text, &loader)
            .iter()
            .any(|d| d.code == r.code)
    };
    if fires(&out.after) {
        return Err(format!("still fires after its fix:\n{}", out.after));
    }
    if let Ok(written) = crate::canonical::format_with(&loader, path, &out.after) {
        out.after = written;
    }
    let before = codes(r.witness, &loader);
    let raised_in = |text: &str| {
        let mut raised = codes(text, &loader);
        raised.retain(|c| !before.contains(c));
        raised
    };
    let mut raised = raised_in(&out.after);
    if !raised.is_empty() {
        let next = all_diagnostics(&out.after, &loader);
        let (swept, _) = blue_lang_check::fixes::apply_machine_fixes(&next, &|_| true, &out.after);
        raised = raised_in(&swept);
        out.after = swept;
    }
    if !raised.is_empty() {
        return Err(format!("its fix raises {raised:?}:\n{}", out.after));
    }
    Ok(out)
}
