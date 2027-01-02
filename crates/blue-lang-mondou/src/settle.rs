//! What `blue check --fix` decides by itself, and what it leaves.
//!
//! A fix its author calls maybe-incorrect is applied only when a proof holds
//! on a copy of this file ([`Proof`]). Which fix is never applied, which of
//! two right ones is better and what a missing fact asks are blue's to say
//! (`zenbu/cli/judge.b`, through [`Loader::judged`]); this module proves,
//! measures and writes the copy. It never writes a file.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use blue_lang_check::names::Target;
use blue_lang_check::{fixes, Applicability, Claim, Code, Diagnostic, Fix, Home, Then};
use blue_lang_runtime::def_hash::{defined, Meaning};
use blue_lang_runtime::pipeline::{check_entry_bare, in_entry, Checked, Checking};
use blue_lang_runtime::uses::{Entry, Loader, ResolvedProgram};
use blue_lang_syntax::{doc, Span};
use serde_json::{json, Value as Json};

mod joint;

/// Why a fix is right on this file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proof {
    /// The program means what it meant, names aside, and offers what it did.
    Same,
    /// The author of the rule lists every way there is, and the check refuses
    /// all but this one.
    Only(String),
    /// The tests, by title, that pass with it, and fail with every other
    /// choice and with the program as it was written.
    Told(Vec<String>),
    /// The value is one the program's author wrote, there.
    Fact(String),
}

impl Proof {
    /// `same`, `only`, `told` or `fact`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Proof::Same => "same",
            Proof::Only(_) => "only",
            Proof::Told(_) => "told",
            Proof::Fact(_) => "fact",
        }
    }
}

impl std::fmt::Display for Proof {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Proof::Same => write!(f, "same program: every definition and test keeps its tree"),
            Proof::Only(why) => write!(f, "the only one left: {why}"),
            Proof::Told(titles) => write!(
                f,
                "decided by your tests: {} can pass only with this choice",
                titles
                    .iter()
                    .map(|t| format!("\"{t}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Proof::Fact(source) => write!(f, "the author's own value, from {source}"),
        }
    }
}

/// One fix applied, and why it was right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub id: String,
    pub code: Code,
    /// Where the finding stood in the text it was found in.
    pub span: Span,
    pub message: String,
    pub proof: Proof,
    /// What set it before the next of equal worth, when there was one.
    pub why: Option<String>,
}

/// One fix a person may choose.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// Names this fix of this finding while neither changes.
    pub id: String,
    pub fix: Fix,
    pub reason: String,
}

/// What kind of help a finding waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wait {
    /// A choice, best first.
    Pick,
    /// The answer to a question, written at the finding.
    Fact(String),
    /// A decision no tool takes, and why.
    Never(String),
    /// The next run: this one stopped before it looked for a fix.
    Untried,
}

impl Wait {
    /// `pick`, `fact`, `never` or `untried`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Wait::Pick => "pick",
            Wait::Fact(_) => "fact",
            Wait::Never(_) => "never",
            Wait::Untried => "untried",
        }
    }
}

/// One finding no fix was applied to.
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub id: String,
    pub finding: Diagnostic,
    /// The rule only counts here: the file is not refused for it.
    pub counted: bool,
    pub wait: Wait,
    pub choices: Vec<Choice>,
}

/// One pass over a file: its new text when a proof held, and what is left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settled {
    pub text: Option<String>,
    pub applied: Vec<Applied>,
    pub left: Vec<Left>,
    /// Fixes no proof was tried for, past [`Limits::proofs`].
    pub untried: usize,
    /// Fixes tried on a copy.
    pub tried: usize,
    /// Findings a rule only counts, not judged yet: while the file is refused
    /// for something else, that fault may be the only reason for them.
    pub later: usize,
}

/// What the tests of a program showed, by title. A test that needs the host
/// or was stopped is in neither.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    pub passed: BTreeSet<String>,
    pub failed: BTreeSet<String>,
}

/// Runs the tests of a program with no host, each within a number of steps.
pub type Tests<'a> = &'a dyn Fn(&Checked, usize) -> Ran;

/// Is the program refused for something its tests could miss or trip on?
fn refused(checked: &Checked) -> bool {
    !checked.outcome.ok() && checked.outcome.diagnostics.iter().any(|d| hides(d.code))
}

/// Can a finding of `code` be why a test or a call goes unseen? A doc that is
/// missing (B0056 to B0060, B0104) or a test that is (B0083 to B0097) hides neither.
fn hides(code: Code) -> bool {
    let of = |from: &str, to: &str| (from..=to).contains(&code.as_str());
    !of("B0056", "B0060") && !of("B0083", "B0097") && code != Code::B0104
}

