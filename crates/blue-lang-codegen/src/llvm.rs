//! B5: a [`Plan`] compiled through LLVM's C API and run in process by ORC's
//! LLJIT. libLLVM is never linked: it is loaded with `dlopen` from the path
//! the caller names, so a blue without it runs every function on the walker
//! and says why.

use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void, CStr, CString};
use std::path::Path;
use std::sync::Mutex;

use blue_lang_dl::Library;

use crate::baseline::{Host, RAISED, UNSET};
use crate::plan::{Edge, Exit, Op, Plan};
use crate::Refusal;

type R = *mut c_void;

const INT_EQ: c_int = 32;
const INT_NE: c_int = 33;
const RETURN_STATUS: c_int = 2;

#[allow(clippy::type_complexity)]
struct Api {
    context_create: unsafe extern "C" fn() -> R,
    module_create: unsafe extern "C" fn(*const c_char, R) -> R,
    int64: unsafe extern "C" fn(R) -> R,
    pointer: unsafe extern "C" fn(R, c_uint) -> R,
    function_type: unsafe extern "C" fn(R, *mut R, c_uint, c_int) -> R,
    add_function: unsafe extern "C" fn(R, *const c_char, R) -> R,
    param: unsafe extern "C" fn(R, c_uint) -> R,
    append_block: unsafe extern "C" fn(R, R, *const c_char) -> R,
    builder: unsafe extern "C" fn(R) -> R,
    dispose_builder: unsafe extern "C" fn(R),
    position: unsafe extern "C" fn(R, R),
    alloca: unsafe extern "C" fn(R, R, *const c_char) -> R,
    array_alloca: unsafe extern "C" fn(R, R, R, *const c_char) -> R,
    store: unsafe extern "C" fn(R, R, R) -> R,
    load: unsafe extern "C" fn(R, R, R, *const c_char) -> R,
    const_int: unsafe extern "C" fn(R, c_ulonglong, c_int) -> R,
    gep: unsafe extern "C" fn(R, R, R, *mut R, c_uint, *const c_char) -> R,
    int_to_ptr: unsafe extern "C" fn(R, R, R, *const c_char) -> R,
    call: unsafe extern "C" fn(R, R, R, *mut R, c_uint, *const c_char) -> R,
    icmp: unsafe extern "C" fn(R, c_int, R, R, *const c_char) -> R,
    cond_br: unsafe extern "C" fn(R, R, R, R) -> R,
    br: unsafe extern "C" fn(R, R) -> R,
    ret: unsafe extern "C" fn(R, R) -> R,
    verify: unsafe extern "C" fn(R, c_int, *mut *mut c_char) -> c_int,
    dispose_message: unsafe extern "C" fn(*mut c_char),
    pass_options: unsafe extern "C" fn() -> R,
    dispose_pass_options: unsafe extern "C" fn(R),
    run_passes: unsafe extern "C" fn(R, *const c_char, R, R) -> R,
    create_jit: unsafe extern "C" fn(*mut R, R) -> R,
    main_dylib: unsafe extern "C" fn(R) -> R,
    ts_context: unsafe extern "C" fn(R) -> R,
    dispose_ts_context: unsafe extern "C" fn(R),
    ts_module: unsafe extern "C" fn(R, R) -> R,
    add_module: unsafe extern "C" fn(R, R, R) -> R,
    lookup: unsafe extern "C" fn(R, *mut u64, *const c_char) -> R,
    error_message: unsafe extern "C" fn(R) -> *mut c_char,
    dispose_error_message: unsafe extern "C" fn(*mut c_char),
}

/// libLLVM, loaded, with one LLJIT every compiled function lives in.
pub struct Llvm {
    api: Api,
    jit: Mutex<Jit>,
    _library: Library,
}

struct Jit {
    jit: R,
    dylib: R,
    next: u64,
}

unsafe impl Send for Llvm {}
unsafe impl Sync for Llvm {}

