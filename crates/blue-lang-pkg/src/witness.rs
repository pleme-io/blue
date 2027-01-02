//! A rule shown by its own witness: the program that breaks it, and the same
//! program after the rule's own fix, computed by applying the fix. The judge
//! of every row (`tests/autofix.rs`) and `blue explain` read this one answer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use blue_lang_check::fixes::apply_in;
use blue_lang_check::{Applicability, Code, Fix, Home, Rule, Then};
use blue_lang_runtime::pipeline::{
    check_entry, form_diagnostics, syntax_diagnostic, syntax_finding, Checking,
};
use blue_lang_runtime::uses::{self, Asked, Entry, Frontend, Loader, PackageMove, Role};

/// The world a rule's witness is checked in: the bidamas it imports, its
/// frontend table, the bidama it is the source of, its role, and the Bluefile
/// it stands beside with the packages that one's lock records.
pub struct World {
    pub imports: &'static [(&'static str, &'static str)],
    pub frontend: Option<&'static str>,
    pub package: Option<&'static str>,
    pub role: Option<&'static str>,
    pub bluefile: Option<String>,
    pub locked: BTreeSet<String>,
    /// What a fix left of each import it edited.
    pub edited: BTreeMap<String, String>,
    /// Where its imports and its Bluefile are said to be.
    pub dir: PathBuf,
}

const WITNESS: &str = "witness.b";

impl World {
    #[must_use]
    pub fn of(r: &Rule) -> Self {
        World {
            imports: r.imports,
            frontend: r.frontend,
            package: r.package,
            role: r.role,
            bluefile: r.bluefile.map(str::to_string),
            locked: BTreeSet::new(),
            edited: BTreeMap::new(),
            dir: PathBuf::new(),
        }
        .as_locked(r.bluefile.is_none())
    }

    /// The world whose lock records every import, as a bidama that is locked
    /// has it, or only the rows its Bluefile writes.
    fn as_locked(mut self, whole: bool) -> Self {
        self.locked = if whole {
            self.imports.iter().map(|(n, _)| (*n).to_string()).collect()
        } else {
            self.rows()
        };
        self
    }

    fn rows(&self) -> BTreeSet<String> {
        self.bluefile
            .as_deref()
            .and_then(|t| crate::bluefile::read_bluefile(t).ok())
            .map(|bf| bf.manifest.needs.into_keys().collect())
            .unwrap_or_default()
    }

    /// The file import `name` is said to be.
    #[must_use]
    pub fn import_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.b"))
    }

    /// The world after `blue lock`: the lock records what `src` uses.
    fn relocked(&mut self, src: &str) {
        self.locked = crate::needs::uses_in([src]);
    }

    /// `src` as a person reads it: with the Bluefile and the lock's `needs`
    /// when the rule judges them.
    fn shown(&self, src: &str) -> String {
        let Some(bluefile) = &self.bluefile else {
            return src.to_string();
        };
        let needs: Vec<&str> = self.locked.iter().map(String::as_str).collect();
        format!(
            "# {}\n{bluefile}\n# {} needs: {needs:?}\n\n# {WITNESS}\n{src}",
            crate::MANIFEST_FILE,
            crate::lock::LOCK_FILE
        )
    }
}

impl Loader for World {
    fn roles(&self, _entry: &Path) -> Vec<Role> {
        let Some(text) = self.bluefile.as_deref() else {
            return Role::named(self.role.unwrap_or(""), "witness");
        };
        crate::bluefile::read_bluefile(text).map_or_else(
            |_| Vec::new(),
            |bf| crate::lock::roles_in(&bf.project, &|p| p == WITNESS),
        )
    }

