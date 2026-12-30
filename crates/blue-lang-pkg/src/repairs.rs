//! The fixes of blue's own rules that are written in blue
//! (`zenbu/cli/repair.b`): this hands that program a file's text, its trees
//! with their places and the findings that carry no fix, and makes edits of
//! what it answers. A fix it calls sure is machine-applicable; any other is a
//! suggestion.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

use blue_lang_check::{Applicability, Claim, Code, Diagnostic, Edit, Fix, Home, Then};
use blue_lang_runtime::hosted::{load_hosted_in_frame, Hosted};
use blue_lang_runtime::json::{json_to_maps, value_to_json};
use blue_lang_runtime::uses::{Asked, Entry, Loader};
use blue_lang_syntax::doc;
use serde_json::{json, Value as Json};
use tatara_lisp::{Atom, Span, Spanned, SpannedForm};

/// Enough for a finding in a long file; a call past it is stopped, and its
/// findings are asked for again a smaller share at a time.
const REPAIR_STEPS: usize = 30_000_000;

/// How many findings one call of the fixers takes: the first share, and the
/// next when a share is past its steps.
const SHARES: [usize; 4] = [256, 32, 4, 1];

/// How many calls one check makes, so a file with thousands of findings is
/// answered in the time of a few.
const CALLS: usize = 8;

fn budget() -> tatara_lisp_eval::vm::Budget {
    tatara_lisp_eval::vm::Budget {
        fuel: Some(REPAIR_STEPS),
        max_depth: Some(blue_lang_runtime::execution_bounds().max_call_depth),
        quantum: None,
    }
}

/// What the judge of fixes (`zenbu/cli/judge.b`) answers to `word` of `facts`.
///
/// # Errors
///
/// It does not load, or it raised.
pub fn judged(word: &str, facts: &Json) -> Result<Json, String> {
    thread_local!(static JUDGE: Program = const { RefCell::new(None) });
    answer(&JUDGE, "judge.b", word, std::slice::from_ref(facts))
}

/// What `zenbu/cli/editor.b` answers to `word`, for a page being written.
///
/// # Errors
///
/// It does not load, or it raised.
pub fn editor(word: &str, asked: &[Json]) -> Result<Json, String> {
    thread_local!(static EDITOR: Program = const { RefCell::new(None) });
    answer(&EDITOR, "editor.b", word, asked)
}

type Program = RefCell<Option<Result<Hosted<()>, String>>>;

fn answer(
    held: &'static std::thread::LocalKey<Program>,
    name: &str,
    word: &str,
    asked: &[Json],
) -> Result<Json, String> {
    held.with_borrow_mut(|p| {
        let program = p
            .get_or_insert_with(|| load(name))
            .as_mut()
            .map_err(|e| e.clone())?;
        let asked = asked.iter().map(json_to_maps).collect();
        program
            .call_budgeted(word, asked, &mut (), budget())
            .map(|v| value_to_json(&v))
            .map_err(|e| e.to_string())
    })
}

fn load(name: &str) -> Result<Hosted<()>, String> {
    let program = crate::programs::shipped(name);
    let text = program.text.map_err(|e| e.to_string())?;
    load_hosted_in_frame(
        Entry {
            path: Some(Path::new(&program.path)),
            text: &text,
        },
        &program.loader,
        &mut (),
        |_| {},
        &blue_lang_runtime::project_rules::permits,
        budget(),
    )
    .map_err(|e| e.to_string())
}

/// Where each character of a text starts, for a program that counts
/// characters and not bytes.
struct Places(Vec<usize>);

impl Places {
    fn of(text: &str) -> Self {
        let starts = text.char_indices().map(|(i, _)| i);
        Self(starts.chain([text.len()]).collect())
    }

    fn index(&self, byte: usize) -> usize {
        self.0.partition_point(|b| *b < byte)
    }

    fn byte(&self, index: &Json) -> Option<usize> {
        self.0.get(usize::try_from(index.as_u64()?).ok()?).copied()
    }
}

/// A file as the fixers read it: its text and where its characters start.
struct Text<'a> {
    text: &'a str,
    at: Places,
}

impl<'a> Text<'a> {
    fn of(text: &'a str) -> Self {
        Self {
            text,
            at: Places::of(text),
        }
    }