fn symbols(lib: &Library) -> Result<Api, blue_lang_dl::LoadError> {
    unsafe {
        Ok(Api {
            context_create: lib.symbol("LLVMContextCreate")?,
            module_create: lib.symbol("LLVMModuleCreateWithNameInContext")?,
            int64: lib.symbol("LLVMInt64TypeInContext")?,
            pointer: lib.symbol("LLVMPointerTypeInContext")?,
            function_type: lib.symbol("LLVMFunctionType")?,
            add_function: lib.symbol("LLVMAddFunction")?,
            param: lib.symbol("LLVMGetParam")?,
            append_block: lib.symbol("LLVMAppendBasicBlockInContext")?,
            builder: lib.symbol("LLVMCreateBuilderInContext")?,
            dispose_builder: lib.symbol("LLVMDisposeBuilder")?,
            position: lib.symbol("LLVMPositionBuilderAtEnd")?,
            alloca: lib.symbol("LLVMBuildAlloca")?,
            array_alloca: lib.symbol("LLVMBuildArrayAlloca")?,
            store: lib.symbol("LLVMBuildStore")?,
            load: lib.symbol("LLVMBuildLoad2")?,
            const_int: lib.symbol("LLVMConstInt")?,
            gep: lib.symbol("LLVMBuildGEP2")?,
            int_to_ptr: lib.symbol("LLVMBuildIntToPtr")?,
            call: lib.symbol("LLVMBuildCall2")?,
            icmp: lib.symbol("LLVMBuildICmp")?,
            cond_br: lib.symbol("LLVMBuildCondBr")?,
            br: lib.symbol("LLVMBuildBr")?,
            ret: lib.symbol("LLVMBuildRet")?,
            verify: lib.symbol("LLVMVerifyModule")?,
            dispose_message: lib.symbol("LLVMDisposeMessage")?,
            pass_options: lib.symbol("LLVMCreatePassBuilderOptions")?,
            dispose_pass_options: lib.symbol("LLVMDisposePassBuilderOptions")?,
            run_passes: lib.symbol("LLVMRunPasses")?,
            create_jit: lib.symbol("LLVMOrcCreateLLJIT")?,
            main_dylib: lib.symbol("LLVMOrcLLJITGetMainJITDylib")?,
            ts_context: lib.symbol("LLVMOrcCreateNewThreadSafeContextFromLLVMContext")?,
            dispose_ts_context: lib.symbol("LLVMOrcDisposeThreadSafeContext")?,
            ts_module: lib.symbol("LLVMOrcCreateNewThreadSafeModule")?,
            add_module: lib.symbol("LLVMOrcLLJITAddLLVMIRModule")?,
            lookup: lib.symbol("LLVMOrcLLJITLookup")?,
            error_message: lib.symbol("LLVMGetErrorMessage")?,
            dispose_error_message: lib.symbol("LLVMDisposeErrorMessage")?,
        })
    }
}

#[cfg(target_arch = "aarch64")]
const TARGET: [&str; 4] = [
    "LLVMInitializeAArch64TargetInfo",
    "LLVMInitializeAArch64Target",
    "LLVMInitializeAArch64TargetMC",
    "LLVMInitializeAArch64AsmPrinter",
];
#[cfg(target_arch = "x86_64")]
const TARGET: [&str; 4] = [
    "LLVMInitializeX86TargetInfo",
    "LLVMInitializeX86Target",
    "LLVMInitializeX86TargetMC",
    "LLVMInitializeX86AsmPrinter",
];
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
const TARGET: [&str; 0] = [];

impl Llvm {
    /// libLLVM from `path`. `None`, a library that does not load, one that
    /// lacks a symbol, and an architecture with no native target are each a
    /// typed absence: the reason every function then declines with.
    pub fn load(path: Option<&Path>) -> Result<Llvm, String> {
        let path =
            path.ok_or_else(|| "libLLVM is absent: BLUE_LIBLLVM names no library".to_string())?;
        let library = Library::open(path).map_err(|e| format!("libLLVM is absent: {e}"))?;
        let api = symbols(&library).map_err(|e| format!("libLLVM is absent: {e}"))?;
        if TARGET.is_empty() {
            return Err("libLLVM has no native target on this architecture".into());
        }
        for name in TARGET {
            let init: unsafe extern "C" fn() =
                unsafe { library.symbol(name) }.map_err(|e| format!("libLLVM is absent: {e}"))?;
            unsafe { init() };
        }
        let mut jit: R = std::ptr::null_mut();
        let err = unsafe { (api.create_jit)(&mut jit, std::ptr::null_mut()) };
        error(&api, err).map_err(|e| format!("LLJIT did not start: {e}"))?;
        let dylib = unsafe { (api.main_dylib)(jit) };
        Ok(Llvm {
            api,
            jit: Mutex::new(Jit {
                jit,
                dylib,
                next: 0,
            }),
            _library: library,
        })
    }

