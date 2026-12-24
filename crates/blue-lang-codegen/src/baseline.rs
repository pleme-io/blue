use std::any::Any;
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use blue_lang_ir::module::{Const, Module};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, AbiParam, InstBuilder, MemFlags, Signature, StackSlotData, StackSlotKind,
};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module as _};
use tatara_lisp_eval::observe::Reentry;
use tatara_lisp_eval::{EvalError, Value};

use crate::plan::{Exit, Op, Plan, Site, Target};
use crate::Refusal;

pub const DEPTH_LIMIT: usize = 128;

pub(crate) const RAISED: i64 = -1;
pub(crate) const UNSET: i64 = -2;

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

/// The addresses of the three entries compiled code calls back into the
/// running program through, as every engine links them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Host {
    pub constant: usize,
    pub truthy: usize,
    pub apply: usize,
    pub word: usize,
    pub caught: usize,
}

pub(crate) fn host() -> Host {
    Host {
        constant: host_const as usize,
        truthy: host_truthy as usize,
        apply: host_apply as usize,
        word: host_word as usize,
        caught: host_caught as usize,
    }
}

/// The objects a caching engine linked from its cache and emitted into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Objects {
    pub linked: usize,
    pub emitted: usize,
}

/// What turns a [`Plan`] into native code: its entry, an
/// `extern "C" fn(*mut Frame, *const i64) -> i64`.
#[derive(Clone)]
pub enum Engine {
    Cranelift,
    Llvm(Result<Arc<crate::llvm::Llvm>, String>),
    Dispatch(Vec<Engine>),
}

impl Engine {
    /// LLVM from the library at `path`, or its absence when it does not load.
    #[must_use]
    pub fn llvm(path: Option<&std::path::Path>) -> Engine {
        Engine::llvm_cached(path, None)
    }

    /// LLVM from the library at `path`, keeping each object it emits in
    /// `cache`, keyed by everything the object's bytes depend on.
    #[must_use]
    pub fn llvm_cached(path: Option<&std::path::Path>, cache: Option<&std::path::Path>) -> Engine {
        Engine::Llvm(crate::llvm::Llvm::load(path, cache).map(Arc::new))
    }

    /// The objects this engine linked from its cache and emitted into it,
    /// or `None` where no engine of it keeps a cache.
    #[must_use]
    pub fn objects(&self) -> Option<Objects> {
        match self {
            Engine::Llvm(Ok(llvm)) if llvm.caches() => Some(Objects {
                linked: llvm.hits(),
                emitted: llvm.stored(),
            }),
            Engine::Dispatch(engines) => {
                engines
                    .iter()
                    .filter_map(Engine::objects)
                    .reduce(|a, b| Objects {
                        linked: a.linked + b.linked,
                        emitted: a.emitted + b.emitted,
                    })
            }
            _ => None,
        }
    }

    /// Each function on the first engine that compiles it: a function one
    /// engine refuses is offered to the next, and the walker answers only
    /// what every engine refuses.
    #[must_use]
    pub fn dispatch(engines: Vec<Engine>) -> Engine {
        Engine::Dispatch(engines)
    }

    fn compile(
        &self,
        plan: &Plan,
        withheld: &BTreeSet<blue_lang_waku::Capability>,
    ) -> Result<usize, Refusal> {
        match self {
            Engine::Cranelift => cranelift(plan),
            Engine::Llvm(Ok(llvm)) => llvm.compile(plan, withheld),
            Engine::Llvm(Err(why)) => Err(Refusal(why.clone())),
            Engine::Dispatch(engines) => {
                let mut refusals = Vec::new();
                for engine in engines {
                    match engine.compile(plan, withheld) {
                        Ok(entry) => return Ok(entry),
                        Err(Refusal(why)) => refusals.push(why),
                    }
                }
                Err(Refusal(if refusals.is_empty() {
                    "the dispatch names no engine".into()
                } else {
                    refusals.join("; then ")
                }))
            }
        }
    }
}

struct Unit {
    entry: usize,
    arity: usize,
    words: Vec<String>,
    consts: Vec<Const>,
    sites: Vec<Site>,
}

pub struct Baseline {
    engine: Engine,
    modules: Vec<Module>,
    withheld: BTreeSet<blue_lang_waku::Capability>,
    members: BTreeSet<String>,
    units: Mutex<HashMap<String, Result<Arc<Unit>, String>>>,
}