    fn trees(&self) -> Vec<Json> {
        blue_lang_syntax::parse_program_tree(self.text)
            .unwrap_or_default()
            .iter()
            .map(|f| tree(f, &self.at))
            .collect()
    }
}

fn tree(node: &Spanned, at: &Places) -> Json {
    let (from, to) = (at.index(node.span.start), at.index(node.span.end));
    let leaf = |k: &str, v: String| json!({"from": from, "to": to, "k": k, "v": v});
    let of = |kids: &[Spanned]| {
        let of: Vec<Json> = kids.iter().map(|k| tree(k, at)).collect();
        json!({"from": from, "to": to, "of": of})
    };
    match &node.form {
        SpannedForm::List(kids) => of(kids),
        SpannedForm::Quote(k)
        | SpannedForm::Quasiquote(k)
        | SpannedForm::Unquote(k)
        | SpannedForm::UnquoteSplice(k) => tree(k, at),
        SpannedForm::Atom(Atom::Symbol(s)) => leaf("sym", s.to_string()),
        SpannedForm::Atom(Atom::Keyword(s)) => leaf("key", s.to_string()),
        SpannedForm::Atom(Atom::Str(s)) => leaf("str", s.to_string()),
        _ => leaf("lit", node.to_sexp().to_string()),
    }
}

/// The levels whose definitions the fixer of `d` chooses among: the one a
/// qualifier names, or each a `legacy_names` row or a `use` does.
fn levels_of(d: &Diagnostic, text: &str) -> Vec<String> {
    let said = text.get(d.span.start..d.span.end).unwrap_or("");
    let path = |s: &str| s.replace("::", "/");
    match d.code {
        Code::B0010 => said
            .rsplit_once("::")
            .map(|(level, _)| path(level))
            .into_iter()
            .collect(),
        Code::B0020 => vec![path(said)],
        Code::B0022 => {
            let named = |c: char| c.is_alphanumeric() || matches!(c, '_' | ':' | '/' | '?' | '!');
            let homes = said
                .split(|c| !named(c))
                .filter_map(|w| w.rsplit_once("::"))
                .map(|(home, _)| path(home));
            let used = text
                .lines()
                .filter_map(|l| l.strip_prefix("use(\"")?.split('"').next())
                .map(str::to_string);
            homes.chain(used).filter(|l| !l.is_empty()).collect()
        }
        _ => Vec::new(),
    }
}

/// Of the names the definitions of `text` have once a prefix is taken off,
/// the ones blue keeps for itself, and the ones that are builtins.
fn stripped_words(text: &str) -> (Vec<String>, Vec<String>) {
    let table = blue_lang_runtime::pipeline::standard_names();
    let words: std::collections::BTreeSet<&str> = text
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '?' | '!')))
        .flat_map(|w| w.match_indices('_').map(|(i, _)| &w[i + 1..]))
        .filter(|w| !w.is_empty())
        .collect();
    let owned = |keep: &dyn Fn(&str) -> bool| -> Vec<String> {
        words
            .iter()
            .filter(|w| keep(w))
            .map(|w| (*w).to_string())
            .collect()
    };
    (
        owned(&|w| blue_lang_syntax::is_reserved_word(w) || table.answered_before_a_definition(w)),
        owned(&|w| table.builtin(w)),
    )
}

fn defined(level: &str, loader: &dyn Loader) -> Vec<String> {
    let files = loader.load(level).unwrap_or_default();
    let forms = files
        .iter()
        .flat_map(|(_, src)| blue_lang_syntax::parse_program_documented(src).unwrap_or_default());
    forms
        .filter_map(|form| {
            let mut at = &form;
            while let Some(inner) = doc::attributed(at) {
                at = inner;
            }
            doc::defined_name(doc::documented(at).map_or(at, |(_, d)| d)).map(str::to_string)
        })
        .collect()
}

/// The files a fix may edit: the one its finding is in, its package's
/// Bluefile and its project's.
struct Files<'a> {
    source: Text<'a>,
    package: Option<Text<'a>>,
    project: Option<Text<'a>>,
    /// The entry as the project's lock names it, and the image repository of
    /// the service it is.
    row: Option<(String, String)>,
}

