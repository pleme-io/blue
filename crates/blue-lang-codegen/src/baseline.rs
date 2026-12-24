use std::any::Any;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use blue_lang_ir::module::{Callee, Const, Function, Inst, Module, SeamKind, Terminator, ValueId};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, AbiParam, InstBuilder, MemFlags, Signature, StackSlotData, StackSlotKind,
};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module as _};
use tatara_lisp::Span;
use tatara_lisp_eval::observe::Reentry;
use tatara_lisp_eval::{EvalError, Value};

use crate::Refusal;

pub const DEPTH_LIMIT: usize = 128;

const RAISED: i64 = -1;
const UNSET: i64 = -2;

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

#[derive(Debug)]
pub enum Outcome {
    Ran(Result<Value, EvalError>),
    Declined(Decline),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decline {
    Refused(String),
    Arity { expected: usize, got: usize },
    Unbound(String),
    Depth,
}

impl std::fmt::Display for Decline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Decline::Refused(why) => write!(f, "refused: {why}"),
            Decline::Arity { expected, got } => write!(f, "{got} arguments for arity {expected}"),
            Decline::Unbound(name) => write!(f, "`{name}` is not in scope"),
            Decline::Depth => write!(f, "past the native depth of {DEPTH_LIMIT}"),
        }
    }
}

#[derive(Clone, Debug)]
enum Target {
    Word(usize),
    First,
}

#[derive(Clone, Debug)]
struct Site {
    target: Target,
    at: Span,
}

struct Unit {
    entry: usize,
    arity: usize,
    words: Vec<String>,
    consts: Vec<Const>,
    sites: Vec<Site>,
}

pub struct Baseline {
    modules: Vec<Module>,
    members: BTreeSet<String>,
    units: Mutex<HashMap<String, Result<Arc<Unit>, String>>>,
}

impl Baseline {
    #[must_use]
    pub fn new(modules: Vec<Module>) -> Self {
        let members = modules
            .iter()
            .flat_map(|m| m.functions.iter())
            .filter(|f| f.captures.is_empty())
            .filter(|f| !f.name.starts_with("%lambda") && f.name != "%toplevel")
            .map(|f| f.name.clone())
            .collect();
        Self {
            modules,
            members,
            units: Mutex::new(HashMap::new()),
        }
    }

    #[must_use]
    pub fn members(&self) -> &BTreeSet<String> {
        &self.members
    }

    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<&str> {
        let suffix = format!("/{name}");
        self.members
            .iter()
            .find(|m| m.as_str() == name)
            .or_else(|| self.members.iter().find(|m| m.ends_with(&suffix)))
            .map(String::as_str)
    }

    pub fn refusal(&self, function: &str) -> Option<String> {
        self.unit(function).err()
    }

    fn unit(&self, function: &str) -> Result<Arc<Unit>, String> {
        let Ok(mut units) = self.units.lock() else {
            return Err("the unit cache is poisoned".into());
        };
        units
            .entry(function.to_string())
            .or_insert_with(|| {
                compile(&self.modules, function)
                    .map(Arc::new)
                    .map_err(|r| r.0)
            })
            .clone()
    }

