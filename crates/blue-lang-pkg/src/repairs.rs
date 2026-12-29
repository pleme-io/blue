//! The fixes of blue's own rules that are written in blue
//! (`zenbu/cli/repair.b`): this hands that program a file's text, its trees
//! with their places and the findings that carry no fix, and makes edits of
//! what it answers. A fix it calls sure is machine-applicable; any other is a
//! suggestion.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

use blue_lang_check::{Applicability, Code, Diagnostic, Edit, Fix};
use blue_lang_runtime::hosted::{load_hosted_in_frame, Hosted};
use blue_lang_runtime::json::{json_to_maps, value_to_json};
use blue_lang_runtime::uses::{Entry, Loader};
use blue_lang_syntax::doc;
use serde_json::{json, Value as Json};
use tatara_lisp::{Atom, Span, Spanned, SpannedForm};

fn budget() -> tatara_lisp_eval::vm::Budget {
    tatara_lisp_eval::vm::Budget {
        fuel: Some(blue_lang_runtime::project_rules::RULE_STEPS),
        max_depth: Some(blue_lang_runtime::execution_bounds().max_call_depth),
        quantum: None,
    }
}

fn load() -> Result<Hosted<()>, String> {
    let program = crate::programs::shipped("repair.b");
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

fn level(d: &Diagnostic, text: &str) -> Option<String> {
    let said = text.get(d.span.start..d.span.end)?;
    match d.code {
        Code::B0010 => Some(said.rsplit_once("::")?.0.replace("::", "/")),
        Code::B0020 => Some(said.replace("::", "/")),
        _ => None,
    }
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

fn fix_of(f: &Json, text: &str, at: &Places) -> Option<(usize, Fix)> {
    let edit = |e: &Json| {
        let span = Span::new(at.byte(&e["from"])?, at.byte(&e["to"])?);
        Some(Edit {
            span,
            original: text.get(span.start..span.end)?.to_string(),
            replacement: e["new"].as_str()?.to_string(),
        })
    };
    let fix = Fix {
        message: f["say"].as_str()?.to_string(),
        edits: f["edits"]
            .as_array()?
            .iter()
            .map(edit)
            .collect::<Option<_>>()?,
        applicability: if f["sure"] == json!(true) {
            Applicability::MachineApplicable
        } else {
            Applicability::MaybeIncorrect
        },
    };
    Some((usize::try_from(f["n"].as_u64()?).ok()?, fix))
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

/// The fixes for `found`, findings in one file's `text`, each with the index
/// of the finding it repairs. A program that does not load, and a rule's
/// fixer that raises, is said on stderr.
#[must_use]
pub fn repairs(
    text: &str,
    found: &[&Diagnostic],
    package: bool,
    loader: &dyn Loader,
) -> Vec<(usize, Fix)> {
    match written(text, found, package, loader) {
        Ok(fixes) => fixes,
        Err(why) => {
            say_once(&format!("no rule's fix can be written: {why}"));
            Vec::new()
        }
    }
}

fn written(
    text: &str,
    found: &[&Diagnostic],
    package: bool,
    loader: &dyn Loader,
) -> Result<Vec<(usize, Fix)>, String> {
    thread_local!(static FIXERS: RefCell<Option<Result<Hosted<()>, String>>> = const { RefCell::new(None) });
    let at = Places::of(text);
    let levels: serde_json::Map<String, Json> = found
        .iter()
        .filter_map(|d| level(d, text))
        .map(|l| (l.clone(), json!(defined(&l, loader))))
        .collect();
    let forms = blue_lang_syntax::parse_program_tree(text).unwrap_or_default();
    let facts = json!({
        "text": text,
        "package": package,
        "head": doc::head_end(text).map(|b| at.index(b)),
        "levels": levels,
        "forms": forms.iter().map(|f| tree(f, &at)).collect::<Vec<_>>(),
        "found": found.iter().map(|d| json!({
            "code": d.code.as_str(),
            "message": d.message,
            "help": d.help,
            "from": at.index(d.span.start),
            "to": at.index(d.span.end),
        })).collect::<Vec<_>>(),
    });
    let said = FIXERS.with_borrow_mut(|f| {
        let fixers = f.get_or_insert_with(load).as_mut().map_err(|e| e.clone())?;
        let facts = vec![json_to_maps(&facts)];
        fixers
            .call_budgeted("repairs", facts, &mut (), budget())
            .map_err(|e| e.to_string())
    })?;
    let said = value_to_json(&said);
    let fixes = said.as_array().into_iter().flatten();
    let mut out = Vec::new();
    for f in fixes {
        let of = || {
            let n = usize::try_from(f["n"].as_u64()?).ok()?;
            found.get(n).map(|d| d.code.as_str())
        };
        if let Some(raised) = f["raised"].as_str() {
            say_once(&format!(
                "the fixer of {} raised: {raised}",
                of().unwrap_or("a rule")
            ));
        } else if let Some(fix) = fix_of(f, text, &at) {
            out.push(fix);
        } else {
            say_once(&format!(
                "the fixer of {} answered a fix that does not fit the file",
                of().unwrap_or("a rule")
            ));
        }
    }
    Ok(out)
}