    fn kept(&self, _entry: &Path) -> bool {
        self.role == Some("kept")
    }

    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.imports
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, src)| {
                let text = self.edited.get(*n).map_or(*src, String::as_str);
                vec![(self.import_path(n).display().to_string(), text.to_string())]
            })
            .ok_or_else(|| format!("no bidama named \"{name}\""))
    }

    fn needs(&self, package: &str, _entry_dir: Option<&Path>) -> Option<BTreeSet<String>> {
        Some(if self.package == Some(package) {
            self.locked.clone()
        } else {
            BTreeSet::new()
        })
    }

    fn children(&self, name: &str) -> Vec<String> {
        let below = format!("{name}/");
        let levels = self.imports.iter().filter(|(n, _)| n.starts_with(&below));
        levels.map(|(n, _)| (*n).to_string()).collect()
    }

    fn version(&self, _package: &str, _entry_dir: Option<&Path>) -> Option<String> {
        Some("0.1.1".to_string())
    }

    fn entry_package(&self, _path: &Path) -> Option<String> {
        self.package.map(str::to_string)
    }

    fn repairs(&self, asked: &Asked<'_>) -> (Vec<(usize, Fix)>, usize) {
        crate::repairs::repairs(asked, self)
    }

    fn judged(&self, word: &str, facts: &serde_json::Value) -> Result<serde_json::Value, String> {
        crate::repairs::judged(word, facts)
    }

    fn bluefile(&self, _entry: &Path, _home: Home) -> Option<(PathBuf, String)> {
        Some((self.dir.join(crate::MANIFEST_FILE), self.bluefile.clone()?))
    }

    fn effects(&self, _entry: &Path) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn moved(&self, name: &str) -> Option<PackageMove> {
        if self.imports.iter().any(|(n, _)| *n == name) {
            return None;
        }
        let tail = format!("/{name}");
        let (new, _) = self.imports.iter().find(|(n, _)| n.ends_with(&tail))?;
        Some(PackageMove {
            old: name.to_string(),
            new: (*new).to_string(),
            since: "0.1.1".to_string(),
            version: Some("0.1.1".to_string()),
        })
    }

    fn frontend(&self, _entry: &Path) -> Option<Frontend> {
        self.frontend.map(|t| Frontend {
            table: Some(("schema.table".to_string(), t.to_string())),
            view: true,
        })
    }
}

fn entry(src: &str) -> Entry<'_> {
    Entry {
        path: Some(Path::new(WITNESS)),
        text: src,
    }
}

