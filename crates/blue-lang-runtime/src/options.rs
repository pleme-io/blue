use std::sync::Arc;

use tatara_lisp::Span;
use tatara_lisp_eval::{EvalError, MapKey, Value};

pub(crate) fn field<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    match v {
        Value::Map(m) => m.get(&MapKey::Keyword(Arc::from(name))),
        _ => None,
    }
}

pub(crate) fn bad_option(word: &'static str, message: String, span: Span) -> EvalError {
    crate::errors::raise_kind("bad_option", format!("{word}: {message}"), span)
}