    pub(crate) fn compile(&self, plan: &Plan, host: Host) -> Result<usize, Refusal> {
        let Ok(mut jit) = self.jit.lock() else {
            return Err(Refusal("the LLVM JIT is poisoned".into()));
        };
        let name = format!("blue_b5_{}", jit.next);
        jit.next += 1;
        let a = &self.api;
        let cname = CString::new(name.clone()).expect("no NUL");
        unsafe {
            let ctx = (a.context_create)();
            let module = (a.module_create)(cname.as_ptr(), ctx);
            emit(a, ctx, module, &cname, plan, host);
            let mut message: *mut c_char = std::ptr::null_mut();
            if (a.verify)(module, RETURN_STATUS, &mut message) != 0 {
                let why = take_message(a, message);
                let ts = (a.ts_context)(ctx);
                let _ = (a.ts_module)(module, ts);
                (a.dispose_ts_context)(ts);
                return Err(Refusal(format!("LLVM refused {}: {why}", plan.name)));
            }
            take_message(a, message);
            let options = (a.pass_options)();
            let passes = c"default<O2>";
            let err = (a.run_passes)(module, passes.as_ptr(), std::ptr::null_mut(), options);
            (a.dispose_pass_options)(options);
            error(a, err).map_err(|e| Refusal(format!("LLVM passes failed: {e}")))?;
            let ts = (a.ts_context)(ctx);
            let tsm = (a.ts_module)(module, ts);
            (a.dispose_ts_context)(ts);
            let err = (a.add_module)(jit.jit, jit.dylib, tsm);
            error(a, err).map_err(|e| Refusal(format!("LLJIT refused {}: {e}", plan.name)))?;
            let mut address = 0u64;
            let err = (a.lookup)(jit.jit, &mut address, cname.as_ptr());
            error(a, err).map_err(|e| Refusal(format!("LLJIT lost {}: {e}", plan.name)))?;
            usize::try_from(address)
                .ok()
                .filter(|a| *a != 0)
                .ok_or_else(|| Refusal(format!("LLJIT answered no address for {}", plan.name)))
        }
    }
}

unsafe fn take_message(a: &Api, message: *mut c_char) -> String {
    if message.is_null() {
        return String::new();
    }
    let text = unsafe { CStr::from_ptr(message) }
        .to_string_lossy()
        .into_owned();
    unsafe { (a.dispose_message)(message) };
    text
}

fn error(a: &Api, err: R) -> Result<(), String> {
    if err.is_null() {
        return Ok(());
    }
    unsafe {
        let m = (a.error_message)(err);
        let text = CStr::from_ptr(m).to_string_lossy().into_owned();
        (a.dispose_error_message)(m);
        Err(text)
    }
}