/// How many times one fix of everything rewrites a file. Every round leaves
/// fewer findings, so this only bounds a file with more than anyone reads.
pub const ROUNDS: usize = 256;

/// What one pass may spend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Fixes checked on a copy.
    pub proofs: usize,
    /// Steps each test may take.
    pub steps: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            proofs: 256,
            steps: 2_000_000,
        }
    }
}

/// The text one run may check on copies, all of them together: a copy costs
/// what the file is long, so a long file gets fewer, and the rest is said to be
/// untried.
const COPIED: usize = 4_000_000;

/// The copies any file gets, or no choice between two could be made.
const LEAST: usize = 4;

impl Limits {
    /// What a run on `text` may spend when the person names no number.
    #[must_use]
    pub fn of(text: &str) -> Self {
        let most = Self::default();
        let proofs = COPIED / text.len().max(1);
        Self {
            proofs: proofs.clamp(LEAST, most.proofs),
            ..most
        }
    }

    /// What is left after a pass.
    #[must_use]
    pub fn after(self, pass: &Settled) -> Self {
        Self {
            proofs: self.proofs.saturating_sub(pass.tried),
            ..self
        }
    }
}

/// The file a pass reads, and who answers for it.
pub struct Site<'a> {
    pub path: Option<&'a Path>,
    pub loader: &'a dyn Loader,
    /// `None` leaves every choice only tests could make to a person.
    pub tests: Option<Tests<'a>>,
    pub limits: Limits,
    /// How many findings the project's own rules have in a program: no fix
    /// may add one.
    pub rules: &'a dyn Fn(&Checked) -> usize,
}

/// A copy of the file after one fix.
struct Copy {
    text: String,
    checked: Checked,
    counts: BTreeMap<Code, usize>,
}

fn counts(checked: &Checked) -> BTreeMap<Code, usize> {
    let found = checked
        .outcome
        .diagnostics
        .iter()
        .chain(&checked.outcome.census);
    let mut out = BTreeMap::new();
    for d in found.filter(|d| in_entry(checked, d.top_level)) {
        *out.entry(d.code).or_default() += 1;
    }
    out
}

/// The names another file can reach this one's definitions by.
fn offered(checked: &Checked) -> BTreeSet<String> {
    let packaged = checked
        .program
        .file(ResolvedProgram::ENTRY)
        .is_some_and(|f| f.package.is_some());
    if !packaged {
        return BTreeSet::new();
    }
    let forms = checked.lowered_ref().iter().enumerate();
    forms
        .filter(|(i, _)| in_entry(checked, *i))
        .filter_map(|(_, f)| defined(f).map(|(key, _)| key.to_string()))
        .collect()
}

/// What the file says that no evaluator reads: its docs, and the rows by
/// which a bidama keeps an old name, each under the version it is dated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Said {
    docs: Vec<String>,
    kept: BTreeSet<String>,
}

fn said(checked: &Checked) -> Said {
    let mut out = Said::default();
    let packaged = checked
        .program
        .file(ResolvedProgram::ENTRY)
        .is_some_and(|f| f.package.is_some());
    for (i, form) in checked.program.forms().iter().enumerate() {
        if !in_entry(checked, i) {
            continue;
        }
        let text = doc::documented(form)
            .map(|(text, _)| text)
            .or_else(|| doc::moduledoc_text(form));
        out.docs.extend(text.map(str::to_string));
        let items = form.as_list().unwrap_or_default();
        if packaged && items.first().and_then(|h| h.as_symbol()) == Some("legacy_names") {
            let since = items.get(1).map(|s| s.to_sexp().to_string());
            for rows in items.iter().skip(2) {
                for row in rows.as_list().unwrap_or(std::slice::from_ref(rows)) {
                    let row = row.to_sexp();
                    out.kept
                        .insert(format!("{} {row}", since.clone().unwrap_or_default()));
                }
            }
        }
    }
    out
}

/// `text` with each whole word `edits` rename written as they write it.
fn renamed(text: &str, fix: &Fix) -> String {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '?' | '!');
    let names: BTreeMap<&str, &str> = fix
        .edits
        .iter()
        .filter(|e| !e.original.is_empty() && e.original.chars().all(word))
        .map(|e| (e.original.as_str(), e.replacement.as_str()))
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let end = rest
            .find(|x: char| word(x) != word(c))
            .unwrap_or(rest.len());
        let (piece, after) = rest.split_at(end);
        out.push_str(names.get(piece).copied().unwrap_or(piece));
        rest = after;
    }
    out
}

