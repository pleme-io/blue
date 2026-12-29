use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use blue_lang_codegen::baseline::{Baseline, Engine, Outcome};
use blue_lang_codegen::zone::{Answer, Arg, Fault, HeaplessJit, Word};
use blue_lang_runtime::observe::{Call, CallObserver, Exit, Reentry};
use tatara_lisp_eval::{EvalError, Value};

use crate::door::Native;

pub(crate) trait Door: CallObserver {
    fn receipt(&self) -> serde_json::Value;
}

pub(crate) fn observer(door: Arc<dyn Door>) -> Arc<dyn CallObserver> {
    door
}

pub(crate) fn of(
    native: Native,
    file: &Path,
    withheld: &std::collections::BTreeSet<blue_lang_waku::Capability>,
) -> Arc<dyn Door> {
    match native {
        Native::Heapless => ZoneDoor::of(Lazy::new(file, HeaplessJit::new)),
        Native::Cranelift => BaselineDoor::of(file, Engine::Cranelift, &CRANELIFT, withheld),
        Native::Llvm => BaselineDoor::of(file, llvm(), &LLVM, withheld),
        Native::Dispatch => BaselineDoor::of(
            file,
            Engine::dispatch(vec![llvm(), Engine::Cranelift]),
            &DISPATCH,
            withheld,
        ),
    }
}

type Build<T> = Box<dyn Fn(Vec<blue_lang_ir::Module>) -> T + Send + Sync>;

/// A door's compiled program, lowered on first use from the file as the run
/// then holds it: a run that formats its file in place does so before the
/// first call, so every site the door reports is a site of the text that ran.
struct Lazy<T> {
    file: PathBuf,
    build: Build<T>,
    cell: OnceLock<Result<T, String>>,
}

impl<T> Lazy<T> {
    fn new(
        file: &Path,
        build: impl Fn(Vec<blue_lang_ir::Module>) -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            file: file.to_path_buf(),
            build: Box::new(build),
            cell: OnceLock::new(),
        }
    }

    fn get(&self) -> &Result<T, String> {
        self.cell.get_or_init(|| {
            let src = std::fs::read_to_string(&self.file)
                .map_err(|e| format!("it could not be read: {e}"))?;
            let loader = blue_lang_pkg::load_path::LoadPath::for_entry(&self.file);
            lowered(&self.file, &src, &loader).map(&self.build)
        })
    }

    fn ready(&self) -> Option<&T> {
        self.get().as_ref().ok()
    }

    fn why_empty(&self) -> Option<&String> {
        self.get().as_ref().err()
    }
}

fn llvm() -> Engine {
    let library = std::env::var_os(LIBLLVM).map(std::path::PathBuf::from);
    let cache = std::env::var_os(CODE_CACHE).map(std::path::PathBuf::from);
    Engine::llvm_cached(library.as_deref(), cache.as_deref())
}

fn lowered(
    file: &Path,
    src: &str,
    loader: &dyn blue_lang_runtime::uses::Loader,
) -> Result<Vec<blue_lang_ir::Module>, String> {
    blue_lang_runtime::pipeline::check_entry(
        blue_lang_runtime::uses::Entry {
            path: Some(file),
            text: src,
        },
        loader,
        None,
        blue_lang_runtime::pipeline::Checking::Program,
    )
    .map_err(|e| format!("it does not check: {e}"))
    .and_then(|checked| {
        if checked.outcome.ok() {
            blue_lang_ir::lower(&checked).map_err(|r| format!("it does not lower: {r}"))
        } else {
            Err("it does not check".to_string())
        }
    })
}

fn receipt(
    door: &str,
    empty: &str,
    engine: &str,
    why_empty: Option<&String>,
    members: Vec<String>,
    answered: usize,
    declined: usize,
) -> serde_json::Value {
    let why = match why_empty {
        Some(why) => format!("{empty} is empty: {why}; every call ran on the walker"),
        None => format!(
            "{answered} calls answered by {engine} over {} admitted functions; {declined} declined to the walker",
            members.len()
        ),
    };
    serde_json::json!({
        "format": "blue-door",
        "version": 1,
        "door": door,
        "why": why,
        "constructs": members,
        "answered": answered,
        "declined": declined,
    })
}

/// The variable naming the libLLVM the `llvm` door loads.
pub(crate) const LIBLLVM: &str = "BLUE_LIBLLVM";

/// The variable naming the directory the `llvm` door keeps its objects in.
pub(crate) const CODE_CACHE: &str = "BLUE_CODE_CACHE";

struct Names {
    door: &'static str,
    empty: &'static str,
    engine: &'static str,
}

const CRANELIFT: Names = Names {
    door: "cranelift",
    empty: "the cranelift baseline",
    engine: "Cranelift-compiled control flow",
};

const LLVM: Names = Names {
    door: "llvm",
    empty: "the llvm baseline",
    engine: "LLVM-compiled control flow",
};

const DISPATCH: Names = Names {
    door: "native",
    empty: "the native dispatch",
    engine: "LLVM-compiled, else Cranelift-compiled, control flow",
};

pub(crate) struct BaselineDoor {
    names: &'static Names,
    jit: Lazy<Baseline>,
    answered: AtomicUsize,
    declined: AtomicUsize,
    declines: std::sync::Mutex<std::collections::BTreeMap<String, usize>>,
}