impl Baseline {
    #[must_use]
    pub fn new(modules: Vec<Module>) -> Self {
        Self::with(modules, Engine::Cranelift)
    }

    #[must_use]
    pub fn with(modules: Vec<Module>, engine: Engine) -> Self {
        let members = modules
            .iter()
            .flat_map(|m| m.functions.iter())
            .filter(|f| f.captures.is_empty())
            .filter(|f| !f.name.starts_with("%lambda") && f.name != "%toplevel")
            .map(|f| f.name.clone())
            .collect();
        Self {
            engine,
            modules,
            withheld: BTreeSet::new(),
            members,
            units: Mutex::new(HashMap::new()),
        }
    }

    /// This baseline for a run that withholds `withheld`: a function that
    /// reaches a host word under one of them is never compiled
    /// ([`Plan::held`]), and declines to the walker, where the run's frame
    /// answers the call.
    #[must_use]
    pub fn withholding(mut self, withheld: BTreeSet<blue_lang_waku::Capability>) -> Self {
        self.withheld = withheld;
        self
    }

    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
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
                let plan = Plan::held(&self.modules, function, &self.withheld).map_err(|r| r.0)?;
                let entry = self
                    .engine
                    .compile(&plan, &self.withheld)
                    .map_err(|r| r.0)?;
                Ok(Arc::new(Unit {
                    entry,
                    arity: plan.arity(),
                    words: plan.words,
                    consts: plan.consts,
                    sites: plan.sites,
                }))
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

pub(crate) struct Frame {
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

extern "C" fn host_word(frame: *mut Frame, w: i64) -> i64 {
    let frame = unsafe { &mut *frame };
    frame.guard(|f| {
        let v = f.words[w as usize].clone();
        f.push(v)
    })
}

extern "C" fn host_caught(frame: *mut Frame, _: i64) -> i64 {
    let frame = unsafe { &mut *frame };
    frame.guard(|f| {
        let Some(error) = f.error.take() else {
            return RAISED;
        };
        let reentry = unsafe { &mut *f.reentry };
        match reentry.catch(error) {
            Ok(v) => f.push(v),
            Err(e) => {
                f.error = Some(e);
                RAISED
            }
        }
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

fn cranelift(plan: &Plan) -> Result<usize, Refusal> {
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
    let mut sig = module.make_signature();
    sig.params.push(AbiParam::new(types::I64));
    sig.params.push(AbiParam::new(types::I64));
    sig.returns.push(AbiParam::new(types::I64));
    let id = module
        .declare_function("baseline", Linkage::Export, &sig)
        .map_err(|e| err(&e))?;
    let mut ctx = module.make_context();
    ctx.func.signature = sig;
    let mut fctx = FunctionBuilderContext::new();
    {
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fctx);
        let signature = |params: usize| {
            let mut s = Signature::new(module.isa().default_call_conv());
            s.params
                .extend((0..params).map(|_| AbiParam::new(types::I64)));
            s.returns.push(AbiParam::new(types::I64));
            s
        };
        let host = host();
        let sig2 = fb.import_signature(signature(2));
        let sig4 = fb.import_signature(signature(4));
        let vars: Vec<Variable> = (0..plan.slots)
            .map(|n| {
                let var = Variable::from_u32(n as u32);
                fb.declare_var(var, types::I64);
                var
            })
            .collect();
        let entry = fb.create_block();
        fb.append_block_params_for_function_params(entry);
        let blocks: Vec<_> = plan.blocks.iter().map(|_| fb.create_block()).collect();
        let raised = fb.create_block();
        fb.switch_to_block(entry);
        let frame = fb.block_params(entry)[0];
        let argv = fb.block_params(entry)[1];
        let unset = fb.ins().iconst(types::I64, UNSET);
        for v in &vars {
            fb.def_var(*v, unset);
        }
        for (i, p) in plan.params.iter().enumerate() {
            let h = fb
                .ins()
                .load(types::I64, MemFlags::trusted(), argv, (8 * i) as i32);
            fb.def_var(vars[*p], h);
        }
        fb.ins().jump(blocks[0], &[]);
        fb.switch_to_block(raised);
        let r = fb.ins().iconst(types::I64, RAISED);
        fb.ins().return_(&[r]);

        let call = |fb: &mut FunctionBuilder<'_>,
                    sig: cranelift_codegen::ir::SigRef,
                    addr: usize,
                    args: &[cranelift_codegen::ir::Value],
                    fail: cranelift_codegen::ir::Block| {
            let callee = fb.ins().iconst(types::I64, addr as i64);
            let call = fb.ins().call_indirect(sig, callee, args);
            let out = fb.inst_results(call)[0];
            let failed = fb.ins().icmp_imm(IntCC::Equal, out, RAISED);
            let next = fb.create_block();
            fb.ins().brif(failed, fail, &[], next, &[]);
            fb.switch_to_block(next);
            out
        };
        let landings: Vec<_> = plan
            .blocks
            .iter()
            .map(|b| match b.catch {
                None => raised,
                Some((handler, slot)) => {
                    let landing = fb.create_block();
                    fb.switch_to_block(landing);
                    let zero = fb.ins().iconst(types::I64, 0);
                    let caught = call(&mut fb, sig2, host.caught, &[frame, zero], raised);
                    fb.def_var(vars[slot], caught);
                    fb.ins().jump(blocks[handler], &[]);
                    landing
                }
            })
            .collect();
        let edge = |fb: &mut FunctionBuilder<'_>, e: &crate::plan::Edge| {
            let read: Vec<_> = e.moves.iter().map(|(_, a)| fb.use_var(vars[*a])).collect();
            for ((p, _), h) in e.moves.iter().zip(read) {
                fb.def_var(vars[*p], h);
            }
            fb.ins().jump(blocks[e.block], &[]);
        };

        for (bi, b) in plan.blocks.iter().enumerate() {
            fb.switch_to_block(blocks[bi]);
            let fail = landings[bi];
            let checked = |fb: &mut FunctionBuilder<'_>,
                           sig: cranelift_codegen::ir::SigRef,
                           addr: usize,
                           args: &[cranelift_codegen::ir::Value]| {
                call(fb, sig, addr, args, fail)
            };
            for op in &b.ops {
                match op {
                    Op::Const { to, k } => {
                        let k = fb.ins().iconst(types::I64, *k as i64);
                        let out = checked(&mut fb, sig2, host.constant, &[frame, k]);
                        fb.def_var(vars[*to], out);
                    }
                    Op::Word { to, word } => {
                        let w = fb.ins().iconst(types::I64, *word as i64);
                        let out = checked(&mut fb, sig2, host.word, &[frame, w]);
                        fb.def_var(vars[*to], out);
                    }
                    Op::Truthy { to, of } => {
                        let h = fb.use_var(vars[*of]);
                        let out = checked(&mut fb, sig2, host.truthy, &[frame, h]);
                        fb.def_var(vars[*to], out);
                    }
                    Op::Apply { to, site, args } => {
                        let slot = fb.create_sized_stack_slot(StackSlotData::new(
                            StackSlotKind::ExplicitSlot,
                            (8 * args.len().max(1)) as u32,
                            3,
                        ));
                        for (i, a) in args.iter().enumerate() {
                            let h = fb.use_var(vars[*a]);
                            fb.ins().stack_store(h, slot, (8 * i) as i32);
                        }
                        let addr = fb.ins().stack_addr(types::I64, slot, 0);
                        let site = fb.ins().iconst(types::I64, *site as i64);
                        let argc = fb.ins().iconst(types::I64, args.len() as i64);
                        let out = checked(&mut fb, sig4, host.apply, &[frame, site, addr, argc]);
                        fb.def_var(vars[*to], out);
                    }
                }
            }
            match &b.exit {
                Exit::Ret(v) => {
                    let h = fb.use_var(vars[*v]);
                    fb.ins().return_(&[h]);
                }
                Exit::Goto(e) => edge(&mut fb, e),
                Exit::If {
                    flag,
                    then,
                    otherwise,
                } => {
                    let c = fb.use_var(vars[*flag]);
                    let yes = fb.create_block();
                    let no = fb.create_block();
                    fb.ins().brif(c, yes, &[], no, &[]);
                    fb.switch_to_block(yes);
                    edge(&mut fb, then);
                    fb.switch_to_block(no);
                    edge(&mut fb, otherwise);
                }
            }
        }
        fb.seal_all_blocks();
        fb.finalize();
    }
    module.define_function(id, &mut ctx).map_err(|e| err(&e))?;
    module.clear_context(&mut ctx);
    module.finalize_definitions().map_err(|e| err(&e))?;
    let entry = module.get_finalized_function(id) as usize;
    Box::leak(Box::new(module));
    Ok(entry)
}
