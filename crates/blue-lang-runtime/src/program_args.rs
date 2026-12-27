//! The program's own arguments, `argv` and `argv_get`.
//!
//! An embedder names them as data, so they need no host import: the CLI
//! names what follows `blue run <file>`, and the zero-import wasm module
//! names what its embedder passed in memory. Only a host build falls back
//! to the process's own arguments when no embedder named any.

use std::sync::Arc;

use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Value};

static PROGRAM_ARGS: std::sync::RwLock<Option<Vec<String>>> = std::sync::RwLock::new(None);

/// Name the running program's arguments for `argv` and `argv_get`. The last
/// call counts, so an embedder that keeps one module and runs a second
/// program in it hands that program its own arguments.
pub fn set_program_args(args: Vec<String>) {
    *PROGRAM_ARGS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(args);
}

/// The arguments `argv` answers with: those the embedder named, or else, on
/// a host build, the process's own after argv[0].
fn program_args() -> Vec<String> {
    let named = PROGRAM_ARGS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    named.unwrap_or_else(|| {
        if cfg!(feature = "host") {
            std::env::args().skip(1).collect()
        } else {
            Vec::new()
        }
    })
}

/// Bind `argv` and `argv_get` in `interp`.
pub fn install<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn("argv", Arity::Exact(0), |_: &[Value], _: &mut H, _| {
        Ok(Value::list(
            program_args()
                .into_iter()
                .map(|s| Value::Str(Arc::from(s)))
                .collect::<Vec<_>>(),
        ))
    });
    interp.register_fn(
        "argv_get",
        Arity::Range(1, 2),
        |args: &[Value], _: &mut H, span| {
            let Value::Int(n) = &args[0] else {
                return Err(EvalError::native_fn(
                    "argv_get",
                    format!("expected an integer, got {}", args[0].type_name()),
                    span,
                ));
            };
            let Ok(idx) = usize::try_from(*n) else {
                return Err(EvalError::native_fn(
                    "argv_get",
                    format!("index must be >= 0, got {n}"),
                    span,
                ));
            };
            Ok(program_args()
                .get(idx)
                .map(|a| Value::Str(Arc::from(a.as_str())))
                .or_else(|| args.get(1).cloned())
                .unwrap_or(Value::Nil))
        },
    );
}
