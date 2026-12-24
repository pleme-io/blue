//! `blue-lang-codegen` — the compiled backend (Track A, A4; `docs/
//! BACKENDS-PLAN.md`, `docs/RATTLE.md`).
//!
//! The IR's arithmetic-and-branch subset lowered to NATIVE code through
//! Cranelift and JIT-called, parity-checked against the VM in the
//! tests — the backend the `IsCompiledFrom` theorem is stated over,
//! growing rung by rung. The subset is named and refused loudly beyond
//! it (every construct this pass does not model is a typed `Refusal`,
//! never a silent approximation — the IR's own law).
//!
//! This rung: every block, `Const`, builtin `+ - * >`, `Jump`,
//! `Branch` on a comparison, `Ret`. Values are i64.
//!
//! **The symbol layer is LISP** (operator, 2026-12-19): `plan.b` beside
//! this crate is the codegen's symbol authority — the op tables, field
//! indices, nil word and record tag are decided THERE, in tatara-lisp
//! where symbols and metaprogramming belong. This Rust file becomes a
//! pure EMITTER of plan rows; the embed reuses the existing
//! `blue-lang-host` seam (the keijo/unjou pattern — an embedded blue
//! program driving a Rust tool), never a bespoke interpreter.

pub mod baseline;
pub mod llvm;
pub mod plan;
pub mod zone;

use blue_lang_ir::module::{Callee, Inst, Terminator};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types;
use cranelift_codegen::ir::InstBuilder;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::FunctionBuilder;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module};
use std::collections::BTreeMap;

/// Why a program is not compiled this rung: the pass names the construct
/// it does not model, never guesses.
#[derive(Debug)]
pub struct Refusal(pub String);

type Regs = BTreeMap<u32, cranelift_codegen::ir::Value>;

/// The tagged representation's first brick: nil IS a reserved i64
/// word. No integer may name it — a literal that close is refused,
/// not silently reinterpreted (the tagged rung's law).
const NIL_WORD: i64 = i64::MIN;

/// The record tag: a register holding `arena_address | TAG_RECORD` is a
/// record pointer. Words are 8-aligned so the low three bits never
/// collide with an int's zeros or nil's word.
const TAG_RECORD: u64 = 0b001;

/// The bump arena's size this rung. The overflow check TRAPS: a bump
/// that would pass the arena's end refuses by trap before any store —
/// the typed OOM word closing the ceiling this doc once named open.
const ARENA_BYTES: i64 = 1024 * 1024;

/// The trap code for heap exhaustion — a user-code fault, not UB.
const TRAP_HEAP_EXHAUSTED: cranelift_codegen::ir::TrapCode =
    cranelift_codegen::ir::TrapCode::HEAP_OUT_OF_BOUNDS;

/// Record layouts a compilation has made: result value id → field
/// names in declared order (FieldGet's compile-time index).
type Layouts = BTreeMap<u32, Vec<String>>;

