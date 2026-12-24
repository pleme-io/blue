//! B5: a [`Plan`] compiled through LLVM's C API to a native object, and run
//! in process by ORC's LLJIT. libLLVM is never linked: it is loaded with
//! `dlopen` from the path the caller names, so a blue without it runs every
//! function on the walker and says why.
//!
//! The object names each host trampoline as an external symbol, which ORC
//! binds to this process's address when it links the object, so the code
//! holds no address and an object one process emitted runs in another. With
//! a cache directory, each object is stored under a key of everything its
//! bytes depend on, and a later run links the stored object instead of
//! compiling.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use blue_lang_dl::Library;

use crate::baseline::{host, Host, RAISED, UNSET};
use crate::plan::{Edge, Exit, Op, Plan};
use crate::Refusal;

type R = *mut c_void;

const INT_EQ: c_int = 32;
const INT_NE: c_int = 33;
const RETURN_STATUS: c_int = 2;
const OPT_DEFAULT: c_int = 2;
const RELOC_PIC: c_int = 2;
const CODE_MODEL_DEFAULT: c_int = 0;
const OBJECT_FILE: c_int = 1;
const EXPORTED_CALLABLE: u8 = 1 | 4;
const EMITTER: &[u8] = b"blue b5 object v1";

#[repr(C)]
struct SymbolFlags {
    generic: u8,
    target: u8,
}

#[repr(C)]
struct EvaluatedSymbol {
    address: u64,
    flags: SymbolFlags,
}

#[repr(C)]
struct SymbolPair {
    name: R,
    symbol: EvaluatedSymbol,
}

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
    lookup: unsafe extern "C" fn(R, *mut u64, *const c_char) -> R,
    error_message: unsafe extern "C" fn(R) -> *mut c_char,
    dispose_error_message: unsafe extern "C" fn(*mut c_char),
    dispose_module: unsafe extern "C" fn(R),
    dispose_context: unsafe extern "C" fn(R),
    default_triple: unsafe extern "C" fn() -> *mut c_char,
    host_cpu: unsafe extern "C" fn() -> *mut c_char,
    host_features: unsafe extern "C" fn() -> *mut c_char,
    target_from_triple: unsafe extern "C" fn(*const c_char, *mut R, *mut *mut c_char) -> c_int,
    create_target_machine: unsafe extern "C" fn(
        R,
        *const c_char,
        *const c_char,
        *const c_char,
        c_int,
        c_int,
        c_int,
    ) -> R,
    set_target: unsafe extern "C" fn(R, *const c_char),
    create_data_layout: unsafe extern "C" fn(R) -> R,
    set_data_layout: unsafe extern "C" fn(R, R),
    dispose_target_data: unsafe extern "C" fn(R),
    emit_to_buffer: unsafe extern "C" fn(R, R, c_int, *mut *mut c_char, *mut R) -> c_int,
    buffer_start: unsafe extern "C" fn(R) -> *const c_char,
    buffer_size: unsafe extern "C" fn(R) -> usize,
    dispose_buffer: unsafe extern "C" fn(R),
    buffer_copy: unsafe extern "C" fn(*const c_char, usize, *const c_char) -> R,
    add_object: unsafe extern "C" fn(R, R, R) -> R,
    mangle: unsafe extern "C" fn(R, *const c_char) -> R,
    absolute: unsafe extern "C" fn(*mut SymbolPair, usize) -> R,
    define: unsafe extern "C" fn(R, R) -> R,
    version: unsafe extern "C" fn(*mut c_uint, *mut c_uint, *mut c_uint),
}

/// libLLVM, loaded, with one LLJIT every compiled function lives in, the
/// target machine that emits its objects, and the cache they may be kept in.
pub struct Llvm {
    api: Api,
    jit: Mutex<Jit>,
    machine: R,
    identity: Vec<u8>,
    cache: Option<PathBuf>,
    hits: AtomicUsize,
    stored: AtomicUsize,
    _library: Library,
}

struct Jit {
    jit: R,
    dylib: R,
    linked: BTreeMap<String, usize>,
}

/// The host trampolines an object calls, by the symbol it names them with.
const HOST_SYMBOLS: [&str; 5] = [
    "blue_host_constant",
    "blue_host_truthy",
    "blue_host_apply",
    "blue_host_word",
    "blue_host_caught",
];