/// The bidamas a program loads and the host capabilities it asks for.
fn reached(checked: &Checked) -> BTreeSet<String> {
    let resolved = checked.resolve();
    let host = resolved
        .references
        .iter()
        .filter(|r| in_entry(checked, r.top_level));
    let effects = blue_lang_waku::Capability::host_effects();
    let host = host.filter_map(|r| match &r.ns {
        Target::Builtin(name) => {
            let held = effects.iter().find(|c| c.grants(name))?;
            Some(format!(":{}", held.spelling()))
        }
        _ => None,
    });
    let loaded = checked
        .program
        .imports()
        .iter()
        .map(|(_, i)| i.package.clone());
    host.chain(loaded).collect()
}

fn tokens(text: &str) -> i64 {
    blue_lang_syntax::lex(text).map_or(0, |t| i64::try_from(t.len()).unwrap_or(i64::MAX))
}

fn short(parts: &[&str], digits: usize) -> String {
    let mut h = blake3::Hasher::new_derive_key("blue finding id v1");
    for p in parts {
        h.update(&(p.len() as u64).to_le_bytes());
        h.update(p.as_bytes());
    }
    h.finalize().to_hex()[..digits].to_string()
}

/// What the text says between a finding's places, its form's first line, and
/// which of those that read alike it is: nothing that moves when a line above
/// it does.
fn ids(text: &str, found: &[(Diagnostic, bool)], checked: Option<&Checked>) -> Vec<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for (d, _) in found {
        let form = checked.and_then(|c| c.program.forms().get(d.top_level));
        let within = form
            .and_then(|f| text.get(f.span.start..f.span.end))
            .and_then(|t| t.lines().next())
            .unwrap_or("");
        let said = text.get(d.span.start..d.span.end).unwrap_or("");
        let key = short(&[d.code.as_str(), &d.message, within, said], 32);
        let nth = seen.entry(key.clone()).or_default();
        let id = short(&[&key, &nth.to_string()], 8);
        *nth += 1;
        out.push(format!("{}-{id}", d.code.as_str()));
    }
    out
}

fn choice_id(of: &str, d: &Diagnostic, fix: &Fix) -> String {
    let mut parts: Vec<String> = vec![fix.message.clone()];
    for e in &fix.edits {
        let from = e.span.start.abs_diff(d.span.start).to_string();
        parts.extend([from, e.original.clone(), e.replacement.clone()]);
    }
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    format!("{of}-{}", short(&parts, 4))
}

/// A fix on trial.
struct Trial {
    fix: Fix,
    /// The copy after it, or why there is none.
    copy: Result<Copy, String>,
    same: bool,
    /// Why a fix that keeps every tree is not proved the same all the same.
    held: Option<&'static str>,
    facts: Json,
}

/// A fix a proof holds for. The copies that proved it are gone: each is a whole
/// checked program, so a pass holds those of one finding at a time.
struct Proved {
    applied: Applied,
    fix: Fix,
}

/// What a fix says and writes, before any copy measures it.
fn written(fix: &Fix) -> Json {
    json!({
        "findings": 0, "access": 0, "names": 0, "definitions": 0, "tokens": 0,
        "place": fix.edits.iter().map(|e| e.span.start).min().unwrap_or(0),
        "say": fix.message, "gap": fix.claim == Claim::Gap,
        "writes": fix.edits.iter().map(|e| e.replacement.as_str()).collect::<Vec<_>>(),
        "cuts": fix.edits.iter().map(|e| e.original.as_str()).collect::<Vec<_>>(),
    })
}

impl Trial {
    /// A fix no proof can take, on offer without a copy.
    fn untaken(fix: &Fix) -> Self {
        Trial {
            fix: fix.clone(),
            copy: Err("it leaves a gap, red until you fill it".to_string()),
            same: false,
            held: None,
            facts: written(fix),
        }
    }
}

struct Before<'a> {
    text: &'a str,
    checked: Option<&'a Checked>,
    counts: BTreeMap<Code, usize>,
    rules: usize,
    meaning: Option<Meaning>,
    offered: BTreeSet<String>,
    said: Said,
    reached: BTreeSet<String>,
    shapes: BTreeSet<blue_lang_runtime::def_hash::DefHash>,
    /// What its tests said, once a proof asked: they run once for a pass.
    ran: OnceCell<Ran>,
}

/// When the tests judge a fix whose proof does not rest on them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kept {
    /// Once, on the copy with all such fixes.
    Together,
    /// On the copy of each, because the one with all of them did not hold.
    Alone,
}

