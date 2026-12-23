use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use blue_lang_codegen::zone::{Answer, Fault, HeaplessJit, Word};
use blue_lang_runtime::observe::{Call, CallObserver, Exit};
use tatara_lisp_eval::Value;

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

pub(crate) struct ZoneDoor {
    jit: Option<HeaplessJit>,
    why_empty: Option<String>,
    answered: AtomicUsize,
    declined: AtomicUsize,
}

impl ZoneDoor {
    pub(crate) fn of(
        file: &Path,
        src: &str,
        loader: &dyn blue_lang_runtime::uses::Loader,
    ) -> Arc<Self> {
        let lowered = blue_lang_runtime::pipeline::check_entry(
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
        });
        let (jit, why_empty) = match lowered {
            Ok(modules) => (Some(HeaplessJit::new(modules)), None),
            Err(why) => (None, Some(why)),
        };
        Arc::new(Self {
            jit,
            why_empty,
            answered: AtomicUsize::new(0),
            declined: AtomicUsize::new(0),
        })
    }

    pub(crate) fn receipt(&self) -> serde_json::Value {
        let members: Vec<String> = self
            .jit
            .as_ref()
            .map(|j| j.zone().members.iter().cloned().collect())
            .unwrap_or_default();
        let answered = self.answered.load(Ordering::Relaxed);
        let declined = self.declined.load(Ordering::Relaxed);
        let why = match &self.why_empty {
            Some(why) => format!("the heapless zone is empty: {why}; every call ran on the walker"),
            None => format!(
                "{answered} calls answered by Cranelift-compiled heapless code over {} admitted functions; {declined} declined to the walker",
                members.len()
            ),
        };
        serde_json::json!({
            "format": "blue-door",
            "version": 1,
            "door": "heapless",
            "why": why,
            "constructs": members,
            "answered": answered,
            "declined": declined,
        })
    }
}

fn word(v: &Value) -> Option<Word> {
    match v {
        Value::Int(i) => Some(Word::Int(*i)),
        Value::Bool(b) => Some(Word::Bool(*b)),
        Value::Nil => Some(Word::Nil),
        _ => None,
    }
}

fn value(w: Word) -> Value {
    match w {
        Word::Int(i) => Value::Int(i),
        Word::Bool(b) => Value::Bool(b),
        Word::Nil => Value::Nil,
    }
}

impl CallObserver for ZoneDoor {
    fn enter(&self, call: &Call<'_>, args: &[Value]) -> Option<Value> {
        let answer = if deep() {
            None
        } else {
            self.jit.as_ref().and_then(|jit| {
                let function = jit.resolve(call.name?)?;
                let words = args.iter().map(word).collect::<Option<Vec<_>>>()?;
                Some(jit.call(function, &words))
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
