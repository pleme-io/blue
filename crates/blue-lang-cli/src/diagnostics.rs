//! How `blue check` shows what the check stage found: text for a person,
//! JSON Lines for a tool, and `--fix` for the machine-applicable repairs.
//!
//! ## `--format json`: one object per line, per diagnostic
//!
//! The field names are a stable interface; `docs/DIAGNOSTICS.md` documents
//! each one and `tests/check_json.rs` pins the exact output for a fixture, so
//! a rename is a red test rather than a silent break in someone's tool.
//!
//! ```json
//! {"code":"B0001","slug":"unbound-name","severity":"error",
//!  "message":"unbound name `lenght`","file":"f.b",
//!  "line":2,"column":3,"end_line":2,"end_column":9,"byte_start":12,"byte_end":18,
//!  "help":"did you mean `length` (builtin)?","related":[],
//!  "fixes":[{"message":"replace with `length` (builtin)","applicability":"maybe-incorrect",
//!            "edits":[{"file":"f.b","line":2,"column":3,"end_line":2,"end_column":9,
//!                      "byte_start":12,"byte_end":18,"original":"lenght","replacement":"length"}]}],
//!  "law":"every name a program uses is bound: …","witness":"…",
//!  "waiver":null}
//! ```

use std::path::Path;

use blue_lang_check::names;
use blue_lang_check::project::Finding;
use blue_lang_check::{Diagnostic, Fix, Home, Outcome, Then};
use blue_lang_pkg::project_rules::{Failure, Outcome as ProjectOutcome};
use blue_lang_runtime::project_rules::RuleFailure;
use blue_lang_runtime::uses::{ResolvedProgram, SourceFile};
use blue_lang_syntax::Span;
use serde::Serialize;

/// A position range in one file. Lines and columns are 1-based; columns count
/// characters, not bytes. `byte_start`/`byte_end` are the half-open byte range.
#[derive(Serialize)]
pub struct Location {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub end_line: Option<usize>,
    pub end_column: Option<usize>,
    pub byte_start: Option<usize>,
    pub byte_end: Option<usize>,
}

impl Location {
    fn of(file: Option<&SourceFile>, span: Span) -> Self {
        let name = file.map(|f| {
            f.path
                .as_ref()
                .map_or_else(|| "<anonymous>".to_string(), |p| p.display().to_string())
        });
        Self::in_text(name, file.map(|f| f.text.as_str()), span)
    }

    fn in_text(name: Option<String>, text: Option<&str>, span: Span) -> Self {
        match text {
            Some(t) if !span.is_synthetic() && span.end <= t.len() => {
                let (line, column) = Span::line_col(t, span.start);
                let (end_line, end_column) = Span::line_col(t, span.end);
                Self {
                    file: name,
                    line: Some(line),
                    column: Some(column),
                    end_line: Some(end_line),
                    end_column: Some(end_column),
                    byte_start: Some(span.start),
                    byte_end: Some(span.end),
                }
            }
            _ => Self {
                file: name,
                line: None,
                column: None,
                end_line: None,
                end_column: None,
                byte_start: None,
                byte_end: None,
            },
        }
    }
}

#[derive(Serialize)]
pub struct JsonRelated {
    #[serde(flatten)]
    pub at: Location,
    pub message: String,
}

#[derive(Serialize)]
pub struct JsonEdit {
    #[serde(flatten)]
    pub at: Location,
    pub original: String,
    pub replacement: String,
}

#[derive(Serialize)]
pub struct JsonFix {
    pub message: String,
    pub applicability: &'static str,
    pub edits: Vec<JsonEdit>,
    /// Set when `Bluefile.lock` follows the fix: run `blue lock` after it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub relock: bool,
    /// The command that writes what no edit can: a generated file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
}

#[derive(Serialize)]
pub struct JsonWaiver {
    pub reason: String,
    pub line: Option<usize>,
}

/// One line of `blue check --format json`.
#[derive(Serialize)]
pub struct JsonDiagnostic {
    pub code: String,
    pub slug: String,
    pub severity: &'static str,
    pub message: String,
    #[serde(flatten)]
    pub at: Location,
    pub help: Option<String>,
    pub related: Vec<JsonRelated>,
    pub fixes: Vec<JsonFix>,
    /// The rule's law in one line; `null` for a project rule.
    pub law: Option<String>,
    /// A program that breaks the rule and nothing else; `null` for a project
    /// rule.
    pub witness: Option<String>,
    /// Set when an in-source waiver suppressed this diagnostic.
    pub waiver: Option<JsonWaiver>,
    /// Set when a project rule failed: which one, and what it reported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<JsonRule>,
}