impl Site<'_> {
    fn copy(&self, text: &str) -> Result<Copy, String> {
        let text = blue_lang_fmt::format_source_lossless(text).map_err(|e| e.to_string())?;
        let entry = Entry {
            path: self.path,
            text: &text,
        };
        let cache = blue_lang_runtime::check_cache::installed();
        let checked = check_entry_bare(
            entry,
            self.loader,
            None,
            Checking::WithTests,
            cache.as_ref(),
        )
        .map_err(|e| e.to_string())?;
        let counts = counts(&checked);
        Ok(Copy {
            text,
            checked,
            counts,
        })
    }

    fn ran(&self, checked: &Checked) -> Option<Ran> {
        let tests = self.tests.filter(|_| !refused(checked))?;
        Some(tests(checked, self.limits.steps))
    }

    fn trial(&self, before: &Before<'_>, code: Code, fix: &Fix) -> Trial {
        let elsewhere =
            fix.then != Then::Nothing || fix.edits.iter().any(|e| e.home != Home::Source);
        let copy = if elsewhere {
            Err("it writes more than this file".to_string())
        } else {
            fixes::apply_each(before.text, &[fix]).and_then(|t| self.copy(&t))
        };
        let count = |c: &BTreeMap<Code, usize>, code: Code| c.get(&code).copied().unwrap_or(0);
        let mut facts = written(fix);
        let copy = copy.and_then(|c| {
            let new: Vec<String> = c
                .counts
                .iter()
                .filter(|(k, _)| before.checked.is_some() || hides(**k))
                .filter(|(k, n)| **n > count(&before.counts, **k))
                .map(|(k, _)| k.as_str().to_string())
                .collect();
            facts["findings"] = json!(new.len());
            if before.checked.is_some() {
                let more = reached(&c.checked);
                // A closed claim can only load a bidama the author named; a
                // host capability is never its to give.
                let named = matches!(fix.claim, Claim::Closed(_));
                let more = more.difference(&before.reached);
                facts["access"] = json!(more.filter(|m| !named || m.starts_with(':')).count());
            }
            let shapes = c.checked.entry_shapes();
            let added = shapes.len().saturating_sub(before.shapes.len());
            let held = shapes
                .iter()
                .filter(|s| before.shapes.contains(&s.hash))
                .count();
            facts["definitions"] = json!(added);
            facts["names"] = json!(if added > 0 {
                held.saturating_sub(before.shapes.len())
            } else {
                0
            });
            facts["tokens"] = json!(tokens(&c.text) - tokens(before.text));
            if !new.is_empty() {
                Err(format!("it adds {}", new.join(", ")))
            } else if count(&c.counts, code) >= count(&before.counts, code) {
                Err("the finding stays".to_string())
            } else if (self.rules)(&c.checked) > before.rules {
                Err("it breaks a rule of this project".to_string())
            } else {
                Ok(c)
            }
        });
        let one = copy.as_ref().ok().filter(|c| {
            let meaning = before.meaning.as_ref();
            meaning.is_some_and(|m| *m == c.checked.meaning())
        });
        let held = one.and_then(|c| {
            let now = said(&c.checked);
            let docs: Vec<String> = before.said.docs.iter().map(|d| renamed(d, fix)).collect();
            if before.offered != offered(&c.checked) {
                Some("it runs the same, and it changes a name other files can call")
            } else if before.said.kept != now.kept {
                Some("it runs the same, and it changes which old names are kept, or since when")
            } else if docs != now.docs {
                Some("it runs the same, and it changes what a doc says")
            } else {
                None
            }
        });
        let same = one.is_some() && held.is_none();
        if copy.is_err() && facts["findings"] == json!(0) {
            facts["findings"] = json!(1);
        }
        facts["proved"] = json!(same || !matches!(fix.claim, Claim::Open | Claim::Gap));
        Trial {
            fix: fix.clone(),
            copy,
            same,
            held,
            facts,
        }
    }

    /// Every finding of the file no sure fix answers, each with its id and
    /// whether its rule only counts here, in the order of the file.
    fn waiting_for_help(
        &self,
        text: &str,
        checked: Option<&Checked>,
        syntax: Option<&Diagnostic>,
    ) -> Vec<(String, Diagnostic, bool)> {
        let mut found: Vec<(Diagnostic, bool)> =
            syntax.iter().map(|d| ((*d).clone(), false)).collect();
        if let Some(c) = checked {
            let own = |ds: &[Diagnostic]| -> Vec<Diagnostic> {
                let ds = ds.iter().filter(|d| in_entry(c, d.top_level));
                ds.cloned().collect()
            };
            let mut counted = own(&c.outcome.census);
            let package = c.program.file(ResolvedProgram::ENTRY);
            blue_lang_runtime::uses::repair(
                self.loader,
                Entry {
                    path: self.path,
                    text,
                },
                package.and_then(|f| f.package.as_deref()),
                counted.iter_mut().collect(),
            );
            found.extend(own(&c.outcome.diagnostics).into_iter().map(|d| (d, false)));
            found.extend(counted.into_iter().map(|d| (d, true)));
        }
        let ids = ids(text, &found, checked);
        let mut all: Vec<(String, Diagnostic, bool)> = found
            .into_iter()
            .zip(ids)
            .map(|((d, counted), id)| (id, d, counted))
            .filter(|(_, d, _)| {
                !d.fixes
                    .iter()
                    .any(|f| f.applicability == Applicability::MachineApplicable)
            })
            .collect();
        all.sort_by_key(|(_, d, _)| (d.span.start, d.span.end, d.code));
        all
    }

    /// The fix `id` names ([`Choice::id`]).
    ///
    /// # Errors
    ///
    /// Nothing in the file has that id, or no tool applies its rule's fix.
    pub fn pick(
        &self,
        text: &str,
        checked: Option<&Checked>,
        syntax: Option<&Diagnostic>,
        id: &str,
    ) -> Result<Fix, String> {
        for (of, d, _) in self.waiting_for_help(text, checked, syntax) {
            let Some(fix) = d.fixes.iter().find(|f| choice_id(&of, &d, f) == id) else {
                continue;
            };
            let facts = json!([{ "code": d.code.as_str(), "name": null, "fixes": [] }]);
            let said = self.loader.judged("judged", &facts)?;
            return match said[0]["never"].as_str() {
                Some(why) => Err(format!("{id} is yours to write by hand: {why}")),
                None => Ok(fix.clone()),
            };
        }
        Err(format!(
            "no suggestion here has the id {id}: the file changed since it was listed, or it never had it"
        ))
    }

    /// One pass over `text`: what `checked` found, or `syntax` when it does
    /// not parse.
    ///
    /// # Errors
    ///
    /// The judge of fixes cannot be asked.
    pub fn settle(
        &self,
        text: &str,
        checked: Option<&Checked>,
        syntax: Option<&Diagnostic>,
    ) -> Result<Settled, String> {
        let mut all = self.waiting_for_help(text, checked, syntax);
        let found = all.len();
        if checked.is_some_and(refused) {
            all.retain(|(_, _, counted)| !counted);
        }
        let later = found - all.len();
        if all.is_empty() {
            return Ok(Settled {
                later,
                ..Settled::default()
            });
        }
        let before = Before {
            text,
            checked,
            counts: checked.map_or_else(|| syntax.iter().map(|d| (d.code, 1)).collect(), counts),
            rules: checked.map_or(0, self.rules),
            meaning: checked.map(Checked::meaning),
            offered: checked.map(offered).unwrap_or_default(),
            said: checked.map(said).unwrap_or_default(),
            reached: checked.map(reached).unwrap_or_default(),
            shapes: checked.map_or_else(BTreeSet::new, |c| {
                c.entry_shapes().iter().map(|s| s.hash).collect()
            }),
            ran: OnceCell::new(),
        };
        let futile = self.futile(&all)?;
        let (mut pass, settled) = self.decided(&before, &all, &futile, Kept::Together)?;
        if !settled {
            let tried = pass.tried;
            pass = self.decided(&before, &all, &futile, Kept::Alone)?.0;
            pass.tried += tried;
        }
        pass.later = later;
        Ok(pass)
    }

    /// Every finding judged, and whether what was proved is also applied: not
    /// when the fixes the tests were to judge together do not hold together.
    fn decided(
        &self,
        before: &Before<'_>,
        all: &[(String, Diagnostic, bool)],
        futile: &Json,
        kept: Kept,
    ) -> Result<(Settled, bool), String> {
        let mut tried = 0;
        let mut untried = 0;
        let mut proved = Vec::new();
        let mut first = None;
        let mut left = Vec::new();
        let mut open = Vec::new();
        for (i, (id, d, counted)) in all.iter().enumerate() {
            let mut of: Vec<Trial> = Vec::new();
            for (n, fix) in d.fixes.iter().enumerate() {
                if futile[i][n] == json!(true) {
                    if of.iter().all(|t| t.fix.edits != fix.edits) {
                        of.push(Trial::untaken(fix));
                    }
                } else if tried < self.limits.proofs {
                    tried += 1;
                    let one = self.trial(before, d.code, fix);
                    let writes = |t: &Trial| t.copy.as_ref().ok().map(|c| c.text.clone());
                    let twin = writes(&one)
                        .is_some_and(|w| of.iter().any(|t| writes(t).as_ref() == Some(&w)));
                    if !twin {
                        of.push(one);
                    }
                } else {
                    untried += 1;
                }
            }
            let asked = json!([{
                "code": d.code.as_str(),
                "name": d.message.split('`').nth(1),
                "fixes": of.iter().map(|t| t.facts.clone()).collect::<Vec<_>>(),
            }]);
            let verdict = &self.loader.judged("judged", &asked)?[0];
            let Some((n, proof)) = self.proof(before, &of, verdict, kept) else {
                left.push(waiting(id, d, *counted, &of, verdict));
                let may = |n: usize| allowed(&of, verdict, n);
                open.extend(joint::Open::of(id, d, &of, &may).filter(|_| !counted));
                continue;
            };
            let Trial { fix, copy, .. } = of.swap_remove(n);
            if proved.is_empty() {
                first = copy.ok().map(|c| c.text);
            }
            let applied = Applied {
                id: choice_id(id, d, &fix),
                code: d.code,
                span: d.span,
                message: fix.message.clone(),
                proof,
                why: why(verdict, n),
            };
            proved.push(Proved { applied, fix });
        }
        let (mut text, mut applied) = self.together(before, first, proved, kept);
        if applied.is_empty() {
            let spare = self.limits.proofs.saturating_sub(tried);
            let (found, more) = self.jointly(before, &open, spare);
            tried += more;
            if let Some((with, by)) = found {
                let taken = |l: &Left| {
                    let is = |a: &Applied| a.span == l.finding.span && a.code == l.finding.code;
                    !l.counted && by.iter().any(is)
                };
                left.retain(|l| !taken(l));
                (text, applied) = (Some(with), by);
            }
        }
        let settled = kept == Kept::Alone || text.is_some() || applied.is_empty();
        let pass = Settled {
            text,
            applied,
            left,
            untried,
            tried,
            later: 0,
        };
        Ok((pass, settled))
    }

    /// For each finding, which of its fixes no proof can ever take: checking
    /// a copy for one would only cost.
    fn futile(&self, all: &[(String, Diagnostic, bool)]) -> Result<Json, String> {
        let asked: Vec<Json> = all
            .iter()
            .map(|(_, d, _)| {
                json!({
                    "code": d.code.as_str(),
                    "fixes": d.fixes.iter().map(written).collect::<Vec<_>>(),
                })
            })
            .collect();
        self.loader.judged("futile", &Json::Array(asked))
    }

    /// The fix of one finding a proof holds for, by its place.
    fn proof(
        &self,
        before: &Before<'_>,
        of: &[Trial],
        verdict: &Json,
        when: Kept,
    ) -> Option<(usize, Proof)> {
        if verdict["never"].is_string() {
            return None;
        }
        let order: Vec<usize> = verdict["ranked"]
            .as_array()?
            .iter()
            .filter_map(|r| usize::try_from(r["n"].as_u64()?).ok())
            .collect();
        let allowed = |n: usize| allowed(of, verdict, n);
        let right: Vec<usize> = order
            .into_iter()
            .filter(|n| of.get(*n).is_some_and(|t| t.copy.is_ok()))
            .collect();
        if let Some(n) = right.iter().copied().find(|n| of[*n].same && allowed(*n)) {
            return Some((n, Proof::Same));
        }
        let kept = |n: usize| {
            if when == Kept::Together {
                return self.tests.is_some();
            }
            let copy = of[n].copy.as_ref();
            copy.is_ok_and(|c| self.keeps(before, &c.checked) == Some(true))
        };
        let unrun = self.tests.is_none();
        let facts: Vec<(usize, &str)> = right
            .iter()
            .filter_map(|n| match &of[*n].fix.claim {
                Claim::Fact(source) => Some((*n, source.as_str())),
                _ => None,
            })
            .collect();
        if let [(n, source)] = facts[..] {
            if allowed(n) && kept(n) {
                return Some((n, Proof::Fact(source.to_string())));
            }
        }
        let closed = |t: &Trial| match &t.fix.claim {
            Claim::Closed(why) => Some(why.clone()),
            _ => None,
        };
        if of.iter().all(|t| closed(t).is_some()) {
            let open: Vec<usize> = right.iter().copied().filter(|n| allowed(*n)).collect();
            if let Some(n) = one_meaning(&open, of) {
                if allowed(n) && (unrun || kept(n)) {
                    return Some((n, Proof::Only(closed(&of[n])?)));
                }
            }
        }
        self.told(before, of, &right).filter(|(n, _)| allowed(*n))
    }

    /// Does `after` keep what the tests of the program as written say: each
    /// that passed still does, and none fails that did not? The tests run even
    /// where a finding refuses the file, or a wrong test would pass unseen.
    /// `None` when no test may run.
    fn keeps(&self, before: &Before<'_>, after: &Checked) -> Option<bool> {
        let tests = self.tests?;
        let was = before.checked.and_then(|c| self.as_written(before, c));
        let was = was.cloned().unwrap_or_default();
        let now = tests(after, self.limits.steps);
        Some(now.failed.is_subset(&was.failed) && was.passed.is_subset(&now.passed))
    }

    /// What the tests of the program as written say.
    fn as_written<'b>(&self, before: &'b Before<'_>, checked: &Checked) -> Option<&'b Ran> {
        let tests = self.tests?;
        Some(before.ran.get_or_init(|| tests(checked, self.limits.steps)))
    }

    fn told(&self, before: &Before<'_>, of: &[Trial], right: &[usize]) -> Option<(usize, Proof)> {
        if right.is_empty() {
            return None;
        }
        let as_written = match before.checked {
            Some(c) => Some(self.as_written(before, c)?),
            None => None,
        };
        let red = as_written.is_some_and(|r| !r.failed.is_empty());
        if red && !before.checked.is_some_and(refused) {
            return None;
        }
        let mut ran = Vec::new();
        for n in right {
            let copy = of[*n].copy.as_ref().ok()?;
            ran.push((*n, self.ran(&copy.checked)?));
        }
        let green: Vec<&(usize, Ran)> = ran.iter().filter(|(_, r)| r.failed.is_empty()).collect();
        let [(n, r)] = green[..] else {
            return None;
        };
        let others: Vec<&Ran> = ran
            .iter()
            .filter(|(m, _)| m != n)
            .map(|(_, o)| o)
            .chain(as_written.filter(|_| ran.len() == 1))
            .collect();
        let telling: Vec<String> = r
            .passed
            .iter()
            .filter(|t| others.iter().all(|o| o.failed.contains(*t)))
            .cloned()
            .collect();
        (!others.is_empty() && !telling.is_empty()).then(|| (*n, Proof::Told(telling)))
    }

    /// The text after the proved fixes: all that keep the program the same at
    /// once when they still do together, and otherwise the first alone, whose
    /// copy reads `first`.
    fn together(
        &self,
        before: &Before<'_>,
        first: Option<String>,
        mut proved: Vec<Proved>,
        when: Kept,
    ) -> (Option<String>, Vec<Applied>) {
        let same: Vec<&Proved> = proved
            .iter()
            .filter(|p| p.applied.proof == Proof::Same)
            .collect();
        if same.len() > 1 {
            let mut taken: Vec<&Fix> = Vec::new();
            let mut kept = Vec::new();
            for p in &same {
                taken.push(&p.fix);
                if fixes::apply_each(before.text, &taken).is_ok() {
                    kept.push(p.applied.clone());
                } else {
                    taken.pop();
                }
            }
            let whole = fixes::apply_each(before.text, &taken).and_then(|t| self.copy(&t));
            if let Ok(c) = whole {
                let grew = c
                    .counts
                    .iter()
                    .any(|(k, n)| *n > before.counts.get(k).copied().unwrap_or(0));
                if !grew
                    && before.meaning.as_ref() == Some(&c.checked.meaning())
                    && before.offered == offered(&c.checked)
                {
                    return (Some(c.text), kept);
                }
            }
        }
        if let Some((text, kept)) = self.all_at_once(before, &proved) {
            return (Some(text), kept);
        }
        if proved.is_empty() {
            return (None, Vec::new());
        }
        let first = first.filter(|_| when == Kept::Alone || !rests_on_all(&proved[0]));
        (first, vec![proved.remove(0).applied])
    }
}

