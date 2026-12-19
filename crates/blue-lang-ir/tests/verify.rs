//! The verifier's contract (Track V, V3): a real lowering verifies
//! clean, a broken one is refused by name — the kernel checks the
//! generator's output, never trusts it.

use blue_lang_check::Ty;
use blue_lang_ir::module::{Block, Callee, Inst, Terminator};
use blue_lang_ir::{lower, verify, Module};
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::{Entry, Loader};

struct Fixed(Vec<(&'static str, &'static str)>);

impl Loader for Fixed {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, src)| vec![(format!("{n}.b"), (*src).to_string())])
            .ok_or_else(|| format!("no package named `{name}`"))
    }
}

fn modules_of(src: &str) -> Vec<Module> {
    let checked = check_entry(
        Entry::anonymous(src),
        &blue_lang_runtime::uses::NoLoader,
        None,
        Checking::Program,
    )
    .expect("the program checks");
    assert!(checked.outcome.ok());
    lower(&checked).expect("the program lowers")
}

#[test]
fn a_real_lowering_verifies_clean() {
    for src in [
        "def f(a, b)\n  a + b\nend\n",
        "def g(r)\n  r.x\nend\n",
        "def h(n)\n  if n > 1\n    n\n  else\n    0 - n\n  end\nend\n",
    ] {
        verify(&modules_of(src)).expect("a real lowering holds its invariants");
    }
}

#[test]
fn an_undefined_operand_is_refused_by_name() {
    let mut modules = modules_of("def f(a)\n  a\nend\n");
    let module = &mut modules[0];
    let function = module
        .functions
        .iter_mut()
        .find(|f| f.name.ends_with("f"))
        .expect("the function lowered");
    let block = &mut function.blocks[0];
    block.insts.push(Inst::Call {
        to: 900,
        callee: Callee::Builtin("+".to_string()),
        args: vec![999],
        ty: Ty::Dyn,
    });
    block.term = Terminator::Ret { value: 900 };
    let errs = verify(&modules).expect_err("an undefined use is a violation");
    assert!(
        errs.iter().any(|v| v.what.contains("v999")),
        "the violation names the value: {errs:?}"
    );
}

#[test]
fn a_double_definition_is_refused() {
    let block = Block {
        params: Vec::new(),
        param_values: vec![1],
        insts: vec![
            Inst::Call {
                to: 2,
                callee: Callee::Builtin("+".to_string()),
                args: vec![1, 1],
                ty: Ty::Dyn,
            },
            Inst::Call {
                to: 2,
                callee: Callee::Builtin("+".to_string()),
                args: vec![1, 1],
                ty: Ty::Dyn,
            },
        ],
        term: Terminator::Ret { value: 2 },
    };
    let mut modules = modules_of("def f(a)\n  a\nend\n");
    let mut function = std::mem::take(&mut modules[0].functions);
    function[0].blocks = vec![block];
    modules[0].functions = function;
    let errs = verify(&modules).expect_err("a double definition is a violation");
    assert!(
        errs.iter().any(|v| v.what.contains("twice")),
        "the violation names the double definition: {errs:?}"
    );
}