fn host_addresses(host: &Host) -> [usize; 5] {
    [
        host.constant,
        host.truthy,
        host.apply,
        host.word,
        host.caught,
    ]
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
            lookup: lib.symbol("LLVMOrcLLJITLookup")?,
            error_message: lib.symbol("LLVMGetErrorMessage")?,
            dispose_error_message: lib.symbol("LLVMDisposeErrorMessage")?,
            dispose_module: lib.symbol("LLVMDisposeModule")?,
            dispose_context: lib.symbol("LLVMContextDispose")?,
            default_triple: lib.symbol("LLVMGetDefaultTargetTriple")?,
            host_cpu: lib.symbol("LLVMGetHostCPUName")?,
            host_features: lib.symbol("LLVMGetHostCPUFeatures")?,
            target_from_triple: lib.symbol("LLVMGetTargetFromTriple")?,
            create_target_machine: lib.symbol("LLVMCreateTargetMachine")?,
            set_target: lib.symbol("LLVMSetTarget")?,
            create_data_layout: lib.symbol("LLVMCreateTargetDataLayout")?,
            set_data_layout: lib.symbol("LLVMSetModuleDataLayout")?,
            dispose_target_data: lib.symbol("LLVMDisposeTargetData")?,
            emit_to_buffer: lib.symbol("LLVMTargetMachineEmitToMemoryBuffer")?,
            buffer_start: lib.symbol("LLVMGetBufferStart")?,
            buffer_size: lib.symbol("LLVMGetBufferSize")?,
            dispose_buffer: lib.symbol("LLVMDisposeMemoryBuffer")?,
            buffer_copy: lib.symbol("LLVMCreateMemoryBufferWithMemoryRangeCopy")?,
            add_object: lib.symbol("LLVMOrcLLJITAddObjectFile")?,
            mangle: lib.symbol("LLVMOrcLLJITMangleAndIntern")?,
            absolute: lib.symbol("LLVMOrcAbsoluteSymbols")?,
            define: lib.symbol("LLVMOrcJITDylibDefine")?,
            version: lib.symbol("LLVMGetVersion")?,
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
    /// typed absence: the reason every function then declines with. With a
    /// `cache` directory, each emitted object is stored there and a later
    /// run links it instead of compiling.
    pub fn load(path: Option<&Path>, cache: Option<&Path>) -> Result<Llvm, String> {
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
        let (machine, identity) = unsafe { target_machine(&api) }?;
        let mut jit: R = std::ptr::null_mut();
        let err = unsafe { (api.create_jit)(&mut jit, std::ptr::null_mut()) };
        error(&api, err).map_err(|e| format!("LLJIT did not start: {e}"))?;
        let dylib = unsafe { (api.main_dylib)(jit) };
        unsafe { define_host(&api, jit, dylib) }
            .map_err(|e| format!("LLJIT refused the host trampolines: {e}"))?;
        Ok(Llvm {
            api,
            jit: Mutex::new(Jit {
                jit,
                dylib,
                linked: BTreeMap::new(),
            }),
            machine,
            identity,
            cache: cache.map(Path::to_path_buf),
            hits: AtomicUsize::new(0),
            stored: AtomicUsize::new(0),
            _library: library,
        })
    }

    /// Whether this LLVM keeps its objects in a cache directory.
    #[must_use]
    pub fn caches(&self) -> bool {
        self.cache.is_some()
    }

    /// How many functions this process linked from a stored object.
    #[must_use]
    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::Relaxed)
    }

    /// How many objects this process emitted and stored.
    #[must_use]
    pub fn stored(&self) -> usize {
        self.stored.load(Ordering::Relaxed)
    }

    /// The cache key of `plan` under a run that withholds `withheld`: the
    /// emitter, the LLVM release, the target, the posture, the withheld
    /// capabilities and the whole plan, so two keys agree only where the
    /// object bytes would.
    #[must_use]
    pub fn key(&self, plan: &Plan, withheld: &BTreeSet<blue_lang_waku::Capability>) -> String {
        let mut h = blake3::Hasher::new_derive_key("blue b5 object key v1");
        let withheld: Vec<String> = withheld.iter().map(|c| format!("{c:?}")).collect();
        for part in [
            self.identity.as_slice(),
            b"baseline",
            withheld.join(",").as_bytes(),
            format!("{plan:?}").as_bytes(),
        ] {
            h.update(&(part.len() as u64).to_le_bytes());
            h.update(part);
        }
        h.finalize().to_hex().to_string()
    }

    pub(crate) fn compile(
        &self,
        plan: &Plan,
        withheld: &BTreeSet<blue_lang_waku::Capability>,
    ) -> Result<usize, Refusal> {
        let key = self.key(plan, withheld);
        let Ok(mut jit) = self.jit.lock() else {
            return Err(Refusal("the LLVM JIT is poisoned".into()));
        };
        if let Some(address) = jit.linked.get(&key) {
            return Ok(*address);
        }
        let name = format!("blue_b5_{}", &key[..32]);
        let cname = CString::new(name).expect("no NUL");
        let object = match self.cache.as_deref().and_then(|d| stored(d, &key)) {
            Some(object) => {
                self.hits.fetch_add(1, Ordering::Relaxed);
                object
            }
            None => {
                let object = unsafe { self.object(plan, &cname) }?;
                if let Some(dir) = self.cache.as_deref() {
                    if store(dir, &key, &object).is_ok() {
                        self.stored.fetch_add(1, Ordering::Relaxed);
                    }
                }
                object
            }
        };
        let a = &self.api;
        let address = unsafe {
            let buffer = (a.buffer_copy)(object.as_ptr().cast(), object.len(), cname.as_ptr());
            let err = (a.add_object)(jit.jit, jit.dylib, buffer);
            error(a, err).map_err(|e| Refusal(format!("LLJIT refused {}: {e}", plan.name)))?;
            let mut address = 0u64;
            let err = (a.lookup)(jit.jit, &mut address, cname.as_ptr());
            error(a, err).map_err(|e| Refusal(format!("LLJIT lost {}: {e}", plan.name)))?;
            address
        };
        let address = usize::try_from(address)
            .ok()
            .filter(|a| *a != 0)
            .ok_or_else(|| Refusal(format!("LLJIT answered no address for {}", plan.name)))?;
        jit.linked.insert(key, address);
        Ok(address)
    }

    unsafe fn object(&self, plan: &Plan, name: &CStr) -> Result<Vec<u8>, Refusal> {
        let a = &self.api;
        unsafe {
            let ctx = (a.context_create)();
            let module = (a.module_create)(name.as_ptr(), ctx);
            let triple = (a.default_triple)();
            (a.set_target)(module, triple);
            (a.dispose_message)(triple);
            let layout = (a.create_data_layout)(self.machine);
            (a.set_data_layout)(module, layout);
            (a.dispose_target_data)(layout);
            emit(a, ctx, module, name, plan);
            let done = |module: R, ctx: R| {
                (a.dispose_module)(module);
                (a.dispose_context)(ctx);
            };
            let mut message: *mut c_char = std::ptr::null_mut();
            if (a.verify)(module, RETURN_STATUS, &mut message) != 0 {
                let why = take_message(a, message);
                done(module, ctx);
                return Err(Refusal(format!("LLVM refused {}: {why}", plan.name)));
            }
            take_message(a, message);
            let options = (a.pass_options)();
            let passes = c"default<O2>";
            let err = (a.run_passes)(module, passes.as_ptr(), self.machine, options);
            (a.dispose_pass_options)(options);
            if let Err(e) = error(a, err) {
                done(module, ctx);
                return Err(Refusal(format!("LLVM passes failed: {e}")));
            }
            let mut message: *mut c_char = std::ptr::null_mut();
            let mut buffer: R = std::ptr::null_mut();
            let failed =
                (a.emit_to_buffer)(self.machine, module, OBJECT_FILE, &mut message, &mut buffer);
            done(module, ctx);
            if failed != 0 {
                let why = take_message(a, message);
                return Err(Refusal(format!(
                    "LLVM emitted no object for {}: {why}",
                    plan.name
                )));
            }
            take_message(a, message);
            let start = (a.buffer_start)(buffer).cast::<u8>();
            let object = std::slice::from_raw_parts(start, (a.buffer_size)(buffer)).to_vec();
            (a.dispose_buffer)(buffer);
            Ok(object)
        }
    }
}