    pub fn call(&self, function: &str, args: &[Value], reentry: &mut dyn Reentry) -> Outcome {
        if !self.members.contains(function) {
            return Outcome::Declined(Decline::Refused(format!(
                "{function} is not a named function of the program"
            )));
        }
        let unit = match self.unit(function) {
            Ok(unit) => unit,
            Err(why) => return Outcome::Declined(Decline::Refused(why)),
        };
        if args.len() != unit.arity {
            return Outcome::Declined(Decline::Arity {
                expected: unit.arity,
                got: args.len(),
            });
        }
        let mut words = Vec::with_capacity(unit.words.len());
        for name in &unit.words {
            match reentry.lookup(name) {
                Some(v) => words.push(v),
                None => return Outcome::Declined(Decline::Unbound(name.clone())),
            }
        }
        if DEPTH.with(Cell::get) >= DEPTH_LIMIT {
            return Outcome::Declined(Decline::Depth);
        }
        let reentry: *mut (dyn Reentry + '_) = reentry;
        let reentry: *mut (dyn Reentry + 'static) = unsafe { std::mem::transmute(reentry) };
        let mut frame = Frame {
            values: args.to_vec(),
            words,
            unit: Arc::as_ptr(&unit),
            reentry,
            error: None,
            panic: None,
        };
        let argv: Vec<i64> = (0..args.len() as i64).collect();
        DEPTH.with(|d| d.set(d.get() + 1));
        let out = unsafe {
            let f: extern "C" fn(*mut Frame, *const i64) -> i64 = std::mem::transmute(unit.entry);
            f(&mut frame, argv.as_ptr())
        };
        DEPTH.with(|d| d.set(d.get() - 1));
        if let Some(payload) = frame.panic.take() {
            resume_unwind(payload);
        }
        if out == RAISED {
            return Outcome::Ran(Err(frame.error.take().unwrap_or_else(|| {
                resume_unwind(Box::new("the baseline raised with no error recorded"))
            })));
        }
        Outcome::Ran(Ok(frame.value(out).clone()))
    }
}

struct Frame {
    values: Vec<Value>,
    words: Vec<Value>,
    unit: *const Unit,
    reentry: *mut (dyn Reentry + 'static),
    error: Option<EvalError>,
    panic: Option<Box<dyn Any + Send>>,
}

impl Frame {
    fn value(&self, h: i64) -> &Value {
        usize::try_from(h)
            .ok()
            .and_then(|i| self.values.get(i))
            .unwrap_or_else(|| panic!("the baseline read handle {h}, which no value holds"))
    }

    fn push(&mut self, v: Value) -> i64 {
        self.values.push(v);
        (self.values.len() - 1) as i64
    }

    fn guard(&mut self, body: impl FnOnce(&mut Self) -> i64) -> i64 {
        if self.panic.is_some() {
            return RAISED;
        }
        match catch_unwind(AssertUnwindSafe(|| body(self))) {
            Ok(h) => h,
            Err(payload) => {
                self.panic = Some(payload);
                RAISED
            }
        }
    }
}

fn value_of(c: &Const) -> Value {
    match c {
        Const::Int(i) => Value::Int(*i),
        Const::Float(x) => Value::Float(*x),
        Const::Str(s) => Value::Str(Arc::from(s.as_str())),
        Const::Bool(b) => Value::Bool(*b),
        Const::Sym(s) => Value::symbol(s.as_str()),
        Const::Keyword(k) => Value::keyword(k.as_str()),
        Const::Nil => Value::Nil,
        Const::Quoted(_) => unreachable!("a quoted constant is refused at compile time"),
    }
}

extern "C" fn host_const(frame: *mut Frame, k: i64) -> i64 {
    let frame = unsafe { &mut *frame };
    frame.guard(|f| {
        let unit = unsafe { &*f.unit };
        let v = value_of(&unit.consts[k as usize]);
        f.push(v)
    })
}

extern "C" fn host_truthy(frame: *mut Frame, h: i64) -> i64 {
    let frame = unsafe { &mut *frame };
    frame.guard(|f| i64::from(f.value(h).is_truthy()))
}

extern "C" fn host_apply(frame: *mut Frame, site: i64, argv: *const i64, argc: i64) -> i64 {
    let frame = unsafe { &mut *frame };
    frame.guard(|f| {
        let unit = unsafe { &*f.unit };
        let site = &unit.sites[site as usize];
        let handles = unsafe { std::slice::from_raw_parts(argv, argc as usize) };
        let (callee, rest) = match site.target {
            Target::Word(w) => (f.words[w].clone(), handles),
            Target::First => (f.value(handles[0]).clone(), &handles[1..]),
        };
        let args: Vec<Value> = rest.iter().map(|h| f.value(*h).clone()).collect();
        let reentry = unsafe { &mut *f.reentry };
        match reentry.apply(&callee, args, site.at) {
            Ok(v) => f.push(v),
            Err(e) => {
                f.error = Some(e);
                RAISED
            }
        }
    })
}

#[derive(Default)]
struct Tables {
    words: Vec<String>,
    word_at: BTreeMap<String, usize>,
    consts: Vec<Const>,
    sites: Vec<Site>,
}

impl Tables {
    fn word(&mut self, name: &str) -> usize {
        if let Some(i) = self.word_at.get(name) {
            return *i;
        }
        self.words.push(name.to_string());
        self.word_at.insert(name.to_string(), self.words.len() - 1);
        self.words.len() - 1
    }

    fn constant(&mut self, c: Const) -> i64 {
        self.consts.push(c);
        (self.consts.len() - 1) as i64
    }

    fn site(&mut self, target: Target, at: Span) -> i64 {
        self.sites.push(Site { target, at });
        (self.sites.len() - 1) as i64
    }
}

fn record_key<'m>(modules: &'m [Module], name: &str) -> Result<&'m str, Refusal> {
    let keys: Vec<&str> = modules
        .iter()
        .flat_map(|m| m.records.iter())
        .filter(|r| r.name == name)
        .map(|r| r.key.as_str())
        .collect();
    match keys.as_slice() {
        [key] => Ok(key),
        [] => Err(Refusal(format!("no record `{name}` is declared"))),
        _ => Err(Refusal(format!(
            "record `{name}` is declared {} times",
            keys.len()
        ))),
    }
}

fn values_of(f: &Function) -> BTreeSet<ValueId> {
    let mut all = BTreeSet::new();
    for b in &f.blocks {
        all.extend(b.param_values.iter().copied());
        for i in &b.insts {
            all.insert(defined(i));
            all.extend(used(i));
        }
        match &b.term {
            Terminator::Ret { value } => {
                all.insert(*value);
            }
            Terminator::Jump { args, .. } => all.extend(args.iter().copied()),
            Terminator::Branch {
                cond,
                then,
                otherwise,
            } => {
                all.insert(*cond);
                all.extend(then.1.iter().chain(otherwise.1.iter()).copied());
            }
            Terminator::SwitchTag { subject, .. } => {
                all.insert(*subject);
            }
            Terminator::Raise { args, .. } => all.extend(args.iter().copied()),
            Terminator::Refused { .. } => {}
        }
    }
    all
}

fn defined(i: &Inst) -> ValueId {
    match i {
        Inst::Const { to, .. }
        | Inst::List { to, .. }
        | Inst::Map { to, .. }
        | Inst::Call { to, .. }
        | Inst::SeamCall { to, .. }
        | Inst::MakeRecord { to, .. }
        | Inst::FieldGet { to, .. }
        | Inst::TagIs { to, .. }
        | Inst::MakeClosure { to, .. } => *to,
    }
}

fn used(i: &Inst) -> Vec<ValueId> {
    match i {
        Inst::Const { .. } => Vec::new(),
        Inst::List { items, .. } => items.clone(),
        Inst::Map { pairs, .. } => pairs.iter().map(|p| p.1).collect(),
        Inst::Call { callee, args, .. } | Inst::SeamCall { callee, args, .. } => {
            let mut v = args.clone();
            if let Callee::Value(c) = callee {
                v.push(*c);
            }
            v
        }
        Inst::MakeRecord { fields, .. } => fields.iter().map(|f| f.1).collect(),
        Inst::FieldGet { of, .. } | Inst::TagIs { of, .. } => vec![*of],
        Inst::MakeClosure { captures, .. } => captures.iter().map(|c| c.1).collect(),
    }
}

fn refuse_unmodeled(f: &Function) -> Result<(), Refusal> {
    for b in &f.blocks {
        for i in &b.insts {
            match i {
                Inst::MakeClosure { .. } => {
                    return Err(Refusal(format!("{} makes a closure", f.name)))
                }
                Inst::Const {
                    value: Const::Quoted(_),
                    ..
                } => return Err(Refusal(format!("{} quotes data", f.name))),
                Inst::SeamCall {
                    seam: SeamKind::Posture { .. } | SeamKind::Checked { .. },
                    ..
                } => {
                    return Err(Refusal(format!(
                        "{} crosses a posture or check seam",
                        f.name
                    )))
                }
                Inst::SeamCall {
                    callee: Callee::Fun(_) | Callee::Value(_),
                    ..
                } => return Err(Refusal(format!("{} calls a host seam by value", f.name))),
                _ => {}
            }
        }
        match &b.term {
            Terminator::Refused { what } => {
                return Err(Refusal(format!("{} has a refused path: {what}", f.name)))
            }
            Terminator::SwitchTag {
                otherwise: None, ..
            } => return Err(Refusal(format!("{} has a case with no else", f.name))),
            _ => {}
        }
    }
    Ok(())
}

struct Host {
    constant: i64,
    truthy: i64,
    apply: i64,
    sig_constant: cranelift_codegen::ir::SigRef,
    sig_truthy: cranelift_codegen::ir::SigRef,
    sig_apply: cranelift_codegen::ir::SigRef,
}

fn compile(modules: &[Module], name: &str) -> Result<Unit, Refusal> {
    let f = modules
        .iter()
        .flat_map(|m| m.functions.iter())
        .find(|f| f.name == name)
        .ok_or_else(|| Refusal(format!("{name} is not lowered")))?;
    if f.blocks.is_empty() {
        return Err(Refusal(format!("{name} has no blocks")));
    }
    if f.rest {
        return Err(Refusal(format!("{name} collects a rest parameter")));
    }
    refuse_unmodeled(f)?;
    let err = |e: &dyn std::fmt::Display| Refusal(e.to_string());
    let mut flags = settings::builder();
    flags.set("opt_level", "speed").map_err(|e| err(&e))?;
    let isa = cranelift_native::builder()
        .map_err(|e| err(&e))?
        .finish(settings::Flags::new(flags))
        .map_err(|e| err(&e))?;
    let mut module = JITModule::new(JITBuilder::with_isa(
        isa,
        cranelift_module::default_libcall_names(),
    ));
    let ptr = types::I64;
    let mut sig = module.make_signature();
    sig.params.push(AbiParam::new(ptr));
    sig.params.push(AbiParam::new(ptr));
    sig.returns.push(AbiParam::new(types::I64));
    let id = module
        .declare_function("baseline", Linkage::Export, &sig)
        .map_err(|e| err(&e))?;
    let mut ctx = module.make_context();
    ctx.func.signature = sig;
    let mut fctx = FunctionBuilderContext::new();
    let mut tables = Tables::default();
    {
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fctx);
        let signature = |params: usize| {
            let mut s = Signature::new(module.isa().default_call_conv());
            s.params
                .extend((0..params).map(|_| AbiParam::new(types::I64)));
            s.returns.push(AbiParam::new(types::I64));
            s
        };
        let host = Host {
            constant: host_const as usize as i64,
            truthy: host_truthy as usize as i64,
            apply: host_apply as usize as i64,
            sig_constant: fb.import_signature(signature(2)),
            sig_truthy: fb.import_signature(signature(2)),
            sig_apply: fb.import_signature(signature(4)),
        };
        emit(&mut fb, modules, f, &host, &mut tables)?;
        fb.seal_all_blocks();
        fb.finalize();
    }
    module.define_function(id, &mut ctx).map_err(|e| err(&e))?;
    module.clear_context(&mut ctx);
    module.finalize_definitions().map_err(|e| err(&e))?;
    let entry = module.get_finalized_function(id) as usize;
    Box::leak(Box::new(module));
    Ok(Unit {
        entry,
        arity: f.blocks[0].param_values.len(),
        words: tables.words,
        consts: tables.consts,
        sites: tables.sites,
    })
}