impl Site<'_> {
    /// Every fix whose proof does not rest on a test (`only`, `fact`), at once:
    /// the text when they add no finding together and every test still says
    /// what it said.
    fn all_at_once(
        &self,
        before: &Before<'_>,
        proved: &[Proved],
    ) -> Option<(String, Vec<Applied>)> {
        let mut taken: Vec<&Fix> = Vec::new();
        let mut kept: Vec<Applied> = Vec::new();
        for p in proved {
            // Two rules can ask for the test one example gives: it is written
            // once, and the next pass says whether the other still asks.
            let written = kept.iter().any(|k| one_source(&k.proof, &p.applied.proof));
            if !rests_on_all(p) || written {
                continue;
            }
            taken.push(&p.fix);
            if fixes::apply_each(before.text, &taken).is_ok() {
                kept.push(p.applied.clone());
            } else {
                taken.pop();
            }
        }
        if kept.is_empty() {
            return None;
        }
        let text = fixes::apply_each(before.text, &taken).ok()?;
        let c = self.copy(&text).ok()?;
        let was = |k: &Code| before.counts.get(k).copied().unwrap_or(0);
        let grew = c.counts.iter().any(|(k, n)| *n > was(k));
        let total = |m: &BTreeMap<Code, usize>| m.values().sum::<usize>();
        let fell = total(&c.counts) + kept.len() <= total(&before.counts);
        let told = self.keeps(before, &c.checked).unwrap_or(true);
        (!grew && fell && told && (self.rules)(&c.checked) <= before.rules)
            .then_some((c.text, kept))
    }
}