impl BaselineDoor {
    fn of(
        file: &Path,
        engine: Engine,
        names: &'static Names,
        withheld: &std::collections::BTreeSet<blue_lang_waku::Capability>,
    ) -> Arc<dyn Door> {
        let withheld = withheld.clone();
        let jit = Lazy::new(file, move |modules| {
            Baseline::with(modules, engine.clone()).withholding(withheld.clone())
        });
        Arc::new(Self {
            names,
            jit,
            answered: AtomicUsize::new(0),
            declined: AtomicUsize::new(0),
            declines: std::sync::Mutex::new(std::collections::BTreeMap::new()),
        })
    }
}

impl Door for BaselineDoor {
    fn receipt(&self) -> serde_json::Value {
        let members = self
            .jit
            .ready()
            .map(|j| j.members().iter().cloned().collect())
            .unwrap_or_default();
        let mut out = receipt(
            self.names.door,
            self.names.empty,
            self.names.engine,
            self.jit.why_empty(),
            members,
            self.answered.load(Ordering::Relaxed),
            self.declined.load(Ordering::Relaxed),
        );
        let declines = self.declines.lock().map(|d| d.clone()).unwrap_or_default();
        out["declines"] = serde_json::json!(declines);
        if let Some(objects) = self.jit.ready().and_then(|j| j.engine().objects()) {
            out["objects"] = serde_json::json!({
                "linked": objects.linked,
                "emitted": objects.emitted,
            });
        }
        out
    }
}

impl CallObserver for BaselineDoor {
    fn enter(&self, _: &Call<'_>, _: &[Value]) -> Option<Value> {
        None
    }

    fn enter_reentrant(
        &self,
        call: &Call<'_>,
        args: &[Value],
        reentry: &mut dyn Reentry,
    ) -> Option<Result<Value, EvalError>> {
        let jit = self.jit.ready()?;
        let function = jit.resolve(call.name?)?;
        match jit.call(function, args, reentry) {
            Outcome::Ran(result) => {
                self.answered.fetch_add(1, Ordering::Relaxed);
                Some(result)
            }
            Outcome::Declined(why) => {
                self.declined.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut d) = self.declines.lock() {
                    *d.entry(format!("{function}: {why}")).or_default() += 1;
                }
                None
            }
        }
    }

    fn leave(&self, _: &Call<'_>, _: Exit<'_>) {}
}

thread_local! {
    static FRAMES: std::cell::RefCell<(Vec<bool>, usize)> = const { std::cell::RefCell::new((Vec::new(), 0)) };
}

fn deep() -> bool {
    FRAMES.with(|f| f.borrow().1 > 0)
}

fn push(declined_deep: bool) {
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        f.0.push(declined_deep);
        f.1 += usize::from(declined_deep);
    });
}

fn pop() {
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        if f.0.pop() == Some(true) {
            f.1 -= 1;
        }
    });
}

struct ZoneDoor {
    jit: Lazy<HeaplessJit>,
    answered: AtomicUsize,
    declined: AtomicUsize,
}

impl ZoneDoor {
    fn of(jit: Lazy<HeaplessJit>) -> Arc<dyn Door> {
        Arc::new(Self {
            jit,
            answered: AtomicUsize::new(0),
            declined: AtomicUsize::new(0),
        })
    }
}

impl Door for ZoneDoor {
    fn receipt(&self) -> serde_json::Value {
        let members = self
            .jit
            .ready()
            .map(|j| j.zone().members.iter().cloned().collect())
            .unwrap_or_default();
        let mut out = receipt(
            "heapless",
            "the heapless zone",
            "Cranelift-compiled heapless code",
            self.jit.why_empty(),
            members,
            self.answered.load(Ordering::Relaxed),
            self.declined.load(Ordering::Relaxed),
        );
        let outside: std::collections::BTreeMap<&String, Vec<String>> = self
            .jit
            .ready()
            .map(|j| &j.zone().refused)
            .into_iter()
            .flatten()
            .map(|(name, why)| (name, why.iter().map(ToString::to_string).collect()))
            .collect();
        out["outside"] = serde_json::json!(outside);
        out
    }
}

fn arg(v: &Value) -> Option<Arg<'_>> {
    match v {
        Value::Int(i) => Some(Arg::Word(Word::Int(*i))),
        Value::Bool(b) => Some(Arg::Word(Word::Bool(*b))),
        Value::Nil => Some(Arg::Word(Word::Nil)),
        Value::Str(t) => Some(Arg::Text(t)),
        _ => None,
    }
}

fn value(w: Word) -> Value {
    match w {
        Word::Int(i) => Value::Int(i),
        Word::Bool(b) => Value::Bool(b),
        Word::Nil => Value::Nil,
        Word::Char(c) => Value::Str(c.to_string().into()),
    }
}

impl CallObserver for ZoneDoor {
    fn enter(&self, call: &Call<'_>, args: &[Value]) -> Option<Value> {
        let answer = if deep() {
            None
        } else {
            self.jit.ready().and_then(|jit| {
                let function = jit.resolve(call.name?)?;
                let args = args.iter().map(arg).collect::<Option<Vec<_>>>()?;
                Some(jit.call_with(function, &args))
            })
        };
        match answer {
            Some(Answer::Native(w)) => {
                self.answered.fetch_add(1, Ordering::Relaxed);
                push(false);
                Some(value(w))
            }
            Some(Answer::Declined(fault)) => {
                self.declined.fetch_add(1, Ordering::Relaxed);
                push(fault == Fault::Depth);
                None
            }
            Some(Answer::Refused(_)) => {
                self.declined.fetch_add(1, Ordering::Relaxed);
                push(false);
                None
            }
            None => {
                push(false);
                None
            }
        }
    }

    fn leave(&self, _: &Call<'_>, _: Exit<'_>) {
        pop();
    }
}