fn edit_of(e: &Json, files: &Files<'_>) -> Option<Edit> {
    let (home, file) = match e["in"].as_str() {
        Some("package") => (Home::Package, files.package.as_ref()?),
        Some("project") => (Home::Project, files.project.as_ref()?),
        Some(_) => return None,
        None => (Home::Source, &files.source),
    };
    let span = Span::new(file.at.byte(&e["from"])?, file.at.byte(&e["to"])?);
    Some(Edit {
        home,
        span,
        original: file.text.get(span.start..span.end)?.to_string(),
        replacement: e["new"].as_str()?.to_string(),
    })
}

fn fix_of(f: &Json, files: &Files<'_>) -> Option<Fix> {
    let edits: Vec<Edit> = f["edits"]
        .as_array()?
        .iter()
        .map(|e| edit_of(e, files))
        .collect::<Option<_>>()?;
    let elsewhere = edits.iter().any(|e| e.home != Home::Source);
    let then = match f["run"].as_str() {
        Some(command) => Then::Run(command.to_string()),
        None if elsewhere || f["relock"] == json!(true) => Then::Relock,
        None => Then::Nothing,
    };
    if edits.is_empty() && then == Then::Nothing {
        return None;
    }
    Some(Fix {
        then,
        message: f["say"].as_str()?.to_string(),
        edits,
        claim: match (f["only"].as_str(), f["from"].as_str()) {
            _ if f["gap"] == json!(true) => Claim::Gap,
            (_, Some(source)) => Claim::Fact(source.to_string()),
            (Some(why), None) => Claim::Closed(why.to_string()),
            (None, None) => Claim::Open,
        },
        applicability: if f["sure"] == json!(true) {
            Applicability::MachineApplicable
        } else {
            Applicability::MaybeIncorrect
        },
    })
}

/// Say `why` on stderr, once in a process: a fixer that fails leaves its
/// findings with no fix, and a check of many files fails the same way in each.
fn say_once(why: &str) {
    static SAID: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    let mut said = SAID
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if said.insert(why.to_string()) {
        eprintln!("blue: {why}");
    }
}

/// The fixes for the findings `asked` holds, each with the index of the
/// finding it repairs, and how many findings were looked at. A program that does not load, a rule's fixer that
/// raises, and the findings past the calls of one check are said on stderr.
#[must_use]
pub fn repairs(asked: &Asked<'_>, loader: &dyn Loader) -> (Vec<(usize, Fix)>, usize) {
    let mut out = Vec::new();
    let mut from = 0;
    let mut share = 0;
    for _ in 0..CALLS {
        let rest = &asked.found[from..];
        if rest.is_empty() {
            break;
        }
        let part = &rest[..rest.len().min(SHARES[share])];
        let one = Asked {
            entry: asked.entry,
            text: asked.text,
            package: asked.package,
            found: part,
        };
        let answer = match part {
            [d] if d.code == Code::B0006 && unread(asked.text) => reread(&one, d, loader),
            _ => written(&one, loader, false).map(placed),
        };
        match answer {
            Ok(fixes) => {
                out.extend(fixes.into_iter().map(|(n, f)| (from + n, f)));
                from += part.len();
            }
            Err(why) => {
                let smaller = (share + 1..SHARES.len()).find(|s| SHARES[*s] < part.len());
                if let Some(s) = smaller {
                    share = s;
                } else {
                    say_once(&format!("no rule's fix can be written: {why}"));
                    from += part.len();
                }
            }
        }
    }
    let left = asked.found.len() - from;
    if left > 0 {
        say_once(&format!(
            "{left} finding(s) in this file were not tried in this run: writing fixes stops after {CALLS} calls of {REPAIR_STEPS} steps. Repair the others and check again"
        ));
    }
    (out, from)
}

/// How many ways of closing a file are read again, and how many are kept.
const TRIED: usize = 256;
const KEPT: usize = 3;

/// A fix a fixer wrote, the finding it is of, and whether it is offered only
/// when it gives a whole file.
type Tried = (usize, Fix, bool);

fn placed(tried: Vec<Tried>) -> Vec<(usize, Fix)> {
    tried.into_iter().map(|(n, fix, _)| (n, fix)).collect()
}

fn unread(text: &str) -> bool {
    blue_lang_syntax::parse_program_tree(text).is_err()
}