/// The project rule behind a `rule-failure`.
#[derive(Serialize)]
pub struct JsonRule {
    pub def: String,
    pub file: String,
    /// The message of the finding that came with no `fix`; `null` for any
    /// other failure.
    pub finding: Option<String>,
}

fn file_of(program: &ResolvedProgram, top_level: usize) -> Option<&SourceFile> {
    program.owner_of(top_level).and_then(|id| program.file(id))
}

/// A diagnostic as its JSON object.
#[must_use]
pub fn to_json(
    program: &ResolvedProgram,
    d: &Diagnostic,
    waiver: Option<JsonWaiver>,
) -> JsonDiagnostic {
    let file = file_of(program, d.top_level);
    let rule = d.code.rule();
    JsonDiagnostic {
        code: d.code.as_str().to_string(),
        slug: rule.slug.to_string(),
        severity: d.severity.label(),
        message: d.message.clone(),
        at: Location::of(file, d.span),
        help: d.help.clone(),
        related: d
            .related
            .iter()
            .map(|r| JsonRelated {
                at: Location::of(file, r.span),
                message: r.message.clone(),
            })
            .collect(),
        fixes: json_fixes(Some(program), file, &d.fixes),
        law: Some(rule.law.to_string()),
        witness: Some(rule.witness.to_string()),
        waiver,
        rule: None,
    }
}

fn json_fixes(
    program: Option<&ResolvedProgram>,
    file: Option<&SourceFile>,
    fixes: &[Fix],
) -> Vec<JsonFix> {
    let bluefile = |home: Home| {
        let path = blue_lang_pkg::load_path::bluefile_of(file?.path.as_deref()?, home)?;
        let text = std::fs::read_to_string(&path).ok()?;
        Some((path, text))
    };
    let at = |e: &blue_lang_check::Edit| match e.home {
        Home::Source => Location::of(file, e.span),
        Home::Form(i) => Location::of(program.and_then(|p| file_of(p, i)), e.span),
        home => bluefile(home).map_or_else(
            || Location::of(None, e.span),
            |(path, text)| Location::in_text(Some(path.display().to_string()), Some(&text), e.span),
        ),
    };
    fixes
        .iter()
        .map(|f| JsonFix {
            message: f.message.clone(),
            applicability: f.applicability.label(),
            edits: f
                .edits
                .iter()
                .map(|e| JsonEdit {
                    at: at(e),
                    original: e.original.clone(),
                    replacement: e.replacement.clone(),
                })
                .collect(),
            relock: f.then == Then::Relock,
            run: match &f.then {
                Then::Run(command) => Some(command.clone()),
                Then::Nothing | Then::Relock => None,
            },
        })
        .collect()
}

/// A project rule's finding as its JSON object: the registry's shape, with
/// the project code and the rule's definition as its slug.
#[must_use]
pub fn finding_json(
    program: &ResolvedProgram,
    f: &Finding,
    waiver: Option<JsonWaiver>,
) -> JsonDiagnostic {
    let file = file_of(program, f.top_level);
    JsonDiagnostic {
        code: f.code.to_string(),
        slug: f.slug(),
        severity: f.severity.label(),
        message: f.message.clone(),
        at: Location::of(file, f.span),
        help: f.help.clone(),
        related: Vec::new(),
        fixes: json_fixes(Some(program), file, &f.fixes),
        law: None,
        witness: None,
        waiver,
        rule: None,
    }
}

/// What a failed project rule reports: an error under the rule's code, slug
/// `rule-failure`, at the form it failed on, or with no position when its
/// program never loaded.
#[must_use]
pub fn failure_message(f: &Failure) -> String {
    format!(
        "project rule `{}` ({}) failed: {}",
        f.rule,
        f.source.display(),
        f.failure
    )
}