unsafe fn emit(a: &Api, ctx: R, module: R, name: &CStr, plan: &Plan, host: Host) {
    let none = c"".as_ptr();
    unsafe {
        let i64t = (a.int64)(ctx);
        let ptr = (a.pointer)(ctx, 0);
        let mut params = [ptr, ptr];
        let fty = (a.function_type)(i64t, params.as_mut_ptr(), 2, 0);
        let f = (a.add_function)(module, name.as_ptr(), fty);
        let frame = (a.param)(f, 0);
        let argv = (a.param)(f, 1);
        let mut host2 = [ptr, i64t];
        let ty2 = (a.function_type)(i64t, host2.as_mut_ptr(), 2, 0);
        let mut host4 = [ptr, i64t, ptr, i64t];
        let ty4 = (a.function_type)(i64t, host4.as_mut_ptr(), 4, 0);
        let k = |v: i64| (a.const_int)(i64t, v as c_ulonglong, 1);

        let b = (a.builder)(ctx);
        let entry = (a.append_block)(ctx, f, none);
        let raised = (a.append_block)(ctx, f, none);
        let blocks: Vec<R> = plan
            .blocks
            .iter()
            .map(|_| (a.append_block)(ctx, f, none))
            .collect();

        (a.position)(b, entry);
        let slots: Vec<R> = (0..plan.slots).map(|_| (a.alloca)(b, i64t, none)).collect();
        let widest = plan.applies().map(|(_, n)| n).max().unwrap_or(0).max(1);
        let argbuf = (a.array_alloca)(b, i64t, k(widest as i64), none);
        for s in &slots {
            (a.store)(b, k(UNSET), *s);
        }
        for (i, p) in plan.params.iter().enumerate() {
            let mut idx = [k(i as i64)];
            let at = (a.gep)(b, i64t, argv, idx.as_mut_ptr(), 1, none);
            let h = (a.load)(b, i64t, at, none);
            (a.store)(b, h, slots[*p]);
        }
        (a.br)(b, blocks[0]);

        (a.position)(b, raised);
        (a.ret)(b, k(RAISED));

        let callee = |addr: usize| (a.int_to_ptr)(b, k(addr as i64), ptr, none);
        let call = |fty: R, addr: usize, args: &mut [R], fail: R| -> R {
            let out = (a.call)(
                b,
                fty,
                callee(addr),
                args.as_mut_ptr(),
                args.len() as c_uint,
                none,
            );
            let failed = (a.icmp)(b, INT_EQ, out, k(RAISED), none);
            let next = (a.append_block)(ctx, f, none);
            (a.cond_br)(b, failed, fail, next);
            (a.position)(b, next);
            out
        };
        let landings: Vec<R> = plan
            .blocks
            .iter()
            .map(|block| match block.catch {
                None => raised,
                Some((handler, slot)) => {
                    let landing = (a.append_block)(ctx, f, none);
                    (a.position)(b, landing);
                    let caught = call(ty2, host.caught, &mut [frame, k(0)], raised);
                    (a.store)(b, caught, slots[slot]);
                    (a.br)(b, blocks[handler]);
                    landing
                }
            })
            .collect();
        let edge = |e: &Edge| {
            let read: Vec<R> = e
                .moves
                .iter()
                .map(|(_, src)| (a.load)(b, i64t, slots[*src], none))
                .collect();
            for ((param, _), h) in e.moves.iter().zip(read) {
                (a.store)(b, h, slots[*param]);
            }
            (a.br)(b, blocks[e.block]);
        };

        for (bi, block) in plan.blocks.iter().enumerate() {
            (a.position)(b, blocks[bi]);
            let fail = landings[bi];
            let checked =
                |fty: R, addr: usize, args: &mut [R]| -> R { call(fty, addr, args, fail) };
            for op in &block.ops {
                match op {
                    Op::Const { to, k: c } => {
                        let out = checked(ty2, host.constant, &mut [frame, k(*c as i64)]);
                        (a.store)(b, out, slots[*to]);
                    }
                    Op::Word { to, word } => {
                        let out = checked(ty2, host.word, &mut [frame, k(*word as i64)]);
                        (a.store)(b, out, slots[*to]);
                    }
                    Op::Truthy { to, of } => {
                        let h = (a.load)(b, i64t, slots[*of], none);
                        let out = checked(ty2, host.truthy, &mut [frame, h]);
                        (a.store)(b, out, slots[*to]);
                    }
                    Op::Apply { to, site, args } => {
                        for (i, arg) in args.iter().enumerate() {
                            let h = (a.load)(b, i64t, slots[*arg], none);
                            let mut idx = [k(i as i64)];
                            let at = (a.gep)(b, i64t, argbuf, idx.as_mut_ptr(), 1, none);
                            (a.store)(b, h, at);
                        }
                        let out = checked(
                            ty4,
                            host.apply,
                            &mut [frame, k(*site as i64), argbuf, k(args.len() as i64)],
                        );
                        (a.store)(b, out, slots[*to]);
                    }
                }
            }
            match &block.exit {
                Exit::Ret(v) => {
                    let h = (a.load)(b, i64t, slots[*v], none);
                    (a.ret)(b, h);
                }
                Exit::Goto(e) => edge(e),
                Exit::If {
                    flag,
                    then,
                    otherwise,
                } => {
                    let c = (a.load)(b, i64t, slots[*flag], none);
                    let truth = (a.icmp)(b, INT_NE, c, k(0), none);
                    let yes = (a.append_block)(ctx, f, none);
                    let no = (a.append_block)(ctx, f, none);
                    (a.cond_br)(b, truth, yes, no);
                    (a.position)(b, yes);
                    edge(then);
                    (a.position)(b, no);
                    edge(otherwise);
                }
            }
        }
        (a.dispose_builder)(b);
    }
}