/// JIT one lowered function and call it with `args`. Answers its i64
/// value, computed by native code.
pub fn jit_call(
    modules: &[blue_lang_ir::Module],
    fn_suffix: &str,
    args: &[i64],
) -> Result<i64, Refusal> {
    let function = find_function(modules, fn_suffix)?;
    if function.blocks.is_empty() {
        return Err(Refusal(format!("{fn_suffix} has no blocks")));
    }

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
    // The tagged world's heap: a module-owned bump arena and its
    // cursor (both zero-initialized writable data).
    let arena = module
        .declare_anonymous_data(true, false)
        .map_err(|e| Refusal(e.to_string()))?;
    let cursor = module
        .declare_anonymous_data(true, false)
        .map_err(|e| Refusal(e.to_string()))?;
    {
        let mut arena_desc = cranelift_module::DataDescription::new();
        arena_desc.define_zeroinit(ARENA_BYTES as usize);
        module
            .define_data(arena, &arena_desc)
            .map_err(|e| Refusal(e.to_string()))?;
        let mut cursor_desc = cranelift_module::DataDescription::new();
        cursor_desc.define_zeroinit(8);
        module
            .define_data(cursor, &cursor_desc)
            .map_err(|e| Refusal(e.to_string()))?;
    }
    let mut sig = module.make_signature();
    for _ in function.blocks[0].param_values.iter() {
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
        let heap_gv = module.declare_data_in_func(arena, &mut ctx.func);
        let cursor_gv = module.declare_data_in_func(cursor, &mut ctx.func);
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut builder_ctx);
        let mut layouts: Layouts = BTreeMap::new();
        let mut plan = LispPlan::new()?;

        // One cranelift block per IR block, created up front so branches
        // can name their targets; each non-entry block carries its IR
        // params as block params, filled by the jump/brif that enters.
        let mut blocks: Vec<cranelift_codegen::ir::Block> = Vec::new();
        for (bi, block) in function.blocks.iter().enumerate() {
            let b = fb.create_block();
            if bi == 0 {
                fb.append_block_params_for_function_params(b);
            } else {
                for _ in block.param_values.iter() {
                    fb.append_block_param(b, types::I64);
                }
            }
            blocks.push(b);
        }
        fb.switch_to_block(blocks[0]);
        fb.seal_block(blocks[0]);
        // The heap's addresses, loaded once in the entry block (a
        // current block exists here — instructions demand one).
        let heap_base = fb.ins().global_value(types::I64, heap_gv);
        let cursor_addr = fb.ins().global_value(types::I64, cursor_gv);
        let mut regs: Regs = BTreeMap::new();
        for (i, v) in fb.block_params(blocks[0]).iter().enumerate() {
            regs.insert(function.blocks[0].param_values[i], *v);
        }

        for (bi, block) in function.blocks.iter().enumerate() {
            if bi > 0 {
                fb.switch_to_block(blocks[bi]);
                for (i, value) in block.param_values.iter().enumerate() {
                    regs.insert(*value, fb.block_params(blocks[bi])[i]);
                }
            }
            for inst in &block.insts {
                lower_inst(
                    &mut fb,
                    &mut regs,
                    &mut layouts,
                    &mut plan,
                    heap_base,
                    cursor_addr,
                    inst,
                )?;
            }
            match &block.term {
                Terminator::Ret { value } => {
                    let v = regs[value];
                    fb.ins().return_(&[v]);
                }
                Terminator::Jump { to, args } => {
                    let target = block_of(*to, &blocks)?;
                    let vals = args_of(&regs, args);
                    fb.ins().jump(target, &vals);
                }
                Terminator::Branch {
                    cond,
                    then,
                    otherwise,
                    ..
                } => {
                    let flag = fb.ins().icmp_imm(IntCC::NotEqual, regs[cond], 0);
                    let then_b = block_of(then.0, &blocks)?;
                    let else_b = block_of(otherwise.0, &blocks)?;
                    let then_vals = args_of(&regs, &then.1);
                    let else_vals = args_of(&regs, &otherwise.1);
                    fb.ins().brif(flag, then_b, &then_vals, else_b, &else_vals);
                }
                other => {
                    return Err(Refusal(format!(
                        "the terminator {other:?} is not modeled this rung"
                    )))
                }
            }
        }
        fb.seal_all_blocks();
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

fn lower_inst(
    fb: &mut FunctionBuilder,
    regs: &mut Regs,
    layouts: &mut Layouts,
    plan: &mut LispPlan,
    heap_base: cranelift_codegen::ir::Value,
    cursor_addr: cranelift_codegen::ir::Value,
    inst: &Inst,
) -> Result<(), Refusal> {
    match inst {
        Inst::MakeRecord { to, fields, .. } => {
            let n = fields.len() as i64;
            let cur = fb.ins().load(
                types::I64,
                cranelift_codegen::ir::MemFlags::trusted(),
                cursor_addr,
                0,
            );
            // The typed OOM word (the ceiling the heap's doc named):
            // a bump past ARENA_BYTES refuses by trap, not corruption.
            // The cursor holds an absolute address; the arena base is
            // the heap global. Check: next - cur is 8*n and
            // cur - heap_base < ARENA_BYTES - 8*n... rung-honest floor:
            // compare cur against the heap base plus the limit.
            let cap = fb.ins().iconst(types::I64, ARENA_BYTES - 8 * (n + 1));
            let limit = fb.ins().iadd(heap_base, cap);
            let ok = fb.ins().icmp(IntCC::UnsignedLessThanOrEqual, cur, limit);
            fb.ins().trapz(ok, crate::TRAP_HEAP_EXHAUSTED);
            for (i, (_, v)) in fields.iter().enumerate() {
                let off = fb.ins().iconst(types::I64, 8 * i as i64);
                let slot = fb.ins().iadd(cur, off);
                fb.ins()
                    .store(cranelift_codegen::ir::MemFlags::trusted(), regs[v], slot, 0);
            }
            let size = fb.ins().iconst(types::I64, 8 * n);
            let next = fb.ins().iadd(cur, size);
            fb.ins().store(
                cranelift_codegen::ir::MemFlags::trusted(),
                next,
                cursor_addr,
                0,
            );
            let tag = fb.ins().iconst(types::I64, TAG_RECORD as i64);
            let tagged = fb.ins().bor(cur, tag);
            regs.insert(*to, tagged);
            layouts.insert(*to, fields.iter().map(|(n, _)| n.clone()).collect());
        }
        Inst::FieldGet { to, of, field, .. } if field != "nil?" => {
            let names = layouts.get(of).ok_or_else(|| {
                Refusal(format!(
                    "field {field} of a value whose record layout is unknown this rung"
                ))
            })?;
            // The plan decides the index (plan.b, embedded): the
            // emitter asks, lisp resolves, Rust loads at 8*idx.
            let idx = plan.field_index(field, names)?;
            let mask = fb.ins().iconst(types::I64, !(TAG_RECORD as i64));
            let ptr = fb.ins().band(regs[of], mask);
            let off = fb.ins().iconst(types::I64, 8 * idx as i64);
            let slot = fb.ins().iadd(ptr, off);
            let v = fb.ins().load(
                types::I64,
                cranelift_codegen::ir::MemFlags::trusted(),
                slot,
                0,
            );
            regs.insert(*to, v);
        }
        Inst::Const {
            to,
            value: blue_lang_ir::module::Const::Int(i),
            ..
        } => {
            if *i == NIL_WORD {
                return Err(Refusal(
                    "the nil word is reserved; this literal cannot name it".to_string(),
                ));
            }
            let c = fb.ins().iconst(types::I64, *i);
            regs.insert(*to, c);
        }
        Inst::Const {
            to,
            value: blue_lang_ir::module::Const::Nil,
            ..
        } => {
            let c = fb.ins().iconst(types::I64, NIL_WORD);
            regs.insert(*to, c);
        }
        Inst::FieldGet { to, of, field, .. } if field == "nil?" => {
            // R27: `.nil?` reads as a field-style form; on the tagged
            // rung it is THE nil test — the receiver against the word,
            // widened: every register holds one i64.
            let f = fb.ins().icmp_imm(IntCC::Equal, regs[of], NIL_WORD);
            let v = fb.ins().uextend(types::I64, f);
            regs.insert(*to, v);
        }
        Inst::Call {
            to,
            callee: Callee::Builtin(name),
            args: call_args,
            ..
        } => {
            let a = regs[&call_args[0]];
            let b = regs[&call_args[1]];
            // Every register holds one i64: comparison flags widen to
            // 0/-1 words the moment they are made.
            let gt = fb.ins().icmp(IntCC::SignedGreaterThan, a, b);
            let gt = fb.ins().uextend(types::I64, gt);
            let lt = fb.ins().icmp(IntCC::SignedLessThan, a, b);
            let lt = fb.ins().uextend(types::I64, lt);
            let ge = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, a, b);
            let ge = fb.ins().uextend(types::I64, ge);
            let le = fb.ins().icmp(IntCC::SignedLessThanOrEqual, a, b);
            let le = fb.ins().uextend(types::I64, le);
            let eq = fb.ins().icmp(IntCC::Equal, a, b);
            let eq = fb.ins().uextend(types::I64, eq);
            let v = match name.as_str() {
                "+" => fb.ins().iadd(a, b),
                "-" => fb.ins().isub(a, b),
                "*" => fb.ins().imul(a, b),
                ">" => gt,
                "<" => lt,
                ">=" => ge,
                "<=" => le,
                "==" => eq,
                "nil?" => {
                    let f = fb
                        .ins()
                        .icmp_imm(IntCC::Equal, regs[&call_args[0]], NIL_WORD);
                    fb.ins().uextend(types::I64, f)
                }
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
    Ok(())
}

fn block_of(
    id: u32,
    blocks: &[cranelift_codegen::ir::Block],
) -> Result<cranelift_codegen::ir::Block, Refusal> {
    blocks
        .get(id as usize)
        .copied()
        .ok_or_else(|| Refusal(format!("block {id} is out of range")))
}

/// The branch/jump's carried arg values, read from `regs` — they ride
/// the terminator as the target block's params.
fn args_of(regs: &Regs, args: &[u32]) -> Vec<cranelift_codegen::ir::BlockArg> {
    args.iter()
        .map(|a| cranelift_codegen::ir::BlockArg::Value(regs[a]))
        .collect()
}

/// The plan's voice in the emitter: ONE session per compilation with
/// plan.b loaded — the symbol authority, embedded. The plan answers
/// canonical text; the emitter parses what lisp decided.
struct LispPlan {
    session: blue_lang_runtime::session::Session,
}

impl LispPlan {
    fn new() -> Result<Self, Refusal> {
        use blue_lang_runtime::session::{Config, Session};
        // The plan uses bidamas (kyohi): it runs with the compiled-in
        // distribution's load path, as any blue program does.
        let loader = blue_lang_pkg::load_path::LoadPath::for_dir(std::path::Path::new(env!(
            "CARGO_MANIFEST_DIR"
        )));
        let mut session = Session::new(Config::new(Box::new(loader)));
        let src = include_str!("../plan.b");
        session
            .eval(src, None, None)
            .result
            .map_err(|e| Refusal(format!("the plan did not load: {e:?}")))?;
        Ok(Self { session })
    }

    /// The op keyword a builtin name lowers to — LISP's table answers;
    /// nil means lisp refused the word (its message rides the refusal).
    fn op_keyword(&mut self, name: &str) -> Result<String, Refusal> {
        let code = format!("write_stdout(to_s(get(binops(), {name:?})))");
        let row = self.ask(&code)?;
        if row == "nil" {
            let code = format!("write_stdout(to_s(get(cmpops(), {name:?})))");
            let row = self.ask(&code)?;
            if row == "nil" {
                let code = format!("write_stdout(to_s(get(logicals(), {name:?})))");
                let row = self.ask(&code)?;
                if row == "nil" {
                    return Err(Refusal(format!(
                        "the plan refused the word {name}: it is not in the codegen's symbol table"
                    )));
                }
                Ok(row)
            } else {
                Ok(row)
            }
        } else {
            Ok(row)
        }
    }

    /// The field index the plan resolves for one record order.
    fn field_index(&mut self, field: &str, order: &[String]) -> Result<usize, Refusal> {
        let list = order
            .iter()
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        let code = format!("write_stdout(to_s(plan_field({field:?}, [{list}])[1]))");
        self.ask(&code)?
            .trim()
            .parse::<usize>()
            .map_err(|e| Refusal(format!("the plan's index was not a number: {e}")))
    }

    fn ask(&mut self, code: &str) -> Result<String, Refusal> {
        self.session
            .eval(code, None, None)
            .result
            .map_err(|e| Refusal(format!("the plan did not answer: {e:?}")))
    }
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