fn emit(
    fb: &mut FunctionBuilder<'_>,
    modules: &[Module],
    f: &Function,
    host: &Host,
    tables: &mut Tables,
) -> Result<(), Refusal> {
    let vars: BTreeMap<ValueId, Variable> = values_of(f)
        .into_iter()
        .enumerate()
        .map(|(n, v)| {
            let var = Variable::from_u32(n as u32);
            fb.declare_var(var, types::I64);
            (v, var)
        })
        .collect();
    let var = |v: &ValueId| vars[v];
    let entry = fb.create_block();
    fb.append_block_params_for_function_params(entry);
    let blocks: Vec<_> = f.blocks.iter().map(|_| fb.create_block()).collect();
    let raised = fb.create_block();
    fb.switch_to_block(entry);
    let frame = fb.block_params(entry)[0];
    let argv = fb.block_params(entry)[1];
    let unset = fb.ins().iconst(types::I64, UNSET);
    for v in vars.values() {
        fb.def_var(*v, unset);
    }
    for (i, p) in f.blocks[0].param_values.iter().enumerate() {
        let h = fb
            .ins()
            .load(types::I64, MemFlags::trusted(), argv, (8 * i) as i32);
        fb.def_var(var(p), h);
    }
    fb.ins().jump(blocks[0], &[]);

    fb.switch_to_block(raised);
    let r = fb.ins().iconst(types::I64, RAISED);
    fb.ins().return_(&[r]);

    let span_of = |v: &ValueId| f.spans.get(v).copied().unwrap_or_else(Span::synthetic);

    let call_host = |fb: &mut FunctionBuilder<'_>,
                     sig: cranelift_codegen::ir::SigRef,
                     addr: i64,
                     args: &[cranelift_codegen::ir::Value]|
     -> cranelift_codegen::ir::Value {
        let callee = fb.ins().iconst(types::I64, addr);
        let call = fb.ins().call_indirect(sig, callee, args);
        fb.inst_results(call)[0]
    };

    let apply = |fb: &mut FunctionBuilder<'_>,
                 tables: &mut Tables,
                 target: Target,
                 at: Span,
                 handles: Vec<cranelift_codegen::ir::Value>|
     -> cranelift_codegen::ir::Value {
        let site = tables.site(target, at);
        let slot = fb.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            (8 * handles.len().max(1)) as u32,
            3,
        ));
        for (i, h) in handles.iter().enumerate() {
            fb.ins().stack_store(*h, slot, (8 * i) as i32);
        }
        let addr = fb.ins().stack_addr(types::I64, slot, 0);
        let site = fb.ins().iconst(types::I64, site);
        let argc = fb.ins().iconst(types::I64, handles.len() as i64);
        let out = call_host(fb, host.sig_apply, host.apply, &[frame, site, addr, argc]);
        let failed = fb.ins().icmp_imm(IntCC::Equal, out, RAISED);
        let next = fb.create_block();
        fb.ins().brif(failed, raised, &[], next, &[]);
        fb.switch_to_block(next);
        out
    };

    let constant = |fb: &mut FunctionBuilder<'_>, tables: &mut Tables, c: Const| {
        let k = tables.constant(c);
        let k = fb.ins().iconst(types::I64, k);
        let out = call_host(fb, host.sig_constant, host.constant, &[frame, k]);
        let failed = fb.ins().icmp_imm(IntCC::Equal, out, RAISED);
        let next = fb.create_block();
        fb.ins().brif(failed, raised, &[], next, &[]);
        fb.switch_to_block(next);
        out
    };

    let truthy = |fb: &mut FunctionBuilder<'_>, h: cranelift_codegen::ir::Value| {
        let out = call_host(fb, host.sig_truthy, host.truthy, &[frame, h]);
        let failed = fb.ins().icmp_imm(IntCC::Equal, out, RAISED);
        let next = fb.create_block();
        fb.ins().brif(failed, raised, &[], next, &[]);
        fb.switch_to_block(next);
        out
    };

    let pass = |fb: &mut FunctionBuilder<'_>, to: usize, args: &[ValueId]| {
        let read: Vec<_> = args.iter().map(|a| fb.use_var(var(a))).collect();
        for (p, h) in f.blocks[to].param_values.iter().zip(read) {
            fb.def_var(var(p), h);
        }
        fb.ins().jump(blocks[to], &[]);
    };

    for (bi, b) in f.blocks.iter().enumerate() {
        fb.switch_to_block(blocks[bi]);
        for inst in &b.insts {
            let to = defined(inst);
            let at = span_of(&to);
            let out = match inst {
                Inst::Const { value, .. } => constant(fb, tables, value.clone()),
                Inst::List { items, .. } => {
                    let hs = items.iter().map(|i| fb.use_var(var(i))).collect();
                    let w = tables.word("list");
                    apply(fb, tables, Target::Word(w), at, hs)
                }
                Inst::Map { pairs, .. } => {
                    let mut hs = Vec::new();
                    for (k, v) in pairs {
                        hs.push(constant(fb, tables, Const::Keyword(k.clone())));
                        hs.push(fb.use_var(var(v)));
                    }
                    let w = tables.word(blue_lang_syntax::LOWERED_MAP);
                    apply(fb, tables, Target::Word(w), at, hs)
                }
                Inst::Call { callee, args, .. } | Inst::SeamCall { callee, args, .. } => {
                    let mut hs = Vec::new();
                    let target = match callee {
                        Callee::Fun(key) | Callee::Builtin(key) => Target::Word(tables.word(key)),
                        Callee::Value(c) => {
                            hs.push(fb.use_var(var(c)));
                            Target::First
                        }
                    };
                    hs.extend(args.iter().map(|a| fb.use_var(var(a))));
                    apply(fb, tables, target, at, hs)
                }
                Inst::MakeRecord { record, fields, .. } => {
                    let hs = fields.iter().map(|(_, v)| fb.use_var(var(v))).collect();
                    let w = tables.word(record_key(modules, record)?);
                    apply(fb, tables, Target::Word(w), at, hs)
                }
                Inst::FieldGet {
                    of, field, word, ..
                } => {
                    let subject = fb.use_var(var(of));
                    let key = constant(fb, tables, Const::Keyword(field.clone()));
                    let w = tables.word(word);
                    apply(fb, tables, Target::Word(w), at, vec![subject, key])
                }
                Inst::TagIs { of, word, .. } => {
                    let subject = fb.use_var(var(of));
                    let w = tables.word(word);
                    apply(fb, tables, Target::Word(w), at, vec![subject])
                }
                Inst::MakeClosure { .. } => {
                    return Err(Refusal(format!("{} makes a closure", f.name)))
                }
            };
            fb.def_var(var(&to), out);
        }
        match &b.term {
            Terminator::Ret { value } => {
                let h = fb.use_var(var(value));
                fb.ins().return_(&[h]);
            }
            Terminator::Jump { to, args } => pass(fb, *to as usize, args),
            Terminator::Branch {
                cond,
                then,
                otherwise,
            } => {
                let c = fb.use_var(var(cond));
                let t = truthy(fb, c);
                let yes = fb.create_block();
                let no = fb.create_block();
                fb.ins().brif(t, yes, &[], no, &[]);
                fb.switch_to_block(yes);
                pass(fb, then.0 as usize, &then.1);
                fb.switch_to_block(no);
                pass(fb, otherwise.0 as usize, &otherwise.1);
            }
            Terminator::SwitchTag {
                subject,
                arms,
                tests,
                otherwise,
            } => {
                if tests.len() != arms.len() {
                    return Err(Refusal(format!(
                        "{} has a case whose arms and tests differ in number",
                        f.name
                    )));
                }
                let at = f
                    .spans
                    .get(subject)
                    .copied()
                    .unwrap_or_else(Span::synthetic);
                for ((_, block), test) in arms.iter().zip(tests) {
                    let s = fb.use_var(var(subject));
                    let w = tables.word(test);
                    let tested = apply(fb, tables, Target::Word(w), at, vec![s]);
                    let t = truthy(fb, tested);
                    let next = fb.create_block();
                    fb.ins().brif(t, blocks[*block as usize], &[], next, &[]);
                    fb.switch_to_block(next);
                }
                let otherwise = otherwise
                    .ok_or_else(|| Refusal(format!("{} has a case with no else", f.name)))?;
                fb.ins().jump(blocks[otherwise as usize], &[]);
            }
            Terminator::Raise { args, site, at } => {
                let mut hs = Vec::new();
                let word = match site {
                    Some(s) => {
                        hs.push(constant(fb, tables, Const::Str(s.clone())));
                        blue_lang_runtime::errors::RAISE_AT
                    }
                    None => "raise",
                };
                hs.extend(args.iter().map(|a| fb.use_var(var(a))));
                let w = tables.word(word);
                let out = apply(fb, tables, Target::Word(w), *at, hs);
                fb.ins().return_(&[out]);
            }
            Terminator::Refused { what } => {
                return Err(Refusal(format!("{} has a refused path: {what}", f.name)))
            }
        }
    }
    Ok(())
}
