use std::collections::HashSet;

use tatara_lisp::{Atom, Span, Spanned, SpannedForm};
use tatara_lisp_eval::{Interpreter, Value};

use crate::bundle::SourceBundle;
use crate::docs::{doc_of, Topic};
use crate::pipeline::{compile, namespace_of, runtime_held, Compiled, RunError};
use crate::uses::{Entry, ResolvedProgram};
use crate::Hold;

pub const DOOR: &str = "answer";

pub struct Held {
    base: Interpreter<()>,
    key: String,
    afresh: Option<(Hold, Vec<Spanned>)>,
}

fn loaded(hold: &Hold, forms: &[Spanned]) -> Result<Interpreter<()>, String> {
    let mut interp = runtime_held(hold, "this program");
    for form in forms {
        interp
            .eval_top_form(form, &mut ())
            .map_err(|e| e.to_string())?;
    }
    Ok(interp)
}

fn defined(form: &Spanned) -> Option<&str> {
    let items = form.as_list()?;
    let head = items.first()?.as_symbol()?;
    let target = items.get(1)?;
    matches!(head, "define" | "define-typed")
        .then(|| {
            target
                .as_symbol()
                .or_else(|| target.as_list()?.first()?.as_symbol())
        })
        .flatten()
}

fn keeps_state(form: &Spanned, top: &HashSet<&str>) -> bool {
    if let Some(name) = form.as_symbol() {
        return !top.contains(name)
            && doc_of(name).is_some_and(|d| {
                matches!(d.topic, Topic::Cell | Topic::Concurrency | Topic::Actor)
            });
    }
    let Some(items) = form.as_list() else {
        return false;
    };
    let writes_top = items.first().and_then(Spanned::as_symbol) == Some("set!")
        && items
            .get(1)
            .and_then(Spanned::as_symbol)
            .is_some_and(|name| top.contains(name));
    writes_top || items.iter().any(|item| keeps_state(item, top))
}

fn door_key(compiled: &Compiled) -> Option<String> {
    compiled
        .program
        .forms()
        .iter()
        .enumerate()
        .find_map(|(i, form)| {
            if compiled.program.owner_of(i) != Some(ResolvedProgram::ENTRY) {
                return None;
            }
            let items = form.as_list()?;
            let signature = items.get(1)?.as_list()?;
            let defines = matches!(
                items.first().and_then(Spanned::as_symbol),
                Some("define" | "define-typed")
            );
            let named = defines && signature.len() == 2 && signature[0].as_symbol() == Some(DOOR);
            named.then(|| blue_lang_check::names::key(&namespace_of(&compiled.program, i), DOOR))
        })
}

impl Held {
    /// # Errors
    ///
    /// When the text is not a bundle, the program does not check, a top-level
    /// form raises, or the entry defines no `answer` of one parameter.
    pub fn open(bundle_text: &str) -> Result<Self, String> {
        let bundle = SourceBundle::parse(bundle_text)?;
        crate::set_node_clock(crate::ClockKind::Virtual);
        let hold = Hold::from(crate::session::frame_granting(&[]));
        let path = std::path::PathBuf::from(&bundle.path);
        let entry = Entry {
            path: Some(&path),
            text: &bundle.entry,
        };
        let compiled =
            compile(entry, &bundle, None, Some(&hold)).map_err(|e: RunError| e.to_string())?;
        let key = door_key(&compiled)
            .ok_or_else(|| format!("{} defines no {DOOR}(text)", bundle.path))?;
        let base = loaded(&hold, &compiled.erased)?;
        let top: HashSet<&str> = compiled.erased.iter().filter_map(defined).collect();
        let stateful = compiled.erased.iter().any(|form| keeps_state(form, &top));
        let afresh = stateful.then(|| (hold, compiled.erased.clone()));
        Ok(Self { base, key, afresh })
    }

    /// # Errors
    ///
    /// When `answer` raises, which leaves the held program as it was.
    pub fn ask(&self, text: &str) -> Result<Value, String> {
        let at = Span::synthetic();
        let atom = |a: Atom| Spanned::new(at, SpannedForm::Atom(a));
        let call = Spanned::new(
            at,
            SpannedForm::List(vec![
                atom(Atom::Symbol(self.key.clone())),
                atom(Atom::Str(text.to_string())),
            ]),
        );
        let mut own = match &self.afresh {
            Some((hold, forms)) => loaded(hold, forms)?,
            None => self.base.fork(),
        };
        own.eval_top_form(&call, &mut ()).map_err(|e| e.to_string())
    }
}