/// The fix of a file that does not parse. The first top-level form that does
/// not is read as a file of its own, so what it left open is closed inside it
/// and a long file costs what a short one does; the whole file is read only
/// when that repairs nothing.
fn reread(
    asked: &Asked<'_>,
    d: &Diagnostic,
    loader: &dyn Loader,
) -> Result<Vec<(usize, Fix)>, String> {
    let too_deep = d.message.contains("nests deeper");
    let form = (!too_deep).then(|| unread_form(asked.text)).flatten();
    let mut tried: Vec<Tried> = Vec::new();
    if let Some((from, text)) = form {
        if let Some(own) = blue_lang_runtime::pipeline::syntax_diagnostic(text) {
            let one = Asked {
                entry: asked.entry,
                text,
                package: asked.package,
                found: &[&own],
            };
            let open = blue_lang_syntax::parse_program_documented(text).is_err();
            let (whole, fixes) = mended(text, &own, written(&one, loader, open)?);
            tried.extend(fixes.into_iter().map(|(n, mut fix)| {
                for e in fix.edits.iter_mut().filter(|e| e.home == Home::Source) {
                    e.span = Span::new(e.span.start + from, e.span.end + from);
                }
                (n, fix, false)
            }));
            if whole {
                return Ok(placed(tried));
            }
        }
    }
    tried.extend(written(asked, loader, false)?);
    Ok(mended(asked.text, d, tried).1)
}

/// Words that go on with the form above them at the margin.
const GOES_ON: [&str; 14] = [
    "end", "else", "elsif", "when", "rescue", "ensure", "and", "or", ")", "]", "}", ",", ".", "|>",
];

/// The first top-level form that does not parse alone, with what documents
/// it, and where it starts. A form starts at the margin; one whose text lost
/// its quote swallows the forms below, so it ends at the next line that
/// starts there.
fn unread_form(text: &str) -> Option<(usize, &str)> {
    use blue_lang_syntax::TokenKind;
    let alone = |from: usize, to: usize| {
        let form = text.get(from..to)?;
        unread(form).then_some((from, form))
    };
    let mut start = 0;
    let mut attributes = true;
    let mut margin = true;
    for t in blue_lang_syntax::lex_lossless(text) {
        let said = said_at(text, t.span);
        if runs_on(&t.kind, said) {
            if let Some(form) = alone(start, margin_below(text, t.span.start)) {
                return Some(form);
            }
        }
        match t.kind {
            TokenKind::Newline => margin = true,
            TokenKind::Comment(_) | TokenKind::Eof => {}
            TokenKind::Whitespace => margin = false,
            _ => {
                if std::mem::take(&mut margin) && !GOES_ON.contains(&said) {
                    if !attributes {
                        if let Some(form) = alone(start, t.span.start) {
                            return Some(form);
                        }
                        start = t.span.start;
                    }
                    attributes = said.starts_with('@');
                }
            }
        }
    }
    alone(start, text.len())
}

/// Where the next line below a place starts a form at the margin.
fn margin_below(text: &str, from: usize) -> usize {
    let starts_one = |line: &str| {
        let word = line
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap_or("");
        line.starts_with(|c: char| c.is_alphabetic() || "@_#\"[{(".contains(c))
            && !GOES_ON.contains(&word)
    };
    text[from..]
        .match_indices('\n')
        .map(|(i, _)| from + i + 1)
        .find(|at| starts_one(&text[*at..]))
        .unwrap_or(text.len())
}

/// The fixes that give a whole file back, in the order they were written, and
/// true; with none, the one that lets the parser read furthest past the
/// fault, so a form with two faults is repaired one at a time.
fn mended(text: &str, d: &Diagnostic, fixes: Vec<Tried>) -> (bool, Vec<(usize, Fix)>) {
    let reads = |fix: &Fix| -> Option<usize> {
        let mut edits: Vec<&Edit> = fix.edits.iter().collect();
        edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
        let mut out = text.to_string();
        let mut grown = 0_isize;
        for e in edits {
            if e.home != Home::Source || out.get(e.span.start..e.span.end).is_none() {
                return None;
            }
            out.replace_range(e.span.start..e.span.end, &e.replacement);
            grown += e.replacement.len() as isize - e.original.len() as isize;
        }
        Some(match blue_lang_syntax::parse_program_tree(&out) {
            Ok(_) => usize::MAX,
            Err(e) => e.span.start.saturating_add_signed(-grown),
        })
    };
    let mut whole = Vec::new();
    let mut furthest: Option<(usize, (usize, Fix))> = None;
    let mut first = None;
    for (n, fix, whole_only) in fixes.into_iter().take(TRIED) {
        let at = reads(&fix).unwrap_or(0);
        if at == usize::MAX {
            if whole
                .iter()
                .any(|(_, f): &(usize, Fix)| f.edits == fix.edits)
            {
                continue;
            }
            whole.push((n, fix));
            if whole.len() == KEPT {
                break;
            }
        } else if whole_only {
            continue;
        } else if at > furthest.as_ref().map_or(d.span.end, |(a, _)| *a) {
            furthest = Some((at, (n, fix)));
        } else {
            first.get_or_insert((n, fix));
        }
    }
    if whole.is_empty() {
        (
            false,
            furthest.map(|(_, f)| f).or(first).into_iter().collect(),
        )
    } else {
        (true, whole)
    }
}