/// Do two fixes take their fact from the same line of the author?
fn one_source(a: &Proof, b: &Proof) -> bool {
    let (Proof::Fact(a), Proof::Fact(b)) = (a, b) else {
        return false;
    };
    a.split(" and ")
        .any(|line| b.split(" and ").any(|l| l == line))
}

/// Is the fix proved by its rule or its source, so that the tests only have to
/// keep saying what they said?
fn rests_on_all(p: &Proved) -> bool {
    matches!(p.applied.proof, Proof::Only(_) | Proof::Fact(_))
}

/// May a proof take this fix at all?
fn allowed(of: &[Trial], verdict: &Json, n: usize) -> bool {
    verdict["never"].is_null()
        && verdict["barred"][n].is_null()
        && verdict["gaps"][n] != json!(true)
        && of[n].facts["access"] == json!(0)
}

/// The first of `right` when all of them mean the same.
fn one_meaning(right: &[usize], of: &[Trial]) -> Option<usize> {
    let meaning = |n: usize| of[n].copy.as_ref().ok().map(|c| c.checked.meaning());
    let first = *right.first()?;
    let rest = &right[1..];
    (rest.is_empty() || {
        let one = meaning(first);
        rest.iter().all(|n| meaning(*n) == one)
    })
    .then_some(first)
}