fn failure_json(program: &ResolvedProgram, f: &Failure) -> JsonDiagnostic {
    let (file, span) = match f.top_level {
        Some(i) => (
            file_of(program, i),
            program
                .forms()
                .get(i)
                .map_or(Span::synthetic(), |form| form.span),
        ),
        None => (None, Span::synthetic()),
    };
    JsonDiagnostic {
        code: f.code.to_string(),
        slug: "rule-failure".to_string(),
        severity: "error",
        message: failure_message(f),
        at: Location::of(file, span),
        help: None,
        related: Vec::new(),
        fixes: Vec::new(),
        law: None,
        witness: None,
        waiver: None,
        rule: Some(JsonRule {
            def: f.rule.clone(),
            file: f.source.display().to_string(),
            finding: match &f.failure {
                RuleFailure::Unfixed(message) => Some(message.clone()),
                _ => None,
            },
        }),
    }
}

/// The project pass as JSON Lines: findings, waived findings, waiver
/// diagnostics, then failures.
///
/// # Errors
///
/// As [`json_lines`].
pub fn project_json_lines(
    program: &ResolvedProgram,
    project: &ProjectOutcome,
) -> serde_json::Result<String> {
    let mut out = String::new();
    let mut line = |j: JsonDiagnostic| -> serde_json::Result<()> {
        out.push_str(&serde_json::to_string(&j)?);
        out.push('\n');
        Ok(())
    };
    for f in &project.findings {
        line(finding_json(program, f, None))?;
    }
    for w in &project.waived {
        let file = file_of(program, w.waiver.top_level);
        let waiver = JsonWaiver {
            reason: w.waiver.reason.clone(),
            line: file.map(|f| Span::line_col(&f.text, w.waiver.span.start).0),
        };
        line(finding_json(program, &w.finding, Some(waiver)))?;
    }
    for d in &project.diagnostics {
        line(to_json(program, d, None))?;
    }
    for f in &project.failures {
        line(failure_json(program, f))?;
    }
    Ok(out)
}

/// A project finding as a person reads it, in a registry diagnostic's shape.
#[must_use]
pub fn render_finding(program: &ResolvedProgram, f: &Finding) -> String {
    let head = f.to_string();
    let mut out = program.locate(f.top_level, f.span, &head).to_string();
    if let Some(help) = &f.help {
        out.push_str("\n  help: ");
        out.push_str(help);
    }
    let file = program
        .owner_of(f.top_level)
        .and_then(|id| program.file(id))
        .and_then(|f| f.path.as_ref());
    if let Some(fix) = file.and_then(|p| {
        blue_lang_check::evolution::project_fix_line(&f.fixes, &p.display().to_string())
    }) {
        out.push_str("\n  fix: ");
        out.push_str(&fix);
    }
    out
}

/// A failed project rule as a person reads it.
#[must_use]
pub fn render_failure(program: &ResolvedProgram, f: &Failure) -> String {
    let head = format!("error[{}]: {}", f.code, failure_message(f));
    match f.top_level {
        Some(i) => {
            let span = program
                .forms()
                .get(i)
                .map_or(Span::synthetic(), |form| form.span);
            program.locate(i, span, &head).to_string()
        }
        None => head,
    }
}

/// Every diagnostic in `outcome` — reported and waived — as JSON Lines.
///
/// # Errors
///
/// Serialisation cannot fail for these types; the `Result` is serde's.
pub fn json_lines(program: &ResolvedProgram, outcome: &Outcome) -> serde_json::Result<String> {
    let mut out = String::new();
    for d in &outcome.diagnostics {
        out.push_str(&serde_json::to_string(&to_json(program, d, None))?);
        out.push('\n');
    }
    for w in &outcome.waived {
        let file = file_of(program, w.waiver.top_level);
        let line = file.map(|f| Span::line_col(&f.text, w.waiver.span.start).0);
        let waiver = JsonWaiver {
            reason: w.waiver.reason.clone(),
            line,
        };
        out.push_str(&serde_json::to_string(&to_json(
            program,
            &w.diagnostic,
            Some(waiver),
        ))?);
        out.push('\n');
    }
    Ok(out)
}

