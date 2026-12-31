//! V6's first unit — the parity oracle (Track V, docs/RATTLE.md): a
//! fair-run correspondence in miniature. The same function runs through
//! the VM (a `Session` over the real pipeline) and through the LOWERED
//! IR (a test-local mini evaluator over the straight-line subset:
//! Const, builtin Call, Ret), and the two answers must agree as blue
//! text. The day a real backend exists it takes the oracle side; the
//! twin's shape stays.

use blue_lang_ir::lower;
use blue_lang_ir::module::{Callee, Inst, Terminator};
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::session::{Config, Session};
use blue_lang_runtime::uses::{Entry, NoLoader};
use std::collections::BTreeMap;

/// The oracle's value this rung: an integer. Named locally so the test
/// pins no evaluator crate — the IR's own types carry the shapes.
#[derive(Clone, Debug, PartialEq)]
enum V {
    Int(i64),
    Bool(bool),
}

/// The VM's own answer, the way `blue run` answers: canonical text.
fn vm_answer(code: &str) -> String {
    let mut session = Session::new(Config::new(Box::new(NoLoader)));
    session
        .eval(code, None, None)
        .result
        .expect("the VM runs the program")
}

fn checked_of(src: &str) -> blue_lang_runtime::pipeline::Checked {
    let checked = check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program)
        .expect("the program checks");
    assert!(checked.outcome.ok());
    checked
}

fn blocks_of(src: &str, fn_name: &str) -> Vec<blue_lang_ir::module::Block> {
    let mut modules = lower(&checked_of(src)).expect("the program lowers");
    let idx = modules[0]
        .functions
        .iter()
        .rposition(|f| f.name.ends_with(fn_name))
        .unwrap_or_else(|| panic!("{fn_name} lowered"));
    std::mem::take(&mut modules[0].functions[idx].blocks)
}

/// The IR's answer: lower the definition, evaluate the function's
/// straight-line blocks, render as blue text.
fn ir_answer(src: &str, fn_name: &str, args: &[i64]) -> String {
    let blocks = blocks_of(src, fn_name);
    let mut regs: BTreeMap<u32, V> = BTreeMap::new();
    for (i, v) in blocks[0].param_values.iter().enumerate() {
        regs.insert(*v, V::Int(args.get(i).copied().unwrap_or(0)));
    }
    let mut current = 0usize;
    loop {
        match eval_block(&blocks[current], &mut regs) {
            Step::Answered(V::Int(i)) => return i.to_string(),
            Step::Answered(V::Bool(b)) => return b.to_string(),
            Step::Next(next, args) => {
                for (param, arg) in blocks[next].param_values.iter().zip(args) {
                    let v = regs.get(&arg).cloned().unwrap_or(V::Int(0));
                    regs.insert(*param, v);
                }
                current = next;
            }
        }
    }
}

#[derive(Debug)]
enum Step {
    Answered(V),
    Next(usize, Vec<u32>),
}

fn eval_block(block: &blue_lang_ir::module::Block, regs: &mut BTreeMap<u32, V>) -> Step {
    for inst in &block.insts {
        match inst {
            Inst::Const { to, value, .. } => match value {
                blue_lang_ir::module::Const::Int(i) => {
                    regs.insert(*to, V::Int(*i));
                }
                other => panic!("the mini evaluator names its subset: {other:?}"),
            },
            Inst::Call {
                to,
                callee: Callee::Builtin(name),
                args,
                ..
            } => {
                let a = int_at(regs, args[0]);
                let b = args.get(1).map(|id| int_at(regs, *id));
                let answer = match (name.as_str(), b) {
                    ("+", Some(b)) => V::Int(a + b),
                    ("-", Some(b)) => V::Int(a - b),
                    ("*", Some(b)) => V::Int(a * b),
                    (">", Some(b)) => V::Bool(a > b),
                    (other, _) => panic!("the mini evaluator names its builtins: {other}"),
                };
                regs.insert(*to, answer);
            }
            other => panic!("the mini evaluator names its subset: {other:?}"),
        }
    }
    match &block.term {
        Terminator::Ret { value } => Step::Answered(regs[value].clone()),
        Terminator::Jump { to, args } => Step::Next(*to as usize, args.clone()),
        Terminator::Branch {
            cond,
            then,
            otherwise,
            ..
        } => {
            let taken = match regs.get(cond) {
                Some(V::Bool(true)) => then,
                Some(V::Bool(false)) | None => otherwise,
                other => panic!("a branch on a non-boolean: {other:?}"),
            };
            Step::Next(taken.0 as usize, taken.1.clone())
        }
        _ => panic!("the subset names its terminators: a Ret, Jump or Branch"),
    }
}