unsafe fn target_machine(a: &Api) -> Result<(R, Vec<u8>), String> {
    unsafe {
        let triple = (a.default_triple)();
        let cpu = (a.host_cpu)();
        let features = (a.host_features)();
        let mut target: R = std::ptr::null_mut();
        let mut message: *mut c_char = std::ptr::null_mut();
        let found = (a.target_from_triple)(triple, &mut target, &mut message) == 0;
        let why = take_message(a, message);
        let machine = if found {
            (a.create_target_machine)(
                target,
                triple,
                cpu,
                features,
                OPT_DEFAULT,
                RELOC_PIC,
                CODE_MODEL_DEFAULT,
            )
        } else {
            std::ptr::null_mut()
        };
        let (mut major, mut minor, mut patch) = (0, 0, 0);
        (a.version)(&mut major, &mut minor, &mut patch);
        let mut identity = EMITTER.to_vec();
        for part in [
            format!("{major}.{minor}.{patch}"),
            take_message(a, triple),
            take_message(a, cpu),
            take_message(a, features),
        ] {
            identity.push(0);
            identity.extend_from_slice(part.as_bytes());
        }
        if !found {
            return Err(format!("libLLVM has no target for this host: {why}"));
        }
        if machine.is_null() {
            return Err("libLLVM made no target machine for this host".into());
        }
        Ok((machine, identity))
    }
}

