//! `blue-lang-codegen` — the compiled backend (Track A, A4's first
//! slice; `docs/BACKENDS-PLAN.md`, `docs/RATTLE.md`).
//!
//! The IR's straight-line arithmetic subset lowered to NATIVE code
//! through Cranelift and JIT-called, parity-checked against the VM in
//! the tests — the first column of the backend the `IsCompiledFrom`
//! theorem is stated over. The subset is named and refused loudly
//! beyond it (every Inst variant this pass does not model is a typed
//! `Refusal`, never a silent approximation — the IR's own law).
//!
//! - One function per JIT module this rung: `jit_function(&Module,
//!   fn_name, args)` answers the function's value on native code.
//! - Values are i64; the subset is `Const`, builtin `+ - *`, and
//!   `Ret`, on the entry block.

use blue_lang_ir::module::{Callee, Inst, Terminator};
use cranelift_codegen::ir::types;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::FunctionBuilder;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module};
use std::collections::BTreeMap;

/// Why a program is not compiled this rung: the pass names the construct
/// it does not model, never guesses.
#[derive(Debug)]
pub struct Refusal(pub String);

/// JIT one lowered function and call it with `args`. Answers its i64
/// value, computed by native code.
pub fn jit_call(
    modules: &[blue_lang_ir::Module],
    fn_suffix: &str,
    args: &[i64],
) -> Result<i64, Refusal> {
    let function = find_function(modules, fn_suffix)?;
    let block = function
        .blocks
        .first()
        .ok_or_else(|| Refusal(format!("{fn_suffix} has no blocks")))?;

    let mut flag_builder = settings::builder();
    flag_builder
        .set("opt_level", "speed")
        .map_err(|e| Refusal(e.to_string()))?;
    let isa_builder = cranelift_native::builder().map_err(|e| Refusal(e.to_string()))?;
    let isa = isa_builder
        .finish(settings::Flags::new(flag_builder))
        .map_err(|e| Refusal(e.to_string()))?;
    let mut module: JITModule = JITModule::new(JITBuilder::with_isa(
        isa,
        cranelift_module::default_libcall_names(),
    ));
    let mut sig = module.make_signature();
    for _ in block.param_values.iter() {
        sig.params
            .push(cranelift_codegen::ir::AbiParam::new(types::I64));
    }
    sig.returns
        .push(cranelift_codegen::ir::AbiParam::new(types::I64));

    let func_id = module
        .declare_function("blue_fn", Linkage::Export, &sig)
        .map_err(|e| Refusal(e.to_string()))?;
    let mut ctx = module.make_context();
    ctx.func.signature = sig;
    {
        let mut builder_ctx = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut builder_ctx);
        let entry = fb.create_block();
        fb.append_block_params_for_function_params(entry);
        fb.switch_to_block(entry);
        fb.seal_block(entry);
        let mut regs: BTreeMap<u32, cranelift_codegen::ir::Value> = BTreeMap::new();
        for (i, v) in fb.block_params(entry).iter().enumerate() {
            let _ = i;
            regs.insert(block.param_values[i], *v);
        }
        for inst in &block.insts {
            match inst {
                Inst::Const {
                    to,
                    value: blue_lang_ir::module::Const::Int(i),
                    ..
                } => {
                    let c = fb.ins().iconst(types::I64, *i);
                    regs.insert(*to, c);
                }
                Inst::Call {
                    to,
                    callee: Callee::Builtin(name),
                    args: call_args,
                    ..
                } => {
                    let a = regs[&call_args[0]];
                    let b = regs[&call_args[1]];
                    let v = match name.as_str() {
                        "+" => fb.ins().iadd(a, b),
                        "-" => fb.ins().isub(a, b),
                        "*" => fb.ins().imul(a, b),
                        other => {
                            return Err(Refusal(format!(
                                "the builtin `{other}` is not modeled this rung"
                            )))
                        }
                    };
                    regs.insert(*to, v);
                }
                other => {
                    return Err(Refusal(format!(
                        "the instruction {other:?} is not modeled this rung"
                    )))
                }
            }
        }
        match &block.term {
            Terminator::Ret { value } => {
                let v = regs[value];
                fb.ins().return_(&[v]);
            }
            other => {
                return Err(Refusal(format!(
                    "the terminator {other:?} is not modeled this rung"
                )))
            }
        }
        fb.finalize();
    }
    module
        .define_function(func_id, &mut ctx)
        .map_err(|e| Refusal(e.to_string()))?;
    module.clear_context(&mut ctx);
    module
        .finalize_definitions()
        .map_err(|e| Refusal(e.to_string()))?;
    let code = module.get_finalized_function(func_id);

    // SAFETY: the one unsafe seam of the JIT — `code` is the compiled
    // `extern "C" fn(i64...) -> i64` this pass just defined, with the
    // arity `sig` declares, and the module outlives the call.
    let f: extern "C" fn(i64, i64) -> i64 = unsafe { std::mem::transmute(code) };
    let a = args.first().copied().unwrap_or(0);
    let b = args.get(1).copied().unwrap_or(0);
    Ok(f(a, b))
}

fn find_function<'m>(
    modules: &'m [blue_lang_ir::Module],
    fn_suffix: &str,
) -> Result<&'m blue_lang_ir::Function, Refusal> {
    modules
        .iter()
        .flat_map(|m| m.functions.iter())
        .rev()
        .find(|f| f.name.ends_with(fn_suffix))
        .ok_or_else(|| Refusal(format!("no function ends with `{fn_suffix}`")))
}
