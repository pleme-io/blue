use std::sync::Arc;

use blue_seam::ty::SeamType;
use blue_seam::SeamBudget;
use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Value};

pub fn install_seam_stdlib<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "seam_emit",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let mut budget = SeamBudget::new();
            let (bytes, _) = blue_seam::to_flat(&SeamType::Value, &args[0], &mut budget)
                .map_err(|e| EvalError::native_fn("seam_emit", e.to_string(), span))?;
            Ok(Value::Str(Arc::from(blue_seam::hex_encode(&bytes))))
        },
    );
    interp.register_fn(
        "seam_take",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let Value::Str(text) = &args[0] else {
                return Err(EvalError::native_fn(
                    "seam_take",
                    "a seam buffer is hex text",
                    span,
                ));
            };
            let bytes = blue_seam::hex_decode(text)
                .ok_or_else(|| EvalError::native_fn("seam_take", "the buffer is not hex", span))?;
            let mut budget = SeamBudget::new();
            let verified = blue_seam::verify(&bytes, &SeamType::Value, &mut budget)
                .map_err(|e| EvalError::native_fn("seam_take", e.to_string(), span))?;
            blue_seam::marshal::flat_to_sexp(&bytes, &verified)
                .map_err(|e| EvalError::native_fn("seam_take", e.to_string(), span))
        },
    );
}