/// A syntax error, which has no resolved program behind it, as JSON.
///
/// # Errors
///
/// As [`json_lines`].
pub fn syntax_json(path: &Path, text: &str, d: &Diagnostic) -> serde_json::Result<String> {
    let file = SourceFile {
        id: ResolvedProgram::ENTRY,
        path: Some(path.to_path_buf()),
        package: None,
        text: text.to_string(),
        line_starts: std::sync::OnceLock::new(),
    };
    let rule = d.code.rule();
    let j = JsonDiagnostic {
        code: d.code.as_str().to_string(),
        slug: rule.slug.to_string(),
        severity: d.severity.label(),
        message: d.message.clone(),
        at: Location::of(Some(&file), d.span),
        help: d.help.clone(),
        related: Vec::new(),
        fixes: json_fixes(None, Some(&file), &d.fixes),
        law: Some(rule.law.to_string()),
        witness: Some(rule.witness.to_string()),
        waiver: None,
        rule: None,
    };
    let mut s = serde_json::to_string(&j)?;
    s.push('\n');
    Ok(s)
}

/// Apply every MACHINE-APPLICABLE fix whose edits land in the entry file,
/// the registry's (a rule still ratcheting in included: fill before refuse)
/// and the project rules': [`blue_lang_check::fixes`], the one
/// rewrite an editor's "fix all" applies too.
#[must_use]
pub fn apply_machine_fixes(
    program: &ResolvedProgram,
    outcome: &Outcome,
    project: &ProjectOutcome,
    text: &str,
    only: &[blue_lang_check::Code],
) -> (String, usize) {
    blue_lang_check::fixes::apply_fixes(
        outcome
            .diagnostics
            .iter()
            .chain(&outcome.census)
            .filter(|d| only.is_empty() || only.contains(&d.code))
            .map(|d| (d.top_level, d.fixes.as_slice()))
            .chain(
                project
                    .findings
                    .iter()
                    .filter(|_| only.is_empty())
                    .map(|f| (f.top_level, f.fixes.as_slice())),
            ),
        &|i| program.owner_of(i) == Some(ResolvedProgram::ENTRY),
        text,
    )
}

