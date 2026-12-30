use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use tatara_lisp::Span;
use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Value};

use super::{env_pairs, split_cmd};
use crate::handles::Counted;
use crate::options::{bad_option, field};

pub struct Pipe {
    end: Mutex<Option<Arc<File>>>,
    counted: Counted,
}

impl Pipe {
    fn opened(fd: OwnedFd) -> std::io::Result<Value> {
        let raw = fd.as_raw_fd();
        let set = unsafe {
            let flags = libc::fcntl(raw, libc::F_GETFL);
            flags >= 0 && libc::fcntl(raw, libc::F_SETFL, flags | libc::O_NONBLOCK) == 0
        };
        if !set {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Value::Foreign(Arc::new(Pipe {
            end: Mutex::new(Some(Arc::new(File::from(fd)))),
            counted: Counted::opened(),
        })))
    }

    pub fn end(&self) -> Option<Arc<File>> {
        self.end
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.end().map_or(Ok(0), |f| (&*f).read(buf))
    }

    pub fn write(&self, bytes: &[u8]) -> Option<std::io::Result<usize>> {
        self.end().map(|f| (&*f).write(bytes))
    }

    pub fn close(&self) {
        self.end
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.counted.close();
    }
}

pub fn pipe_of(v: &Value) -> Option<Arc<Pipe>> {
    match v {
        Value::Foreign(any) => Arc::downcast::<Pipe>(any.clone()).ok(),
        _ => None,
    }
}

struct Running {
    child: std::process::Child,
    ended: Option<ExitStatus>,
}

struct Child {
    held: Mutex<Running>,
    _counted: Counted,
}

impl Drop for Child {
    fn drop(&mut self) {
        let r = self.held.get_mut().unwrap_or_else(PoisonError::into_inner);
        if r.ended.is_none() && !matches!(r.child.try_wait(), Ok(Some(_))) {
            let _ = blue_lang_proc::group::end(r.child.id());
            let _ = r.child.kill();
            let _ = r.child.wait();
        }
    }
}

fn row(name: &str, v: Value) -> Value {
    Value::list(vec![Value::Keyword(Arc::from(name)), v])
}

const OPEN: &str = "exec_open";

struct Asked {
    command: Command,
    merged: bool,
}

fn asked(args: &[Value], span: Span) -> Result<Asked, EvalError> {
    let (opts, words) = match args {
        [opts @ Value::Map(_), words @ ..] => (Some(opts), words),
        words => (None, words),
    };
    let (cmd, rest) = split_cmd(words, OPEN, span)?;
    let mut c = Command::new(&*cmd);
    c.args(rest.iter().map(|s| s.as_ref()));
    let opt = |name: &str| opts.and_then(|o| field(o, name));
    match opt("dir") {
        None | Some(Value::Nil) => {}
        Some(Value::Str(dir)) => {
            c.current_dir(&**dir);
        }
        Some(other) => {
            return Err(bad_option(
                OPEN,
                format!("dir: is a path, got {}", other.type_name()),
                span,
            ));
        }
    }
    let set = |name: &str| match opt(name) {
        None | Some(Value::Nil | Value::Bool(false)) => Ok(false),
        Some(Value::Bool(true)) => Ok(true),
        Some(other) => Err(bad_option(
            OPEN,
            format!("{name}: is true or false, got {}", other.type_name()),
            span,
        )),
    };
    if set("alone")? {
        c.env_clear();
    }
    if let Some(env) = opt("env") {
        for (k, v) in env_pairs(env, OPEN, span)? {
            c.env(&*k, &*v);
        }
    }
    Ok(Asked {
        command: c,
        merged: set("merged")?,
    })
}

fn open(asked: Asked) -> std::io::Result<Value> {
    let mut c = asked.command;
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut both = None;
    if asked.merged {
        let (reads, writes) = std::io::pipe()?;
        c.stdout(writes.try_clone()?).stderr(writes);
        both = Some(OwnedFd::from(reads));
    }
    let mut child = c.spawn()?;
    drop(c);
    let pid = Value::Int(i64::from(child.id()));
    let ends = [
        ("stdin", child.stdin.take().map(OwnedFd::from)),
        ("stdout", child.stdout.take().map(OwnedFd::from).or(both)),
        ("stderr", child.stderr.take().map(OwnedFd::from)),
    ];
    let mut out = vec![
        row(
            "child",
            Value::Foreign(Arc::new(Child {
                held: Mutex::new(Running { child, ended: None }),
                _counted: Counted::opened(),
            })),
        ),
        row("pid", pid),
    ];
    for (name, end) in ends {
        out.push(row(name, end.map_or(Ok(Value::Nil), Pipe::opened)?));
    }
    Ok(Value::list(out))
}

fn ended(c: &Child) -> std::io::Result<Value> {
    let mut r = c.held.lock().unwrap_or_else(PoisonError::into_inner);
    if r.ended.is_none() {
        r.ended = r.child.try_wait()?;
    }
    Ok(r.ended.map_or(Value::Nil, |st| {
        Value::list(vec![
            row("status", Value::Int(i64::from(st.code().unwrap_or(-1)))),
            row(
                "signal",
                st.signal().map_or(Value::Nil, |n| Value::Int(i64::from(n))),
            ),
        ])
    }))
}

pub fn install<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        OPEN,
        Arity::AtLeast(1),
        |args: &[Value], _h: &mut H, span| {
            open(asked(args, span)?).map_err(|e| EvalError::native_fn(OPEN, e.to_string(), span))
        },
    );
    interp.register_fn(
        "exec_ended",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let child = match &args[0] {
                Value::Foreign(any) => Arc::downcast::<Child>(any.clone()).ok(),
                _ => None,
            }
            .ok_or_else(|| {
                EvalError::native_fn(
                    "exec_ended",
                    format!(
                        "expected the child of exec_open, got {}",
                        args[0].type_name()
                    ),
                    span,
                )
            })?;
            ended(&child).map_err(|e| EvalError::native_fn("exec_ended", e.to_string(), span))
        },
    );
}
