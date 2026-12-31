use tatara_lisp::{Atom, Span, Spanned, SpannedForm};
use tatara_lisp_eval::{Interpreter, Value};

use crate::bundle::SourceBundle;
use crate::def_hash::hash_program;
use crate::pipeline::{compile, namespace_of, runtime_held, Compiled, RunError};
use crate::reach::reach_program;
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

/// Whether what `door` answers is a function of its text alone, so nothing an
/// ask does can reach the next one: `reach`'s allow-list, which takes a word it
/// does not know as one that keeps a value.
fn answers_from_its_text_alone(lowered: &[Spanned], door: &str) -> bool {
    let hashes = hash_program(lowered);
    let reach = reach_program(&crate::erase::unfused(lowered), &hashes);
    hashes
        .defs()
        .iter()
        .zip(reach)
        .any(|(def, reach)| def.key == door && reach.is_pure())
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
        let afresh = (!answers_from_its_text_alone(&compiled.lowered, &key))
            .then(|| (hold, compiled.erased));
        Ok(Self { base, key, afresh })
    }

    /// What `told` makes of the answer. The program that answered ends after
    /// that, so nothing it made outlives the ask.
    ///
    /// # Errors
    ///
    /// When `answer` raises, which leaves the held program as it was.
    pub fn ask<T>(&self, text: &str, told: impl FnOnce(&Value) -> T) -> Result<T, String> {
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
        let answer = own
            .eval_top_form(&call, &mut ())
            .map(|value| told(&value))
            .map_err(|e| e.to_string());
        own.end();
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loads_afresh(entry: &str) -> bool {
        let bundle = SourceBundle {
            path: "edge.b".to_string(),
            entry: entry.to_string(),
            ..SourceBundle::default()
        };
        Held::open(&bundle.to_json())
            .unwrap_or_else(|why| panic!("{entry}: {why}"))
            .afresh
            .is_some()
    }

    #[test]
    fn a_program_that_only_computes_is_held_and_not_loaded_again() {
        for entry in [
            "def answer(text)\n  \"<#{text}>\"\nend\n",
            "greeting = \"hello\"\n\ndef greet(name)\n  \"#{greeting} #{name}\"\nend\n\ndef answer(text)\n  greet(text)\nend\n",
            "def answer(text)\n  n = length(text)\n  set!(n, n + 1)\n  n\nend\n",
        ] {
            assert!(!loads_afresh(entry), "{entry}");
        }
    }

    #[test]
    fn a_program_that_can_keep_a_value_is_loaded_again_for_each_ask() {
        for entry in [
            "seen = \"nobody\"\n\ndef answer(text)\n  before = seen\n  set!(seen, text)\n  before\nend\n",
            "seen = cell(\"nobody\")\n\ndef answer(text)\n  before = cell_get(seen)\n  cell_put(seen, text)\n  before\nend\n",
            "def counter()\n  n = 0\n  fn(_x)\n    set!(n, n + 1)\n    n\n  end\nend\n\nbump = counter\n\ndef answer(text)\n  bump(text)\nend\n",
            "def answer(_text)\n  to_s(gensym(\"g\"))\nend\n",
        ] {
            assert!(loads_afresh(entry), "{entry}");
        }
    }

    #[test]
    fn an_answer_that_holds_its_program_is_freed_when_the_ask_ends() {
        for entry in [
            "def answer(text)\n  fn(_x) answer(text) end\nend\n",
            "kept = cell(nil)\n\ndef answer(text)\n  again = fn(_x) answer(text) end\n  cell_put(kept, again)\n  again\nend\n",
        ] {
            let bundle = SourceBundle {
                path: "edge.b".to_string(),
                entry: entry.to_string(),
                ..SourceBundle::default()
            };
            let held = Held::open(&bundle.to_json()).unwrap_or_else(|why| panic!("{entry}: {why}"));
            let left = held
                .ask("x", |value| match value {
                    Value::Closure(made) => std::sync::Arc::downgrade(made),
                    other => panic!("{entry}: {}", other.type_name()),
                })
                .unwrap_or_else(|why| panic!("{entry}: {why}"));
            assert!(left.upgrade().is_none(), "{entry}");
        }
    }
}