fn int_at(regs: &BTreeMap<u32, V>, id: u32) -> i64 {
    match regs.get(&id) {
        Some(V::Int(i)) => *i,
        other => panic!("an operand the oracle did not bind: {other:?}"),
    }
}

/// (1) A straight-line run: both sides answer the same text.
#[test]
fn an_addition_agrees_with_the_vm() {
    let def = "def oracle(a, b)\n  a + b\nend\n";
    assert_eq!(
        ir_answer(def, "oracle", &[2, 3]),
        vm_answer(&format!("{def}oracle(2, 3)"))
    );
}

/// (2) The other arithmetic paths agree.
#[test]
fn subtraction_and_product_agree() {
    let def = "def oracle(a, b)\n  a - b\nend\n";
    assert_eq!(
        ir_answer(def, "oracle", &[10, 4]),
        vm_answer(&format!("{def}oracle(10, 4)"))
    );
    let def = "def oracle(a, b)\n  a * b\nend\n";
    assert_eq!(
        ir_answer(def, "oracle", &[6, 7]),
        vm_answer(&format!("{def}oracle(6, 7)"))
    );
}

/// (2b) A branching run: both arms agree with the VM.
#[test]
fn a_branching_run_agrees_with_the_vm() {
    let def = "def oracle(a)\n  if a > 1\n    a + 1\n  else\n    0 - a\n  end\nend\n";
    assert_eq!(
        ir_answer(def, "oracle", &[5]),
        vm_answer(&format!("{def}oracle(5)"))
    );
    assert_eq!(
        ir_answer(def, "oracle", &[0]),
        vm_answer(&format!("{def}oracle(0)"))
    );
}

/// (2c) A name bound again in one branch: the other reads what it held
/// before, and the code after both reads what the taken one left.
#[test]
fn a_name_bound_in_one_branch_is_its_own() {
    let def = "def oracle(a)\n  b = a\n  if a > 1\n    b = 7\n    c = 1\n  else\n    \
               b = b - 1\n    c = 2\n  end\n  b + c\nend\n";
    for a in [5, 0] {
        assert_eq!(
            ir_answer(def, "oracle", &[a]),
            vm_answer(&format!("{def}oracle({a})"))
        );
    }
}

/// (3) A tampered IR fails the oracle: an op the honest path never ran
/// changes the answer, so the correspondence would have caught it.
#[test]
fn a_tampered_path_is_a_different_answer() {
    let def = "def oracle(a)\n  a\nend\n";
    let mut blocks = blocks_of(def, "oracle");
    let mut regs: BTreeMap<u32, V> = BTreeMap::new();
    for (i, v) in blocks[0].param_values.iter().enumerate() {
        regs.insert(*v, V::Int(i as i64 + 4));
    }
    let honest = eval_block(&blocks[0], &mut regs.clone());
    let param = blocks[0].param_values[0];
    blocks[0].insts.push(Inst::Call {
        to: 900,
        callee: Callee::Builtin("+".to_string()),
        args: vec![param, param],
        ty: blue_lang_check::Ty::Dyn,
    });
    blocks[0].term = Terminator::Ret { value: 900 };
    let tampered = eval_block(&blocks[0], &mut regs);
    assert_ne!(format!("{tampered:?}"), format!("{honest:?}"));
}