unsafe fn define_host(a: &Api, jit: R, dylib: R) -> Result<(), String> {
    let addresses = host_addresses(&host());
    let mut pairs: Vec<SymbolPair> = HOST_SYMBOLS
        .iter()
        .zip(addresses)
        .map(|(name, address)| {
            let cname = CString::new(*name).expect("no NUL");
            SymbolPair {
                name: unsafe { (a.mangle)(jit, cname.as_ptr()) },
                symbol: EvaluatedSymbol {
                    address: address as u64,
                    flags: SymbolFlags {
                        generic: EXPORTED_CALLABLE,
                        target: 0,
                    },
                },
            }
        })
        .collect();
    unsafe {
        let unit = (a.absolute)(pairs.as_mut_ptr(), pairs.len());
        error(a, (a.define)(dylib, unit))
    }
}

fn object_path(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{key}.o"))
}

/// The object stored under `key`, when its leading digest matches its bytes.
fn stored(dir: &Path, key: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(object_path(dir, key)).ok()?;
    let (digest, object) = bytes.split_at_checked(32)?;
    (blake3::hash(object).as_bytes() == digest).then(|| object.to_vec())
}

fn store(dir: &Path, key: &str, object: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let partial = dir.join(format!("{key}.{}.partial", std::process::id()));
    let mut bytes = blake3::hash(object).as_bytes().to_vec();
    bytes.extend_from_slice(object);
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, object_path(dir, key))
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

unsafe fn emit(a: &Api, ctx: R, module: R, name: &CStr, plan: &Plan) {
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
        let external = |name: &str, ty: R| {
            let cname = CString::new(name).expect("no NUL");
            (a.add_function)(module, cname.as_ptr(), ty)
        };
        let [constant, truthy, apply, word, caught] = [
            (HOST_SYMBOLS[0], ty2),
            (HOST_SYMBOLS[1], ty2),
            (HOST_SYMBOLS[2], ty4),
            (HOST_SYMBOLS[3], ty2),
            (HOST_SYMBOLS[4], ty2),
        ]
        .map(|(name, ty)| external(name, ty));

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

        let call = |fty: R, callee: R, args: &mut [R], fail: R| -> R {
            let out = (a.call)(
                b,
                fty,
                callee,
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
                    let caught = call(ty2, caught, &mut [frame, k(0)], raised);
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
                |fty: R, callee: R, args: &mut [R]| -> R { call(fty, callee, args, fail) };
            for op in &block.ops {
                match op {
                    Op::Const { to, k: c } => {
                        let out = checked(ty2, constant, &mut [frame, k(*c as i64)]);
                        (a.store)(b, out, slots[*to]);
                    }
                    Op::Word { to, word: at } => {
                        let out = checked(ty2, word, &mut [frame, k(*at as i64)]);
                        (a.store)(b, out, slots[*to]);
                    }
                    Op::Truthy { to, of } => {
                        let h = (a.load)(b, i64t, slots[*of], none);
                        let out = checked(ty2, truthy, &mut [frame, h]);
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
                            apply,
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