/// The Bluefiles the machine-applicable fixes of the entry's findings write,
/// each with its new text ([`blue_lang_check::fixes::at_the_door`]).
///
/// # Errors
///
/// A Bluefile that cannot be read, or edits that do not fit it.
pub fn bluefiles_fixed(
    program: &ResolvedProgram,
    outcome: &Outcome,
    file: &Path,
    only: &[blue_lang_check::Code],
) -> Result<Vec<(std::path::PathBuf, String)>, String> {
    let fixes: Vec<&Fix> = outcome
        .diagnostics
        .iter()
        .filter(|d| only.is_empty() || only.contains(&d.code))
        .filter(|d| program.owner_of(d.top_level) == Some(ResolvedProgram::ENTRY))
        .filter_map(|d| d.fixes.first())
        .filter(|f| f.applicability == blue_lang_check::Applicability::MachineApplicable)
        .collect();
    let mut out = Vec::new();
    for home in [Home::Package, Home::Project] {
        if !fixes.iter().flat_map(|f| &f.edits).any(|e| e.home == home) {
            continue;
        }
        let path = blue_lang_pkg::load_path::bluefile_of(file, home)
            .ok_or("no Bluefile names this file")?;
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let fixed = blue_lang_check::fixes::apply_in(home, &text, &fixes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        out.push((path, fixed));
    }
    Ok(out)
}

// ---- `blue ast --resolved --json` -------------------------------------------

/// What one reference binds to, as `ast --resolved --json` prints it.
#[derive(Serialize)]
struct TargetJson {
    /// `local`, `def`, `builtin` or `unbound`.
    kind: &'static str,
    /// The defining bidama for a `def`; `null` for the root namespace and
    /// every other kind.
    namespace: Option<String>,
    name: Option<String>,
    /// The symbol the resolved tree writes: `retsu/first`, `count`.
    key: Option<String>,
}

fn target_json(t: &names::Target) -> TargetJson {
    use blue_lang_check::Namespace;
    use names::Target;
    let key = t.resolved_symbol();
    match t {
        Target::Local => TargetJson {
            kind: "local",
            namespace: None,
            name: None,
            key,
        },
        Target::Def(ns, n) => TargetJson {
            kind: "def",
            namespace: match ns {
                Namespace::Bidama(p) => Some(p.clone()),
                _ => None,
            },
            name: Some(n.clone()),
            key,
        },
        Target::Builtin(n) => TargetJson {
            kind: "builtin",
            namespace: None,
            name: Some(n.clone()),
            key,
        },
        Target::Ambiguous(_) => TargetJson {
            kind: "ambiguous",
            namespace: None,
            name: None,
            key,
        },
        Target::Unbound => TargetJson {
            kind: "unbound",
            namespace: None,
            name: None,
            key,
        },
    }
}

#[derive(Serialize)]
struct ReferenceJson {
    #[serde(flatten)]
    at: Location,
    top_level: usize,
    written: String,
    opaque: bool,
    flat: TargetJson,
    ns: TargetJson,
    /// The locals in scope where it is written, innermost first.
    locals: Vec<String>,
    position: &'static str,
    argc: Option<usize>,
    nullary: bool,
}

#[derive(Serialize)]
struct ImportJson {
    #[serde(flatten)]
    at: Location,
    package: String,
    /// The names listed for bare use; empty for a whole-package `use`.
    names: Vec<String>,
}

#[derive(Serialize)]
struct ResolvedJson {
    /// The entry file's bidama, or `null` for the root namespace.
    namespace: Option<String>,
    /// The entry file's top-level forms, resolved under the flat rule.
    flat: Vec<String>,
    /// The same forms under per-bidama namespaces.
    ns: Vec<String>,
    /// Every non-local reference in the entry file.
    references: Vec<ReferenceJson>,
    /// Every read of a local in the entry file: where a fact about a local,
    /// such as its last read, is placed.
    local_reads: Vec<LocalReadJson>,
    /// The entry file's `use` declarations.
    imports: Vec<ImportJson>,
    /// The first line of the entry file's first top-level form, `null` for
    /// a file with none: where a first `use` goes.
    first_line: Option<usize>,
    /// The entry file's top-level definitions: name and where the name is.
    definitions: Vec<DefinitionJson>,
    /// Every name the interpreter binds, sorted: what a bare name falls to.
    builtins: Vec<String>,
    /// The reserved words, which no definition can be named.
    reserved: Vec<&'static str>,
}

#[derive(Serialize)]
struct LocalReadJson {
    #[serde(flatten)]
    at: Location,
    top_level: usize,
    name: String,
}

#[derive(Serialize)]
struct DefinitionJson {
    #[serde(flatten)]
    at: Location,
    top_level: usize,
    name: String,
}

/// The entry file's resolution, as one JSON object.
///
/// # Errors
///
/// Serialization only.
pub fn resolved_json(
    checked: &blue_lang_runtime::pipeline::Checked,
    resolved: &names::Resolved,
) -> Result<String, serde_json::Error> {
    use names::Rule;
    let program = &checked.program;
    let entry = |i: usize| program.owner_of(i) == Some(ResolvedProgram::ENTRY);
    let tree = |rule| -> Vec<String> {
        resolved
            .resolved_tree(program.forms(), rule)
            .iter()
            .enumerate()
            .filter(|(i, _)| entry(*i))
            .map(|(_, f)| f.to_sexp().to_string())
            .collect()
    };
    let file = program.file(ResolvedProgram::ENTRY);
    let out = ResolvedJson {
        namespace: file.and_then(|f| f.package.clone()),
        flat: tree(Rule::Flat),
        ns: tree(Rule::Namespaced),
        references: resolved
            .references
            .iter()
            .filter(|r| entry(r.top_level))
            .map(|r| ReferenceJson {
                at: Location::of(file, r.span),
                top_level: r.top_level,
                written: r.written.clone(),
                opaque: r.opaque,
                flat: target_json(&r.flat),
                ns: target_json(&r.ns),
                locals: r.locals.clone(),
                position: match r.position {
                    names::Position::Value => "value",
                    names::Position::Call(_) => "call",
                    names::Position::Place => "place",
                    names::Position::Syntax => "syntax",
                },
                argc: match r.position {
                    names::Position::Call(n) => Some(n),
                    _ => None,
                },
                nullary: r.nullary_ns,
            })
            .collect(),
        local_reads: resolved
            .local_reads
            .iter()
            .filter(|r| entry(r.top_level))
            .map(|r| LocalReadJson {
                at: Location::of(file, r.span),
                top_level: r.top_level,
                name: r.name.clone(),
            })
            .collect(),
        imports: program
            .imports()
            .iter()
            .filter(|(f, _)| *f == ResolvedProgram::ENTRY)
            .map(|(_, u)| ImportJson {
                at: Location::of(file, u.span),
                package: u.package.clone(),
                names: u.names.iter().map(|(n, _)| n.clone()).collect(),
            })
            .collect(),
        first_line: program
            .forms()
            .iter()
            .enumerate()
            .find(|(i, _)| entry(*i))
            .and_then(|(_, f)| Location::of(file, f.span).line),
        definitions: program
            .forms()
            .iter()
            .enumerate()
            .filter(|(i, _)| entry(*i))
            .flat_map(|(i, f)| {
                names::definitions_of(f)
                    .into_iter()
                    .map(move |(name, span, _)| (i, name, span))
            })
            .map(|(i, name, span)| DefinitionJson {
                at: Location::of(file, span),
                top_level: i,
                name,
            })
            .collect(),
        builtins: {
            let mut b: Vec<String> = checked
                .names
                .scopes()
                .iter()
                .filter(|s| {
                    !matches!(
                        s.namespace,
                        blue_lang_check::Namespace::File(_) | blue_lang_check::Namespace::Bidama(_)
                    )
                })
                .flat_map(|s| s.bindings().map(|b| b.name.clone()))
                .collect();
            b.sort();
            b.dedup();
            b
        },
        reserved: blue_lang_syntax::SURFACE_KEYWORDS
            .iter()
            .chain(blue_lang_syntax::BLOCK_KEYWORDS)
            .copied()
            .collect(),
    };
    serde_json::to_string(&out)
}

// ---- cross-tier overrides ----------------------------------------------------

fn tier_word(t: names::Tier) -> &'static str {
    use names::Tier;
    match t {
        Tier::Local => "local",
        Tier::Own => "own",
        Tier::Imported => "imported",
        Tier::Builtin => "builtin",
    }
}