/// The codes that fire on `src`.
#[must_use]
pub fn codes(src: &str, loader: &World) -> Vec<Code> {
    if let Some(d) = syntax_diagnostic(src) {
        return vec![d.code];
    }
    let Ok(checked) = check_entry(entry(src), loader, None, Checking::WithTests) else {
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
pub fn all_diagnostics(src: &str, loader: &World) -> Vec<blue_lang_check::Diagnostic> {
    if let Some(d) = syntax_finding(entry(src), loader) {
        return vec![d];
    }
    let Ok(checked) = check_entry(entry(src), loader, None, Checking::WithTests) else {
        return Vec::new();
    };
    let mut counted = checked.outcome.census;
    uses::repair(
        loader,
        entry(src),
        loader.package,
        counted.iter_mut().collect(),
    );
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
        let after = blue_lang_check::fixes::apply_each(text, fixes)?;
        Ok(Self::told(fixes, after))
    }

    fn told(fixes: &[&Fix], after: String) -> Self {
        let machine = |f: &&Fix| f.applicability == Applicability::MachineApplicable;
        Self {
            message: fixes
                .first()
                .map_or_else(String::new, |f| f.message.clone()),
            applicability: if fixes.iter().all(machine) {
                Applicability::MachineApplicable
            } else {
                Applicability::MaybeIncorrect
            },
            after,
        }
    }
}

/// The witness of `r` after the first fix of each of its findings, with
/// neither `r` nor a rule the witness did not break firing on it. What the
/// fix uncovers may be cleared by its own machine fix and by the lock it
/// derives, as `blue check --fix` does when it checks the file again.
///
/// # Errors
///
/// Why the rule's own fix is not a complete repair of its witness.
pub fn repaired(r: &Rule) -> Result<Repaired, String> {
    repaired_in(r.code, World::of(r), r.witness)
}

/// `witness` as `blue explain` shows it: [`World`]'s Bluefile beside it.
#[must_use]
pub fn shown(r: &Rule) -> String {
    World::of(r).shown(r.witness)
}

/// Each import `fixes` edit, with the text they leave it.
fn imports_edited(
    world: &World,
    witness: &str,
    fixes: &[&Fix],
) -> Result<BTreeMap<String, String>, String> {
    let homes: BTreeSet<usize> = fixes
        .iter()
        .flat_map(|f| &f.edits)
        .filter_map(|e| match e.home {
            Home::Form(i) => Some(i),
            _ => None,
        })
        .collect();
    let mut out = BTreeMap::new();
    if homes.is_empty() {
        return Ok(out);
    }
    let checked =
        check_entry(entry(witness), world, None, Checking::WithTests).map_err(|e| e.to_string())?;
    let program = &checked.program;
    for i in homes {
        let at = program
            .owner_of(i)
            .and_then(|id| program.file(id))
            .and_then(|f| f.path.as_deref());
        let (name, src) = world
            .imports
            .iter()
            .find(|(n, _)| at == Some(world.import_path(n).as_path()))
            .ok_or("its fix edits a file no import is")?;
        let text = out.remove(*name).unwrap_or_else(|| (*src).to_string());
        out.insert((*name).to_string(), apply_in(Home::Form(i), &text, fixes)?);
    }
    Ok(out)
}

/// [`repaired`] of any program `code` fires on in `world`.
///
/// # Errors
///
/// As [`repaired`].
pub fn repaired_in(code: Code, mut world: World, witness: &str) -> Result<Repaired, String> {
    let path = Path::new(WITNESS);
    let mut found = all_diagnostics(witness, &world);
    found.retain(|d| d.code == code);
    if let Ok(rewritten) = crate::canonical::format_with(&world, path, witness) {
        blue_lang_check::fixes::complete_with_rewrite(&mut found, &|_| true, witness, &rewritten);
    }
    if found.is_empty() {
        return Err("does not fire on its witness".to_string());
    }
    let best: Vec<&Fix> = found.iter().filter_map(|d| d.fixes.first()).collect();
    if best.len() < found.len() {
        return Err("a diagnostic carries no fix".to_string());
    }
    let before = codes(witness, &world);
    let relock = best.iter().any(|f| f.then == Then::Relock);
    let elsewhere = |f: &&Fix| f.edits.iter().all(|e| e.home != Home::Source);
    let mut out = if best.iter().all(elsewhere) {
        Repaired::told(&best, witness.to_string())
    } else {
        Repaired::told(&best, apply_in(Home::Source, witness, &best)?)
    };
    if let Some(bluefile) = &world.bluefile {
        let packaged = apply_in(Home::Package, bluefile, &best)?;
        world.bluefile = Some(apply_in(Home::Project, &packaged, &best)?);
    }
    world.edited = imports_edited(&world, witness, &best)?;
    if relock {
        world.relocked(&out.after);
    }
    if codes(&out.after, &world).contains(&code) {
        return Err(format!("still fires after its fix:\n{}", out.after));
    }
    if let Ok(written) = crate::canonical::format_with(&world, path, &out.after) {
        out.after = written;
    }
    let raised_in = |text: &str, world: &World| {
        let mut raised = codes(text, world);
        raised.retain(|c| !before.contains(c));
        raised
    };
    let mut raised = raised_in(&out.after, &world);
    if !raised.is_empty() {
        let next = all_diagnostics(&out.after, &world);
        if next.iter().any(|d| {
            d.fixes.iter().any(|f| {
                f.then == Then::Relock && f.applicability == Applicability::MachineApplicable
            })
        }) {
            world.relocked(&out.after);
        }
        let (swept, _) = blue_lang_check::fixes::apply_machine_fixes(&next, &|_| true, &out.after);
        out.after = crate::canonical::format_with(&world, path, &swept).unwrap_or(swept);
        raised = raised_in(&out.after, &world);
    }
    if !raised.is_empty() {
        return Err(format!("its fix raises {raised:?}:\n{}", out.after));
    }
    out.after = world.shown(&out.after);
    Ok(out)
}