fn why(verdict: &Json, n: usize) -> Option<String> {
    let rows = verdict["ranked"].as_array()?;
    let row = rows
        .iter()
        .find(|r| r["n"].as_u64() == u64::try_from(n).ok())?;
    row["why"].as_str().map(str::to_string)
}

fn waiting(id: &str, d: &Diagnostic, counted: bool, of: &[Trial], verdict: &Json) -> Left {
    let order = verdict["ranked"].as_array().cloned().unwrap_or_default();
    let choices: Vec<Choice> = order
        .iter()
        .filter_map(|r| usize::try_from(r["n"].as_u64()?).ok())
        .filter_map(|n| {
            let t = of.get(n)?;
            let reason = match (&t.copy, verdict["barred"][n].as_str()) {
                (_, Some(barred)) => format!("yours to choose: {barred}"),
                (Err(e), None) => e.lines().next().unwrap_or_default().to_string(),
                (Ok(_), None) if verdict["gaps"][n] == json!(true) => {
                    "it leaves a gap, red until you fill it".to_string()
                }
                (Ok(_), None) if t.facts["access"] != json!(0) => {
                    "it checks, and it brings an import or an access the file did not have"
                        .to_string()
                }
                (Ok(_), None) if t.held.is_some() => t.held.unwrap_or_default().to_string(),
                (Ok(_), None) => why(verdict, n).unwrap_or_else(|| {
                    "it checks; nothing in the file proves it is the one meant".to_string()
                }),
            };
            Some(Choice {
                id: choice_id(id, d, &t.fix),
                fix: t.fix.clone(),
                reason,
            })
        })
        .collect();
    let wait = if let Some(never) = verdict["never"].as_str() {
        Wait::Never(never.to_string())
    } else if d.untried {
        Wait::Untried
    } else if let Some(question) = verdict["asks"].as_str() {
        Wait::Fact(question.to_string())
    } else if choices.is_empty() {
        Wait::Fact(d.help.clone().unwrap_or_else(|| d.message.clone()))
    } else {
        Wait::Pick
    };
    Left {
        id: id.to_string(),
        finding: d.clone(),
        counted,
        wait,
        choices,
    }
}