fn namespace_word(n: &blue_lang_check::Namespace) -> String {
    use blue_lang_check::Namespace;
    match n {
        Namespace::Bidama(p) => p.clone(),
        Namespace::File(_) => "this file".to_string(),
        other => other.to_string(),
    }
}

#[derive(Serialize)]
struct ShadowedJson {
    tier: &'static str,
    namespace: String,
}

#[derive(Serialize)]
struct OverrideJson {
    kind: &'static str,
    name: String,
    #[serde(flatten)]
    at: Location,
    tier: &'static str,
    namespace: String,
    shadowed: Vec<ShadowedJson>,
}

/// One JSON line per cross-tier override in the entry file: a bare name the
/// resolution order bound in a higher tier while a lower tier also had it.
/// Not a diagnostic — each tier is something the author wrote — and recorded
/// so a tool can see every place the order decided.
///
/// # Errors
///
/// Serialization only.
pub fn overrides_json(
    checked: &blue_lang_runtime::pipeline::Checked,
    resolved: &names::Resolved,
) -> Result<String, serde_json::Error> {
    use names::Target;
    let program = &checked.program;
    let file = program.file(ResolvedProgram::ENTRY);
    let mut out = String::new();
    let mut seen = std::collections::BTreeSet::new();
    for r in &resolved.references {
        if r.shadowed.is_empty() || program.owner_of(r.top_level) != Some(ResolvedProgram::ENTRY) {
            continue;
        }
        if !seen.insert((r.span.start, r.span.end, r.written.clone())) {
            continue;
        }
        let Target::Def(ns, _) = &r.ns else { continue };
        let (tier, namespace) = (tier_of_winner(checked, r), namespace_word(ns));
        let line = OverrideJson {
            kind: "override",
            name: r.written.clone(),
            at: Location::of(file, r.span),
            tier,
            namespace,
            shadowed: r
                .shadowed
                .iter()
                .map(|(t, n)| ShadowedJson {
                    tier: tier_word(*t),
                    namespace: namespace_word(n),
                })
                .collect(),
        };
        out.push_str(&serde_json::to_string(&line)?);
        out.push('\n');
    }
    Ok(out)
}

/// The tier a reference's namespaced binding came from: the first non-empty
/// tier of its resolution path.
fn tier_of_winner(
    checked: &blue_lang_runtime::pipeline::Checked,
    r: &names::Reference,
) -> &'static str {
    let own = blue_lang_runtime::pipeline::namespace_of(&checked.program, r.top_level);
    checked
        .names
        .tiers_of(&r.written, &own, r.top_level)
        .into_iter()
        .find(|(_, nss)| !nss.is_empty())
        .map_or("builtin", |(t, _)| tier_word(t))
}