fn said_at(text: &str, at: Span) -> &str {
    text.get(at.start..at.end).unwrap_or("")
}

/// Whether a token is a text whose quote is likely missing: one the lexer
/// refuses, one with a line break of its own, outside its `#{…}`, or a
/// comment with half a text in it.
fn runs_on(kind: &blue_lang_syntax::TokenKind, said: &str) -> bool {
    use blue_lang_syntax::TokenKind;
    let breaks = |s: &str| s.matches('\n').count();
    match kind {
        TokenKind::Error(_) => true,
        TokenKind::Comment(_) => said.matches('"').count() % 2 == 1,
        TokenKind::Str(_) => !said.starts_with("\"\"\"") && breaks(said) > 0,
        TokenKind::InterpolatedStr { exprs, .. } => {
            !said.starts_with("\"\"\"") && breaks(said) > exprs.iter().map(|e| breaks(e)).sum()
        }
        _ => false,
    }
}

/// The words of a file with where each stands, for a fixer that closes what
/// is open: its text, whether it is the first of its line, and how far that
/// line is indented.
fn words_of(text: &str, at: &Places) -> Vec<Json> {
    use blue_lang_syntax::TokenKind;
    let mut out = Vec::new();
    let mut line = 0;
    let mut first = true;
    for t in blue_lang_syntax::lex_lossless(text) {
        match t.kind {
            TokenKind::Newline => {
                line = t.span.end;
                first = true;
            }
            TokenKind::Comment(_) if !runs_on(&t.kind, said_at(text, t.span)) => {}
            TokenKind::Whitespace | TokenKind::Eof => {}
            _ => {
                let said = said_at(text, t.span);
                let indented = text[line..].len() - text[line..].trim_start_matches(' ').len();
                out.push(json!({
                    "v": said,
                    "unread": runs_on(&t.kind, said),
                    "from": at.index(t.span.start),
                    "to": at.index(t.span.end),
                    "first": first,
                    "pad": indented,
                    "line": line,
                }));
                first = false;
            }
        }
    }
    out
}

