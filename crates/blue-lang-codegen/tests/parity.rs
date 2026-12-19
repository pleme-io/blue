//! A4's first slice, proven: the same function through the VM and
//! through NATIVE code — the parity oracle's third column. The answer
//! must agree as blue text.

use blue_lang_codegen::jit_call;
use blue_lang_ir::lower;
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::session::{Config, Session};
use blue_lang_runtime::uses::{Entry, NoLoader};

fn vm_answer(code: &str) -> String {
    let mut session = Session::new(Config::new(Box::new(NoLoader)));
    session
        .eval(code, None, None)
        .result
        .expect("the VM runs the program")
}

fn modules_of(src: &str) -> Vec<blue_lang_ir::Module> {
    let checked = check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program)
        .expect("the program checks");
    assert!(checked.outcome.ok());
    lower(&checked).expect("the program lowers")
}

#[test]
fn an_addition_compiles_and_agrees_with_the_vm() {
    let def = "def oracle(a, b)\n  a + b\nend\n";
    let native = jit_call(&modules_of(def), "oracle", &[2, 3]).expect("it compiles");
    assert_eq!(native.to_string(), vm_answer(&format!("{def}oracle(2, 3)")));
}

#[test]
fn subtraction_and_product_agree() {
    let def = "def oracle(a, b)\n  a - b\nend\n";
    let native = jit_call(&modules_of(def), "oracle", &[10, 4]).expect("it compiles");
    assert_eq!(
        native.to_string(),
        vm_answer(&format!("{def}oracle(10, 4)"))
    );
    let def = "def oracle(a, b)\n  a * b\nend\n";
    let native = jit_call(&modules_of(def), "oracle", &[6, 7]).expect("it compiles");
    assert_eq!(native.to_string(), vm_answer(&format!("{def}oracle(6, 7)")));
}

#[test]
fn a_program_of_native_answers_agrees_without_calling_the_vm() {
    // A composition only the compiled path runs: the VM line proves the
    // same program's answer, then the native line computes it cold.
    let def = "def oracle(a, b)\n  (a + b) * 2\nend\n";
    let native = jit_call(&modules_of(def), "oracle", &[3, 4]).expect("it compiles");
    assert_eq!(native, 14);
    assert_eq!(native.to_string(), vm_answer(&format!("{def}oracle(3, 4)")));
}

#[test]
fn a_branching_program_compiles_and_agrees() {
    let def = "def oracle(a)\n  if a > 1\n    a + 1\n  else\n    0 - a\n  end\nend\n";
    let then_native = jit_call(&modules_of(def), "oracle", &[5]).expect("it compiles");
    assert_eq!(
        then_native.to_string(),
        vm_answer(&format!("{def}oracle(5)"))
    );
    let else_native = jit_call(&modules_of(def), "oracle", &[0]).expect("it compiles");
    assert_eq!(
        else_native.to_string(),
        vm_answer(&format!("{def}oracle(0)"))
    );
}

#[test]
fn comparisons_compile_and_agree() {
    let def = "def oracle(a, b)\n  if a < b\n    1\n  else\n    0\n  end\nend\n";
    let less = jit_call(&modules_of(def), "oracle", &[3, 9]).expect("it compiles");
    assert_eq!(less.to_string(), vm_answer(&format!("{def}oracle(3, 9)")));
    let not_less = jit_call(&modules_of(def), "oracle", &[9, 3]).expect("it compiles");
    assert_eq!(
        not_less.to_string(),
        vm_answer(&format!("{def}oracle(9, 3)"))
    );
}

#[test]
fn an_unmodeled_construct_is_refused_by_name() {
    let def = "def oracle(r)\n  r.x\nend\n";
    let err = jit_call(&modules_of(def), "oracle", &[]).expect_err("field reads refuse");
    assert!(
        err.0.contains("not modeled"),
        "the refusal names it: {err:?}"
    );
}
