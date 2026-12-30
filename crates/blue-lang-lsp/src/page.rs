//! A page while a person writes it: the lines, the trees and the words the
//! server hands to `zenbu/cli/editor.b`, and the answers in LSP's terms.
//! What to answer is decided there; with no such program every answer is
//! empty.

use std::rc::Rc;

use blue_lang_mondou::{Completion, CompletionKind};
use blue_lang_syntax::{Span, Spanned, SpannedForm};
use serde_json::{json, Value};

use crate::analysis::LineIndex;

/// Asks a word of `editor.b`; see [`crate::Server::with_editor`].
pub type Editor = Box<dyn Fn(&str, &[Value]) -> Result<Value, String> + Send>;

/// How many lines above the cursor are handed over: a form longer than this
/// is read from its middle.
const ABOVE: usize = 400;

/// The lines down to the one `offset` is on, that line's number, and how many
/// characters of it stand before `offset`.
pub(crate) fn above(text: &str, offset: usize) -> (Vec<&str>, usize, usize) {
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let from = line.saturating_sub(ABOVE);
    let lines = text.split('\n').skip(from).take(line - from + 1).collect();
    (lines, line, before[start..].chars().count())
}

/// Is `offset` in a name that follows one dot?
pub(crate) fn after_dot(text: &str, offset: usize) -> bool {
    let before = text.get(..offset).unwrap_or(text);
    let left = before.trim_end_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '?'));
    left.ends_with('.') && !left.ends_with("..")
}

/// Each word a call could be made of, with its parameters as written.
pub(crate) fn words(found: &[Completion]) -> Vec<Value> {
    let asks = |c: &Completion| match (c.kind, &c.signature) {
        (CompletionKind::Function, Some(s)) if s.contains('(') => {
            json!([
                c.insert.as_ref().unwrap_or(&c.label),
                blue_lang_mondou::parameters_of(s)
            ])
        }
        _ => Value::Null,
    };
    found.iter().map(asks).collect()
}

pub(crate) fn field_rows(fields: &[Value]) -> Vec<Value> {
    let row = |(i, f): (usize, &Value)| {
        json!({
            "label": f["label"],
            "kind": 5,
            "detail": f["says"],
            "sortText": format!("{i:05}"),
        })
    };
    fields.iter().enumerate().map(row).collect()
}

pub(crate) fn form_rows(forms: &[Value]) -> Vec<Value> {
    let row = |(i, f): (usize, &Value)| {
        json!({
            "label": f["label"],
            "kind": 15,
            "detail": f["says"],
            "insertText": f["text"],
            "insertTextFormat": 2,
            "sortText": format!("!{i:05}"),
        })
    };
    forms.iter().enumerate().map(row).collect()
}

/// `node` with its places in bytes, as `grown` walks it.
fn tree(node: &Spanned) -> Value {
    let (from, to) = (node.span.start, node.span.end);
    match &node.form {
        SpannedForm::List(kids) => {
            json!({"from": from, "to": to, "of": kids.iter().map(tree).collect::<Vec<_>>()})
        }
        SpannedForm::Quote(k)
        | SpannedForm::Quasiquote(k)
        | SpannedForm::Unquote(k)
        | SpannedForm::UnquoteSplice(k) => tree(k),
        _ => json!({"from": from, "to": to}),
    }
}

/// The top-level form around `offset`, for `grown`.
pub(crate) fn form_at(forms: &[Spanned], offset: usize) -> Vec<Value> {
    let around = |f: &&Spanned| f.span.start <= offset && offset <= f.span.end;
    forms.iter().filter(around).map(tree).collect()
}

/// A selection chain from `[from, to]` places, the smallest first.
pub(crate) fn chain(grown: &Value, offset: usize, index: &LineIndex) -> Value {
    let place = |v: &Value| usize::try_from(v.as_u64()?).ok();
    let spans = grown.as_array().into_iter().flatten().rev();
    let mut out = Value::Null;
    for (from, to) in spans.filter_map(|s| Some((place(&s[0])?, place(&s[1])?))) {
        out = linked(index, Span::new(from, to), out);
    }
    if out.is_null() {
        return linked(index, Span::new(offset, offset), out);
    }
    out
}

fn linked(index: &LineIndex, span: Span, parent: Value) -> Value {
    let mut here = json!({ "range": crate::server::range_json(index.range(span)) });
    if !parent.is_null() {
        here["parent"] = parent;
    }
    here
}

/// What was folded last: the text, and the answer about it.
pub(crate) type Folded = (Rc<str>, Value);

/// The folds of `text`, read again only where it differs from `was`.
pub(crate) fn folds(
    was: Option<&Folded>,
    text: &str,
    ask: &dyn Fn(&str, &[Value]) -> Option<Value>,
) -> Option<Value> {
    let lines: Vec<&str> = text.split('\n').collect();
    let Some((before, found)) = was else {
        return ask("folds", &[json!(lines)]);
    };
    if &**before == text {
        return Some(found.clone());
    }
    let old: Vec<&str> = before.split('\n').collect();
    let same = |(a, b): &(&&str, &&str)| a == b;
    let from = old.iter().zip(&lines).take_while(same).count();
    let most = old.len().min(lines.len()) - from;
    let tail = old.iter().rev().zip(lines.iter().rev());
    let tail = tail.take(most).take_while(same).count();
    let (gone, came) = (old.len() - from - tail, lines.len() - from - tail);
    ask(
        "refolded",
        &[
            found.clone(),
            json!(lines),
            json!(from),
            json!(gone),
            json!(came),
        ],
    )
}

pub(crate) fn folding_ranges(found: &Value) -> Vec<Value> {
    let range = |f: &Value| {
        let mut r = json!({ "startLine": f["from"], "endLine": f["to"] });
        if f["kind"] == "doc" {
            r["kind"] = json!("comment");
        }
        r
    };
    found.as_array().into_iter().flatten().map(range).collect()
}
