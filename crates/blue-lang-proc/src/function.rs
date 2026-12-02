use std::sync::Arc;

use tatara_lisp_eval::vm::run::CompiledClosure;
use tatara_lisp_eval::Value;

#[must_use]
pub fn is(v: &Value) -> bool {
    match v {
        Value::Closure(_) | Value::NativeFn(_) => true,
        Value::Foreign(any) => any.is::<CompiledClosure>(),
        _ => false,
    }
}

#[must_use]
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Closure(x), Value::Closure(y)) => Arc::ptr_eq(x, y),
        (Value::NativeFn(x), Value::NativeFn(y)) => x.name == y.name,
        (Value::Foreign(x), Value::Foreign(y)) => is(a) && Arc::ptr_eq(x, y),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vm_value(src: &str) -> Value {
        let forms = tatara_lisp::read_spanned(src).expect("reads");
        let mut interp = tatara_lisp_eval::Interpreter::<()>::new();
        tatara_lisp_eval::install_full_stdlib_with(&mut interp, &mut ());
        interp.eval_program_vm(&forms, &mut ()).expect("runs")
    }

    #[test]
    fn a_vm_closure_is_a_function_and_is_itself_and_no_other() {
        let pair = vm_value("(define f (lambda (x) x)) (define g (lambda (x) x)) (list f f g)");
        let Value::List(items) = pair else {
            panic!("a list")
        };
        let items: Vec<Value> = items.iter().cloned().collect();
        assert!(matches!(&items[0], Value::Foreign(_)));
        assert!(is(&items[0]));
        assert!(same(&items[0], &items[1]));
        assert!(!same(&items[0], &items[2]));
        assert!(!is(&Value::Int(1)));
        assert!(!same(&Value::Int(1), &Value::Int(1)));
    }
}