fn facts_of(asked: &Asked<'_>, files: &Files<'_>, loader: &dyn Loader, closing: bool) -> Json {
    let found = asked.found;
    let source = &files.source;
    let read = |t: &Option<Text<'_>>| {
        t.as_ref()
            .map(|t| json!({"text": t.text, "forms": t.trees()}))
    };
    let levels: serde_json::Map<String, Json> = found
        .iter()
        .flat_map(|d| levels_of(d, asked.text))
        .map(|l| (l.clone(), json!(defined(&l, loader))))
        .collect();
    let effects = asked
        .entry
        .filter(|_| found.iter().any(|d| d.code == Code::B0099))
        .and_then(|e| loader.effects(e).ok());
    let version = asked.package.and_then(|p| {
        let dir = asked.entry.and_then(Path::parent);
        loader.version(p, None).or_else(|| loader.version(p, dir))
    });
    let (kept, builtins) = if found
        .iter()
        .any(|d| matches!(d.code, Code::B0013 | Code::B0014 | Code::B0043))
    {
        stripped_words(asked.text)
    } else {
        (Vec::new(), Vec::new())
    };
    let schema = asked
        .entry
        .filter(|_| {
            found
                .iter()
                .any(|d| matches!(d.code, Code::B0049 | Code::B0050))
        })
        .and_then(|e| loader.frontend(e)?.table)
        .and_then(|(_, table)| blue_lang_check::data_laws::Schema::read(&table).ok())
        .map(|s| json!({"types": s.types, "enums": s.enums}));
    let moved: serde_json::Map<String, Json> = found
        .iter()
        .filter(|d| matches!(d.code, Code::B0019 | Code::B0074))
        .flat_map(|d| d.message.split('`').skip(1).step_by(2))
        .filter_map(|old| {
            let now = crate::needs::named_now(old, loader);
            let range = loader
                .version(&now, None)
                .and_then(|v| crate::Version::parse(&v).ok())
                .map_or_else(
                    || "*".to_string(),
                    |v| crate::needs::compatible(v).to_string(),
                );
            (now != old).then(|| (old.to_string(), json!({"now": now, "range": range})))
        })
        .collect();
    let forms = source.trees();
    let form_of = |from: usize, to: usize| {
        let n = forms.partition_point(|f| f["to"].as_u64().is_some_and(|e| e < to as u64));
        let held = forms.get(n)?;
        let holds = held["from"].as_u64()? <= from as u64 && to as u64 <= held["to"].as_u64()?;
        holds.then_some(n)
    };
    let words = closing.then(|| words_of(asked.text, &source.at));
    json!({
        "text": asked.text,
        "words": words,
        "moved": moved,
        "schema": schema,
        "program": files.row.as_ref().map(|(program, _)| program),
        "repository": files.row.as_ref().map(|(_, repository)| repository),
        "kept": kept,
        "builtins": builtins,
        "package": asked.package,
        "version": version,
        "effects": effects,
        "controls": blue_lang_check::controls::CATALOGS
            .iter()
            .map(|c| (c.prefix.to_string(), json!(c.families)))
            .collect::<serde_json::Map<String, Json>>(),
        "head": doc::head_end(asked.text).map(|b| source.at.index(b)),
        "levels": levels,
        "bluefile": read(&files.package),
        "project": read(&files.project),
        "found": found.iter().map(|d| {
            let (from, to) = (source.at.index(d.span.start), source.at.index(d.span.end));
            json!({
                "code": d.code.as_str(),
                "message": d.message,
                "help": d.help,
                "from": from,
                "to": to,
                "in": form_of(from, to),
            })
        }).collect::<Vec<_>>(),
        "forms": forms,
    })
}

fn written(asked: &Asked<'_>, loader: &dyn Loader, closing: bool) -> Result<Vec<Tried>, String> {
    thread_local!(static FIXERS: RefCell<Option<Result<Hosted<()>, String>>> = const { RefCell::new(None) });
    let found = asked.found;
    let bluefile = |home: Home, of: &dyn Fn(Code) -> bool| {
        asked
            .entry
            .filter(|_| found.iter().any(|d| of(d.code)))
            .and_then(|e| loader.bluefile(e, home))
    };
    let package = bluefile(Home::Package, &|c| {
        matches!(c, Code::B0019 | Code::B0022 | Code::B0074)
    });
    let project = bluefile(Home::Project, &|c| matches!(c, Code::B0092 | Code::B0099));
    let files = Files {
        source: Text::of(asked.text),
        package: package.as_ref().map(|(_, t)| Text::of(t)),
        project: project.as_ref().map(|(_, t)| Text::of(t)),
        row: project
            .is_some()
            .then(|| crate::lock::row_of(asked.entry?))
            .flatten(),
    };
    let facts = facts_of(asked, &files, loader, closing);
    let said = FIXERS.with_borrow_mut(|f| {
        let fixers = f
            .get_or_insert_with(|| load("repair.b"))
            .as_mut()
            .map_err(|e| e.clone())?;
        let facts = vec![json_to_maps(&facts)];
        fixers
            .call_budgeted("repairs", facts, &mut (), budget())
            .map_err(|e| e.to_string())
    })?;
    let said = value_to_json(&said);
    let mut out = Vec::new();
    for f in said.as_array().into_iter().flatten() {
        let n = f["n"].as_u64().and_then(|n| usize::try_from(n).ok());
        let code = n
            .and_then(|n| found.get(n))
            .map_or("a rule", |d| d.code.as_str());
        if let Some(raised) = f["raised"].as_str() {
            say_once(&format!("the fixer of {code} raised: {raised}"));
        } else if let (Some(n), Some(fix)) = (n, fix_of(f, &files)) {
            out.push((n, fix, f["whole"] == true));
        } else {
            say_once(&format!(
                "the fixer of {code} answered a fix that does not fit the file"
            ));
        }
    }
    Ok(out)
}
