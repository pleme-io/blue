//! Host-side system primitives — process, filesystem, environment, clock.
//!
//! This is the one part of the runtime that **cannot** be part of the
//! `wasm32-unknown-unknown` build: every primitive here is a host import —
//! a process to fork, a file to open, a clock to read. It is therefore gated
//! behind the `sys` cargo feature, OFF by default, and only `blue-lang-cli`
//! turns it on. The wasm consumer keeps its zero-host-import surface by
//! construction, not by luck.
//!
//! Names are snake_case. blue's identifiers cannot carry `-` (it is an
//! operator), so the substrate's `exec-capture` is spelled `exec_capture`
//! here — see `bidamas/AUTHORING.md`.
//!
//! ```text
//! exec_capture(cmd, arg…)    → ((:status N) (:stdout "…") (:stderr "…"))
//! exec_check(cmd, arg…)      → exit code (streams to parent)
//! exec_ok?(cmd, arg…)        → bool; true iff exit code is 0
//! exec_into(env, cmd, arg…)  → replaces this process; returns only on failure
//! sh_exec(script)            → capture form; script through `sh -c`
//! exec_with_stdin(payload, cmd, arg…) → capture form
//! exec_exchange(bytes, n, ms, cmd, arg…) → capture form, stdout as a list of bytes
//! exec_with_env(pairs, cmd, arg…)    → capture form
//! exec_within(ms, cmd, arg…) → capture form plus (:timed_out B); the child's process group ends at ms
//!
//! read_file(path)            → contents as a string
//! write_file(path, contents) → nil
//! append_file(path, contents)→ nil
//! file_size(path)            → bytes
//! file_mtime_ms(path)        → unix milliseconds of last modification
//! is_dir?(path)              → bool
//! is_file?(path)             → bool
//! path_exists(path)          → bool
//! glob(pattern)              → list of matching paths
//! walk_dir(path)             → flat list of every file under path
//! ls(path)                   → list of entries directly inside path
//! mkdir(path) / mkdir_p(path)→ nil
//! rm(path) / rm_rf(path)     → nil
//! path_join(a, b…) / path_basename / path_dirname / path_extension / cwd
//!
//! getenv(name[, default])    → string or nil (or default)
//! env_required(name)         → string, or raises
//! argv()                     → list of strings
//! argv_get(n[, default])     → nth arg, or nil (or default)
//!
//! now() / now_ms() / now_ns()→ unix time in the named unit
//! now_rfc3339()              → "1970-01-01T00:00:00Z"
//! sleep(secs) / sleep_ms(ms) → nil, blocks
//! elapsed_since(start_ns)    → ns since start (from `now_ns`)
//! ```
//!
//! NATS and HTTP are installed here too, from [`crate::net`], the Flash
//! and Tide channels of the dual-pulse wire, from [`crate::wire`], the
//! threshold signing words, from [`crate::threshold`], the append-only
//! log words, from [`crate::storage`], the audio words, from
//! [`crate::audio`], and the canvas words, from [`crate::display`].

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Value};

/// Install blue's host-side system surface. Only reachable when the `sys`
/// cargo feature is on; the wasm consumer never enables it.
pub fn install_sys_stdlib<H: 'static>(interp: &mut Interpreter<H>) {
    install_process(interp);
    install_fs(interp);
    install_env(interp);
    install_terminal(interp);
    install_clock(interp);
    crate::net::install_net(interp);
    crate::entropy::install_entropy(interp);
    crate::wire::install_wire(interp);
    #[cfg(feature = "threshold")]
    crate::threshold::install_threshold(interp);
    #[cfg(not(feature = "threshold"))]
    install_absent(interp, THRESHOLD_WORDS, "threshold", "blue-threshold");
    #[cfg(feature = "storage-append")]
    crate::storage::install_storage(interp);
    #[cfg(feature = "kernel")]
    crate::kernel::install_kernel(interp);
    #[cfg(feature = "senses")]
    crate::audio::install_audio(interp);
    #[cfg(feature = "senses")]
    crate::display::install_display(interp);
}

pub const THRESHOLD_WORDS: &[(&str, usize)] = &[
    ("threshold_deal", 2),
    ("threshold_dkg_start", 3),
    ("threshold_dkg_exchange", 2),
    ("threshold_dkg_finish", 3),
    ("threshold_commit", 2),
    ("threshold_sign", 4),
    ("threshold_aggregate", 4),
    ("threshold_share_export", 1),
    ("threshold_share_import", 1),
];

#[cfg(not(feature = "threshold"))]
fn install_absent<H: 'static>(
    interp: &mut Interpreter<H>,
    words: &'static [(&'static str, usize)],
    feature: &'static str,
    host: &'static str,
) {
    for &(name, arity) in words {
        interp.register_fn(
            name,
            Arity::Exact(arity),
            move |_: &[Value], _h: &mut H, span| {
                Err(crate::errors::raise_kind(
                    "refused",
                    format!("{name}: this blue is built without `{feature}`; {host} carries it"),
                    span,
                ))
            },
        );
    }
}

// ── process ──────────────────────────────────────────────────────────────

fn install_process<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "exec_check",
        Arity::AtLeast(1),
        |args: &[Value], _h: &mut H, span| {
            let (cmd, rest) = split_cmd(args, "exec_check", span)?;
            let status = Command::new(&*cmd)
                .args(rest.iter().map(|s| s.as_ref()))
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()
                .map_err(|e| EvalError::native_fn("exec_check", e.to_string(), span))?;
            Ok(Value::Int(status.code().unwrap_or(-1) as i64))
        },
    );

    interp.register_fn(
        "exec_ok?",
        Arity::AtLeast(1),
        |args: &[Value], _h: &mut H, span| {
            let (cmd, rest) = split_cmd(args, "exec_ok?", span)?;
            let status = Command::new(&*cmd)
                .args(rest.iter().map(|s| s.as_ref()))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| EvalError::native_fn("exec_ok?", e.to_string(), span))?;
            Ok(Value::Bool(status.success()))
        },
    );

    interp.register_fn(
        "exit_with",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            use std::io::Write;
            let code = arg_int(&args[0], "exit_with", span)?;
            let code = i32::try_from(code).map_err(|_| {
                EvalError::native_fn(
                    "exit_with",
                    format!("{code} is not a process exit status"),
                    span,
                )
            })?;
            let _ = std::io::stdout().flush();
            let _ = std::io::stderr().flush();
            crate::scratch::release_all();
            std::process::exit(code)
        },
    );

    interp.register_fn(
        "exec_capture",
        Arity::AtLeast(1),
        |args: &[Value], _h: &mut H, span| {
            let (cmd, rest) = split_cmd(args, "exec_capture", span)?;
            let out = Command::new(&*cmd)
                .args(rest.iter().map(|s| s.as_ref()))
                .stdin(Stdio::null())
                .output()
                .map_err(|e| EvalError::native_fn("exec_capture", e.to_string(), span))?;
            Ok(capture_result(&out))
        },
    );

    interp.register_fn(
        "exec_with_stdin",
        Arity::AtLeast(2),
        |args: &[Value], _h: &mut H, span| {
            use std::io::Write;
            let payload = arg_str(&args[0], "exec_with_stdin", span)?;
            let (cmd, rest) = split_cmd(&args[1..], "exec_with_stdin", span)?;
            let mut child = Command::new(&*cmd)
                .args(rest.iter().map(|s| s.as_ref()))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| EvalError::native_fn("exec_with_stdin", e.to_string(), span))?;
            // `take()` so the pipe is dropped before we wait — a tool reading
            // stdin to EOF deadlocks otherwise.
            if let Some(mut sink) = child.stdin.take() {
                sink.write_all(payload.as_bytes())
                    .map_err(|e| EvalError::native_fn("exec_with_stdin", e.to_string(), span))?;
            }
            let out = child
                .wait_with_output()
                .map_err(|e| EvalError::native_fn("exec_with_stdin", e.to_string(), span))?;
            Ok(capture_result(&out))
        },
    );

    interp.register_fn(
        "exec_exchange",
        Arity::AtLeast(4),
        |args: &[Value], _h: &mut H, span| {
            let payload = arg_bytes(&args[0], "exec_exchange", span)?;
            let want =
                usize::try_from(arg_int(&args[1], "exec_exchange", span)?).map_err(|_| {
                    EvalError::native_fn(
                        "exec_exchange",
                        "the reply length must not be negative",
                        span,
                    )
                })?;
            let wait_ms =
                u64::try_from(arg_int(&args[2], "exec_exchange", span)?).map_err(|_| {
                    EvalError::native_fn("exec_exchange", "the deadline must not be negative", span)
                })?;
            let (cmd, rest) = split_cmd(&args[3..], "exec_exchange", span)?;
            exchange(
                &payload,
                want,
                std::time::Duration::from_millis(wait_ms),
                &cmd,
                &rest,
            )
            .map_err(|e| EvalError::native_fn("exec_exchange", e.to_string(), span))
        },
    );

    interp.register_fn(
        "exec_within",
        Arity::AtLeast(2),
        |args: &[Value], _h: &mut H, span| {
            let wait_ms = u64::try_from(arg_int(&args[0], "exec_within", span)?).map_err(|_| {
                EvalError::native_fn("exec_within", "the deadline must not be negative", span)
            })?;
            let (cmd, rest) = split_cmd(&args[1..], "exec_within", span)?;
            within(std::time::Duration::from_millis(wait_ms), &cmd, &rest)
                .map_err(|e| EvalError::native_fn("exec_within", e.to_string(), span))
        },
    );

    interp.register_fn(
        "exec_with_env",
        Arity::AtLeast(2),
        |args: &[Value], _h: &mut H, span| {
            let pairs = env_pairs(&args[0], "exec_with_env", span)?;
            let (cmd, rest) = split_cmd(&args[1..], "exec_with_env", span)?;
            let mut c = Command::new(&*cmd);
            c.args(rest.iter().map(|s| s.as_ref()))
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            for (k, v) in &pairs {
                c.env(k.as_ref(), v.as_ref());
            }
            let out = c
                .output()
                .map_err(|e| EvalError::native_fn("exec_with_env", e.to_string(), span))?;
            Ok(capture_result(&out))
        },
    );

    interp.register_fn(
        "exec_into",
        Arity::AtLeast(2),
        |args: &[Value], _h: &mut H, span| {
            let pairs = env_pairs(&args[0], "exec_into", span)?;
            let (cmd, rest) = split_cmd(&args[1..], "exec_into", span)?;
            let mut c = Command::new(&*cmd);
            c.args(rest.iter().map(|s| s.as_ref()));
            for (k, v) in &pairs {
                c.env(k.as_ref(), v.as_ref());
            }
            Err(EvalError::native_fn(
                "exec_into",
                format!("{cmd}: {}", replace_process(&mut c)),
                span,
            ))
        },
    );

    interp.register_fn(
        "sh_exec",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let script = arg_str(&args[0], "sh_exec", span)?;
            let out = Command::new("sh")
                .arg("-c")
                .arg(&*script)
                .stdin(Stdio::null())
                .output()
                .map_err(|e| EvalError::native_fn("sh_exec", e.to_string(), span))?;
            Ok(capture_result(&out))
        },
    );
}

fn split_cmd(
    args: &[Value],
    fname: &'static str,
    span: tatara_lisp::Span,
) -> Result<(Arc<str>, Vec<Arc<str>>), EvalError> {
    let mut it = args.iter();
    let cmd = arg_str(
        it.next()
            .ok_or_else(|| EvalError::native_fn(fname, "expected at least 1 argument", span))?,
        fname,
        span,
    )?;
    let rest = it
        .map(|v| arg_str(v, fname, span))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((cmd, rest))
}

/// Read an alist of `(KEY VALUE)` string pairs. Rejects a malformed entry
/// rather than skipping it — a silently-dropped pair would run the child
/// WITHOUT the credential and report success.
fn env_pairs(
    v: &Value,
    fname: &'static str,
    span: tatara_lisp::Span,
) -> Result<Vec<(Arc<str>, Arc<str>)>, EvalError> {
    let items = match v {
        Value::List(items) => items,
        _ => {
            return Err(EvalError::native_fn(
                fname,
                "first argument must be an alist of (KEY VALUE) pairs",
                span,
            ));
        }
    };
    let mut out = Vec::with_capacity(items.len());
    for it in items.iter() {
        match it {
            Value::List(kv) if kv.len() == 2 => {
                out.push((arg_str(&kv[0], fname, span)?, arg_str(&kv[1], fname, span)?));
            }
            _ => {
                return Err(EvalError::native_fn(
                    fname,
                    "each env entry must be a 2-element (KEY VALUE) list",
                    span,
                ));
            }
        }
    }
    Ok(out)
}

#[cfg(unix)]
fn replace_process(c: &mut Command) -> String {
    use std::os::unix::process::CommandExt;
    c.exec().to_string()
}

#[cfg(not(unix))]
fn replace_process(_c: &mut Command) -> String {
    String::from("this target has no process to replace (a WASI component has no exec)")
}

fn capture_result(out: &std::process::Output) -> Value {
    Value::list(vec![
        Value::list(vec![
            Value::Keyword(Arc::from("status")),
            Value::Int(out.status.code().unwrap_or(-1) as i64),
        ]),
        Value::list(vec![
            Value::Keyword(Arc::from("stdout")),
            Value::Str(Arc::from(String::from_utf8_lossy(&out.stdout).as_ref())),
        ]),
        Value::list(vec![
            Value::Keyword(Arc::from("stderr")),
            Value::Str(Arc::from(String::from_utf8_lossy(&out.stderr).as_ref())),
        ]),
    ])
}

fn within(wait: std::time::Duration, cmd: &str, rest: &[Arc<str>]) -> std::io::Result<Value> {
    use std::io::Read;
    let mut c = Command::new(cmd);
    c.args(rest.iter().map(|s| s.as_ref()))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    let mut child = c.spawn()?;
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut text);
            }
            let _ = tx.send(text);
        });
        rx
    };
    let out = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let deadline = std::time::Instant::now() + wait;
    let (status, passed) = loop {
        if let Some(st) = child.try_wait()? {
            break (st.code().unwrap_or(-1), false);
        }
        if std::time::Instant::now() >= deadline {
            let _ = blue_lang_proc::group::end(child.id());
            let _ = child.kill();
            let _ = child.wait();
            break (-1, true);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let grace = std::time::Duration::from_secs(2);
    let read = |rx: std::sync::mpsc::Receiver<Vec<u8>>| {
        let got = if passed {
            rx.recv_timeout(grace).unwrap_or_default()
        } else {
            rx.recv().unwrap_or_default()
        };
        Value::Str(Arc::from(String::from_utf8_lossy(&got).as_ref()))
    };
    Ok(Value::list(vec![
        Value::list(vec![
            Value::Keyword(Arc::from("status")),
            Value::Int(i64::from(status)),
        ]),
        Value::list(vec![Value::Keyword(Arc::from("stdout")), read(out)]),
        Value::list(vec![Value::Keyword(Arc::from("stderr")), read(err)]),
        Value::list(vec![
            Value::Keyword(Arc::from("timed_out")),
            Value::Bool(passed),
        ]),
    ]))
}

fn exchange(
    payload: &[u8],
    want: usize,
    wait: std::time::Duration,
    cmd: &str,
    rest: &[Arc<str>],
) -> std::io::Result<Value> {
    use std::io::{Read, Write};
    let mut child = Command::new(cmd)
        .args(rest.iter().map(|s| s.as_ref()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut sink = child.stdin.take();
    if let Some(s) = sink.as_mut() {
        if let Err(e) = s.write_all(payload).and_then(|()| s.flush()) {
            if e.kind() != std::io::ErrorKind::BrokenPipe {
                return Err(e);
            }
        }
    }
    let (tx, rx) = std::sync::mpsc::channel::<Option<Vec<u8>>>();
    let mut stdout = child.stdout.take();
    std::thread::spawn(move || {
        let Some(out) = stdout.as_mut() else {
            let _ = tx.send(None);
            return;
        };
        let mut buf = [0u8; 4096];
        loop {
            match out.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let _ = tx.send(None);
                    return;
                }
                Ok(n) => {
                    if tx.send(Some(buf[..n].to_vec())).is_err() {
                        return;
                    }
                }
            }
        }
    });
    let mut stderr = child.stderr.take();
    let err_reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        if let Some(e) = stderr.as_mut() {
            let _ = e.read_to_end(&mut text);
        }
        text
    });
    let deadline = std::time::Instant::now() + wait;
    let mut got = Vec::new();
    while got.len() < want {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match rx.recv_timeout(left) {
            Ok(Some(chunk)) => got.extend(chunk),
            Ok(None) | Err(_) => break,
        }
    }
    drop(sink);
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st.code().unwrap_or(-1);
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break -1;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let err = err_reader.join().unwrap_or_default();
    Ok(Value::list(vec![
        Value::list(vec![
            Value::Keyword(Arc::from("status")),
            Value::Int(i64::from(status)),
        ]),
        Value::list(vec![
            Value::Keyword(Arc::from("stdout")),
            Value::list(
                got.iter()
                    .map(|b| Value::Int(i64::from(*b)))
                    .collect::<Vec<_>>(),
            ),
        ]),
        Value::list(vec![
            Value::Keyword(Arc::from("stderr")),
            Value::Str(Arc::from(String::from_utf8_lossy(&err).as_ref())),
        ]),
    ]))
}

fn arg_bytes(
    v: &Value,
    fname: &'static str,
    span: tatara_lisp::Span,
) -> Result<Vec<u8>, EvalError> {
    let Value::List(items) = v else {
        return Err(EvalError::native_fn(
            fname,
            format!(
                "expected a list of bytes (Ints 0..=255), got {}",
                v.type_name()
            ),
            span,
        ));
    };
    items
        .iter()
        .map(|it| match it {
            Value::Int(n) => u8::try_from(*n).map_err(|_| {
                EvalError::native_fn(fname, format!("{n} is not a byte (0..=255)"), span)
            }),
            other => Err(EvalError::native_fn(
                fname,
                format!("expected a byte (Int 0..=255), got {}", other.type_name()),
                span,
            )),
        })
        .collect()
}

static WRITE_ROOTS: std::sync::RwLock<Option<Vec<std::path::PathBuf>>> =
    std::sync::RwLock::new(None);

pub fn confine_writes(roots: Option<Vec<std::path::PathBuf>>) {
    let roots = roots.map(|rs| rs.iter().map(|r| resolved(r)).collect());
    if let Ok(mut w) = WRITE_ROOTS.write() {
        *w = roots;
    }
}

#[must_use]
pub fn write_roots() -> Option<Vec<std::path::PathBuf>> {
    WRITE_ROOTS.read().ok().and_then(|r| r.clone())
}

fn resolved(path: &std::path::Path) -> std::path::PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut normal = std::path::PathBuf::new();
    for c in absolute.components() {
        match c {
            std::path::Component::ParentDir => {
                normal.pop();
            }
            std::path::Component::CurDir => {}
            other => normal.push(other),
        }
    }
    let mut existing = normal.clone();
    let mut rest = Vec::new();
    while !existing.exists() {
        match (
            existing.file_name().map(std::ffi::OsStr::to_os_string),
            existing.parent(),
        ) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent.to_path_buf();
            }
            _ => return normal,
        }
    }
    let mut out = existing.canonicalize().unwrap_or(existing);
    for name in rest.into_iter().rev() {
        out.push(name);
    }
    out
}

pub(crate) fn writable(
    path: &str,
    name: &'static str,
    span: tatara_lisp::Span,
) -> Result<(), EvalError> {
    let Some(roots) = write_roots() else {
        return Ok(());
    };
    if matches!(path, "/dev/null" | "/dev/stdout" | "/dev/stderr") {
        return Ok(());
    }
    let at = resolved(std::path::Path::new(path));
    if roots.iter().any(|r| at.starts_with(r)) {
        return Ok(());
    }
    let shown: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
    Err(EvalError::native_fn(
        name,
        format!(
            "{path}: refused, this run writes only under {} (blue test is hermetic; BLUE_TEST_WRITES=anywhere turns the confinement off)",
            shown.join(", ")
        ),
        span,
    ))
}

// ── filesystem ───────────────────────────────────────────────────────────

fn install_fs<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "read_file",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "read_file", span)?;
            let contents = std::fs::read_to_string(&*path)
                .map_err(|e| EvalError::native_fn("read_file", format!("{path}: {e}"), span))?;
            Ok(Value::Str(Arc::from(contents)))
        },
    );

    interp.register_fn(
        "read_bytes",
        Arity::Range(1, 3),
        |args: &[Value], _h: &mut H, span| {
            use std::io::{Read, Seek, SeekFrom};
            const W: &str = "read_bytes";
            let path = arg_str(&args[0], W, span)?;
            let fail = |e: std::io::Error| EvalError::native_fn(W, format!("{path}: {e}"), span);
            let window = match args {
                [_] => None,
                [_, offset, length] => {
                    let bound = |v: &Value| {
                        u64::try_from(arg_int(v, W, span)?).map_err(|_| {
                            EvalError::native_fn(
                                W,
                                String::from("an offset or length is not negative"),
                                span,
                            )
                        })
                    };
                    Some((bound(offset)?, bound(length)?))
                }
                _ => {
                    return Err(EvalError::native_fn(
                        W,
                        String::from("takes a path, or a path, an offset and a length"),
                        span,
                    ));
                }
            };
            let bytes = match window {
                None => std::fs::read(&*path).map_err(fail)?,
                Some((offset, length)) => {
                    let mut file = std::fs::File::open(&*path).map_err(fail)?;
                    file.seek(SeekFrom::Start(offset)).map_err(fail)?;
                    let mut out = Vec::new();
                    file.take(length).read_to_end(&mut out).map_err(fail)?;
                    out
                }
            };
            Ok(Value::list(bytes.iter().map(|b| Value::Int(i64::from(*b)))))
        },
    );

    interp.register_fn(
        "read_line_stdin",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, span| {
            use std::io::BufRead;
            if let Some(held) = stdin_overlay_line() {
                return Ok(held.map_or(Value::Nil, |t| Value::Str(Arc::from(t))));
            }
            let mut line = String::new();
            let n = std::io::stdin()
                .lock()
                .read_line(&mut line)
                .map_err(|e| EvalError::native_fn("read_line_stdin", format!("{e}"), span))?;
            if n == 0 {
                Ok(Value::Nil)
            } else {
                while line.ends_with('\n') || line.ends_with('\r') {
                    line.pop();
                }
                Ok(Value::Str(Arc::from(line)))
            }
        },
    );

    interp.register_fn(
        "read_u32s",
        Arity::Exact(3),
        |args: &[Value], _h: &mut H, span| {
            use std::io::{Read, Seek, SeekFrom};
            const W: &str = "read_u32s";
            let path = arg_str(&args[0], W, span)?;
            let fail = |e: std::io::Error| EvalError::native_fn(W, format!("{path}: {e}"), span);
            let bound = |v: &Value| {
                u64::try_from(arg_int(v, W, span)?).map_err(|_| {
                    EvalError::native_fn(
                        W,
                        String::from("an offset or count is not negative"),
                        span,
                    )
                })
            };
            let offset = bound(&args[1])?;
            let count = bound(&args[2])?;
            let mut file = std::fs::File::open(&*path).map_err(fail)?;
            file.seek(SeekFrom::Start(offset)).map_err(fail)?;
            let mut raw = Vec::new();
            file.take(count.saturating_mul(4))
                .read_to_end(&mut raw)
                .map_err(fail)?;
            Ok(Value::list(raw.chunks_exact(4).map(|w| {
                Value::Int(i64::from(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
            })))
        },
    );

    interp.register_fn(
        "write_bytes",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            const W: &str = "write_bytes";
            let path = arg_str(&args[0], W, span)?;
            writable(&path, W, span)?;
            let bytes = crate::crypto::message_bytes(&args[1])
                .map_err(|e| EvalError::native_fn(W, e.to_string(), span))?;
            std::fs::write(&*path, bytes)
                .map_err(|e| EvalError::native_fn(W, format!("{path}: {e}"), span))?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "write_file",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "write_file", span)?;
            writable(&path, "write_file", span)?;
            let contents = arg_str(&args[1], "write_file", span)?;
            std::fs::write(&*path, contents.as_bytes())
                .map_err(|e| EvalError::native_fn("write_file", format!("{path}: {e}"), span))?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "write_program",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "write_program", span)?;
            writable(&path, "write_program", span)?;
            let source = arg_str(&args[1], "write_program", span)?;
            let canonical = blue_lang_fmt::format_source_lossless(&source).map_err(|e| {
                EvalError::native_fn(
                    "write_program",
                    format!("{path}: the program does not parse: {e}"),
                    span,
                )
            })?;
            std::fs::write(&*path, canonical.as_bytes())
                .map_err(|e| EvalError::native_fn("write_program", format!("{path}: {e}"), span))?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "append_file",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            use std::io::Write;
            let path = arg_str(&args[0], "append_file", span)?;
            writable(&path, "append_file", span)?;
            let contents = arg_str(&args[1], "append_file", span)?;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&*path)
                .map_err(|e| EvalError::native_fn("append_file", format!("{path}: {e}"), span))?;
            f.write_all(contents.as_bytes())
                .map_err(|e| EvalError::native_fn("append_file", format!("{path}: {e}"), span))?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "file_size",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "file_size", span)?;
            let meta = std::fs::metadata(&*path)
                .map_err(|e| EvalError::native_fn("file_size", format!("{path}: {e}"), span))?;
            Ok(Value::Int(meta.len() as i64))
        },
    );

    interp.register_fn(
        "file_mtime_ms",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "file_mtime_ms", span)?;
            let meta = std::fs::metadata(&*path)
                .map_err(|e| EvalError::native_fn("file_mtime_ms", format!("{path}: {e}"), span))?;
            let mtime = meta
                .modified()
                .map_err(|e| EvalError::native_fn("file_mtime_ms", format!("{path}: {e}"), span))?;
            let ms = mtime
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            Ok(Value::Int(ms))
        },
    );

    interp.register_fn(
        "is_dir?",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "is_dir?", span)?;
            Ok(Value::Bool(Path::new(&*path).is_dir()))
        },
    );

    interp.register_fn(
        "is_file?",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "is_file?", span)?;
            Ok(Value::Bool(Path::new(&*path).is_file()))
        },
    );

    interp.register_fn(
        "path_exists",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "path_exists", span)?;
            Ok(Value::Bool(Path::new(&*path).exists()))
        },
    );

    interp.register_fn(
        "glob",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let pattern = arg_str(&args[0], "glob", span)?;
            let entries =
                simple_glob(&pattern).map_err(|e| EvalError::native_fn("glob", e, span))?;
            Ok(Value::list(
                entries
                    .into_iter()
                    .map(|p| Value::Str(Arc::from(p.to_string_lossy().into_owned())))
                    .collect::<Vec<_>>(),
            ))
        },
    );

    interp.register_fn(
        "walk_dir",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let root = arg_str(&args[0], "walk_dir", span)?;
            let mut out = Vec::new();
            walk_collect(Path::new(&*root), &mut out)
                .map_err(|e| EvalError::native_fn("walk_dir", e.to_string(), span))?;
            Ok(Value::list(
                out.into_iter()
                    .map(|p| Value::Str(Arc::from(p.to_string_lossy().into_owned())))
                    .collect::<Vec<_>>(),
            ))
        },
    );

    interp.register_fn("ls", Arity::Exact(1), |args: &[Value], _h: &mut H, span| {
        let dir = arg_str(&args[0], "ls", span)?;
        let mut entries: Vec<PathBuf> = std::fs::read_dir(&*dir)
            .map_err(|e| EvalError::native_fn("ls", format!("{dir}: {e}"), span))?
            .filter_map(|r| r.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        Ok(Value::list(
            entries
                .into_iter()
                .map(|p| Value::Str(Arc::from(p.to_string_lossy().into_owned())))
                .collect::<Vec<_>>(),
        ))
    });

    interp.register_fn(
        "mkdir",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "mkdir", span)?;
            writable(&path, "mkdir", span)?;
            match std::fs::create_dir(&*path) {
                Ok(()) => Ok(Value::Nil),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(Value::Nil),
                Err(e) => Err(EvalError::native_fn("mkdir", format!("{path}: {e}"), span)),
            }
        },
    );

    interp.register_fn(
        "mkdir_p",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "mkdir_p", span)?;
            writable(&path, "mkdir_p", span)?;
            std::fs::create_dir_all(&*path)
                .map_err(|e| EvalError::native_fn("mkdir_p", format!("{path}: {e}"), span))?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn("rm", Arity::Exact(1), |args: &[Value], _h: &mut H, span| {
        let path = arg_str(&args[0], "rm", span)?;
        writable(&path, "rm", span)?;
        std::fs::remove_file(&*path)
            .map_err(|e| EvalError::native_fn("rm", format!("{path}: {e}"), span))?;
        Ok(Value::Nil)
    });

    // `rename_file(from, to)`: the POSIX rename, atomic on one filesystem. A
    // reader of `to` sees the old file or the new one, never a half-written
    // one, which is the whole point for a file another program polls (nix's
    // `builders = @file`). write_file to a temporary beside `to`, then rename.
    interp.register_fn(
        "rename_file",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let from = arg_str(&args[0], "rename_file", span)?;
            let to = arg_str(&args[1], "rename_file", span)?;
            writable(&from, "rename_file", span)?;
            writable(&to, "rename_file", span)?;
            std::fs::rename(&*from, &*to).map_err(|e| {
                EvalError::native_fn("rename_file", format!("{from} -> {to}: {e}"), span)
            })?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "rm_rf",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], "rm_rf", span)?;
            writable(&path, "rm_rf", span)?;
            if Path::new(&*path).is_dir() {
                remove_tree(Path::new(&*path))
                    .map_err(|e| EvalError::native_fn("rm_rf", format!("{path}: {e}"), span))?;
            } else if Path::new(&*path).exists() {
                std::fs::remove_file(&*path)
                    .map_err(|e| EvalError::native_fn("rm_rf", format!("{path}: {e}"), span))?;
            }
            Ok(Value::Nil)
        },
    );

    install_temp_dir(interp);

    install_path_words(interp, String::from);

    interp.register_fn(
        "cwd",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, span| {
            let d = std::env::current_dir()
                .map_err(|e| EvalError::native_fn("cwd", e.to_string(), span))?;
            Ok(Value::Str(Arc::from(d.to_string_lossy().into_owned())))
        },
    );
}

/// `path_join`, `path_basename`, `path_dirname` and `path_extension`: string
/// arithmetic the filesystem capability carries, each bound under `key(word)`.
pub(crate) fn install_path_words<H: 'static>(
    interp: &mut Interpreter<H>,
    key: fn(&'static str) -> String,
) {
    interp.register_fn(
        key("path_join"),
        Arity::AtLeast(1),
        |args: &[Value], _h: &mut H, span| {
            let mut buf = PathBuf::new();
            for v in args {
                let s = arg_str(v, "path_join", span)?;
                buf.push(&*s);
            }
            Ok(Value::Str(Arc::from(buf.to_string_lossy().into_owned())))
        },
    );

    interp.register_fn(
        key("path_basename"),
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let p = arg_str(&args[0], "path_basename", span)?;
            let base = Path::new(&*p)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(Value::Str(Arc::from(base)))
        },
    );

    interp.register_fn(
        key("path_dirname"),
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let p = arg_str(&args[0], "path_dirname", span)?;
            let dir = Path::new(&*p)
                .parent()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(Value::Str(Arc::from(dir)))
        },
    );

    interp.register_fn(
        key("path_extension"),
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let p = arg_str(&args[0], "path_extension", span)?;
            let ext = Path::new(&*p)
                .extension()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(Value::Str(Arc::from(ext)))
        },
    );
}

/// Walk a directory tree, collecting every file (not directories).
fn walk_collect(root: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(cur) = stack.pop() {
        if cur.is_file() {
            out.push(cur);
            continue;
        }
        if !cur.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&cur)? {
            stack.push(entry?.path());
        }
    }
    Ok(())
}

/// Minimal glob engine supporting `*` (non-slash) and `**` (recursive).
fn simple_glob(pattern: &str) -> Result<Vec<PathBuf>, String> {
    let (prefix, remainder) = split_glob_prefix(pattern);
    let base = if prefix.is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(&prefix)
    };
    let parts: Vec<&str> = remainder.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Ok(vec![base]);
    }
    let mut out = Vec::new();
    walk_glob(&base, &parts, 0, &mut out);
    Ok(out)
}

fn split_glob_prefix(pattern: &str) -> (String, String) {
    let mut literal = String::new();
    let mut rest = String::new();
    let mut found_glob = false;
    for component in pattern.split('/') {
        if !found_glob && !component.contains('*') {
            if !literal.is_empty() {
                literal.push('/');
            }
            literal.push_str(component);
        } else {
            found_glob = true;
            if !rest.is_empty() {
                rest.push('/');
            }
            rest.push_str(component);
        }
    }
    if literal.is_empty() && !found_glob {
        literal = pattern.to_string();
    }
    (literal, rest)
}

fn walk_glob(dir: &Path, parts: &[&str], idx: usize, out: &mut Vec<PathBuf>) {
    if idx >= parts.len() {
        out.push(dir.to_path_buf());
        return;
    }
    let pat = parts[idx];
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    if pat == "**" {
        walk_glob(dir, parts, idx + 1, out);
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk_glob(&p, parts, idx, out);
            }
        }
        return;
    }
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if glob_match(pat, &name_s) {
            let p = entry.path();
            if idx + 1 == parts.len() {
                out.push(p);
            } else if p.is_dir() {
                walk_glob(&p, parts, idx + 1, out);
            }
        }
    }
}

pub(crate) fn glob_match(pattern: &str, name: &str) -> bool {
    let mut pi = 0;
    let mut ni = 0;
    let pbytes = pattern.as_bytes();
    let nbytes = name.as_bytes();
    let mut star: Option<(usize, usize)> = None;
    while ni < nbytes.len() {
        if pi < pbytes.len() && (pbytes[pi] == b'?' || pbytes[pi] == nbytes[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < pbytes.len() && pbytes[pi] == b'*' {
            star = Some((pi, ni));
            pi += 1;
        } else if let Some((sp, sn)) = star {
            pi = sp + 1;
            ni = sn + 1;
            star = Some((sp, ni));
        } else {
            return false;
        }
    }
    while pi < pbytes.len() && pbytes[pi] == b'*' {
        pi += 1;
    }
    pi == pbytes.len()
}

// ── environment ──────────────────────────────────────────────────────────

/// The program's own arguments, when an embedder has named them.
static PROGRAM_ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Name the running program's arguments for `argv` and `argv_get`. The CLI
/// calls this with what follows `blue run <file>`, so a program sees its own
/// arguments rather than `run` and its own path. Only the first call counts.
pub fn set_program_args(args: Vec<String>) {
    let _ = PROGRAM_ARGS.set(args);
}

/// The blue CLI's own executable, when a program runs under it.
static BLUE_EXE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Record the blue CLI's path for `self_exe`. The CLI calls this once at
/// startup; an embedder that is not the CLI (a test harness, a host linking the
/// runtime) never does, and `self_exe` is then nil. Only the first call counts.
pub fn set_blue_exe(path: String) {
    let _ = BLUE_EXE.set(path);
}

/// The arguments `argv` answers with: those the embedder named, or else the
/// process's own after argv[0], as before `set_program_args` existed.
fn program_args() -> Vec<String> {
    PROGRAM_ARGS
        .get()
        .cloned()
        .unwrap_or_else(|| std::env::args().skip(1).collect())
}

thread_local! {
    static ENV_OVERLAY: std::cell::RefCell<Vec<Vec<(String, String)>>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static STDIN_OVERLAY: std::cell::RefCell<Vec<std::collections::VecDeque<String>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The variable as this thread sees it: the innermost `env_push` layer that
/// names it, else the process environment.
fn env_var(name: &str) -> Option<String> {
    let held = ENV_OVERLAY.with(|o| {
        o.borrow().iter().rev().find_map(|layer| {
            layer
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        })
    });
    held.or_else(|| std::env::var(name).ok())
}

/// The next line of the innermost `stdin_push` layer: `Some(None)` when that
/// layer is spent, `None` when no layer is held and the real stdin answers.
fn stdin_overlay_line() -> Option<Option<String>> {
    STDIN_OVERLAY.with(|o| {
        o.borrow_mut()
            .last_mut()
            .map(std::collections::VecDeque::pop_front)
    })
}

fn pairs_of(
    v: &Value,
    who: &'static str,
    span: tatara_lisp::Span,
) -> Result<Vec<(String, String)>, EvalError> {
    let items = match v {
        Value::List(xs) => xs.iter().cloned().collect::<Vec<_>>(),
        Value::Nil => Vec::new(),
        _ => {
            return Err(EvalError::native_fn(
                who,
                "expects a list of [name, value] pairs",
                span,
            ))
        }
    };
    items
        .iter()
        .map(|p| match p {
            Value::List(kv) if kv.len() == 2 => {
                let k = arg_str(&kv[0], who, span)?.to_string();
                let v = arg_str(&kv[1], who, span)?.to_string();
                Ok((k, v))
            }
            _ => Err(EvalError::native_fn(
                who,
                "each pair is [name, value]",
                span,
            )),
        })
        .collect()
}

fn install_env<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "env_push",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let layer = pairs_of(&args[0], "env_push", span)?;
            ENV_OVERLAY.with(|o| o.borrow_mut().push(layer));
            Ok(Value::Nil)
        },
    );
    interp.register_fn(
        "env_pop",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| {
            ENV_OVERLAY.with(|o| o.borrow_mut().pop());
            Ok(Value::Nil)
        },
    );
    interp.register_fn(
        "stdin_push",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let lines = match &args[0] {
                Value::List(xs) => xs
                    .iter()
                    .map(|x| arg_str(x, "stdin_push", span).map(|t| t.to_string()))
                    .collect::<Result<std::collections::VecDeque<_>, _>>()?,
                Value::Nil => std::collections::VecDeque::new(),
                _ => {
                    return Err(EvalError::native_fn(
                        "stdin_push",
                        "expects a list of lines",
                        span,
                    ))
                }
            };
            STDIN_OVERLAY.with(|o| o.borrow_mut().push(lines));
            Ok(Value::Nil)
        },
    );
    interp.register_fn(
        "stdin_pop",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| {
            STDIN_OVERLAY.with(|o| o.borrow_mut().pop());
            Ok(Value::Nil)
        },
    );
    interp.register_fn(
        "getenv",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let name = arg_str(&args[0], "getenv", span)?;
            match env_var(&name).ok_or(()) {
                Ok(v) => Ok(Value::Str(Arc::from(v))),
                Err(_) => Ok(args.get(1).cloned().unwrap_or(Value::Nil)),
            }
        },
    );

    interp.register_fn(
        "env_required",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let name = arg_str(&args[0], "env_required", span)?;
            env_var(&name)
                .ok_or(())
                .map(|v| Value::Str(Arc::from(v)))
                .map_err(|_| {
                    EvalError::native_fn(
                        "env_required",
                        format!("environment variable {name} is not set"),
                        span,
                    )
                })
        },
    );

    interp.register_fn(
        "argv",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| {
            let args = program_args();
            Ok(Value::list(
                args.into_iter()
                    .map(|s| Value::Str(Arc::from(s)))
                    .collect::<Vec<_>>(),
            ))
        },
    );

    // The blue CLI running this program, absolute, or nil when the program is
    // not running under the CLI. A blue program that runs blue (heni's mutation
    // runs) spawns THIS binary rather than whatever `blue` a PATH lookup finds,
    // which in a nix sandbox is none. It was `current_exe()` for a day: under
    // cargo's test harness that is the TEST BINARY, so heni's own test spawned
    // `<harness> test <file>`, which re-ran the whole distribution suite inside
    // itself and hung (eight processes at 0% CPU, 2026-09-27). The CLI now
    // names itself (`set_blue_exe`); nil is the typed absence everywhere else.
    interp.register_fn(
        "self_exe",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| {
            Ok(BLUE_EXE
                .get()
                .map_or(Value::Nil, |p| Value::Str(Arc::from(p.as_str()))))
        },
    );

    interp.register_fn(
        "argv_get",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let n = arg_int(&args[0], "argv_get", span)?;
            if n < 0 {
                return Err(EvalError::native_fn(
                    "argv_get",
                    format!("index must be >= 0, got {n}"),
                    span,
                ));
            }
            let all = program_args();
            let idx = n as usize;
            if idx < all.len() {
                Ok(Value::Str(Arc::from(all[idx].clone())))
            } else {
                Ok(args.get(1).cloned().unwrap_or(Value::Nil))
            }
        },
    );
}

fn without_line_break(mut line: String) -> String {
    if line.ends_with('\n') {
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
    }
    line
}

fn install_terminal<H: 'static>(interp: &mut Interpreter<H>) {
    use std::io::{BufRead, IsTerminal};
    interp.register_fn(
        "read_line",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, span| {
            let mut line = String::new();
            let n = std::io::stdin()
                .lock()
                .read_line(&mut line)
                .map_err(|e| EvalError::native_fn("read_line", e.to_string(), span))?;
            if n == 0 {
                return Ok(Value::Nil);
            }
            Ok(Value::Str(Arc::from(without_line_break(line))))
        },
    );

    interp.register_fn(
        "is_terminal",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let fd = arg_int(&args[0], "is_terminal", span)?;
            Ok(Value::Bool(match fd {
                0 => std::io::stdin().is_terminal(),
                1 => std::io::stdout().is_terminal(),
                2 => std::io::stderr().is_terminal(),
                _ => false,
            }))
        },
    );
}

// ── clock ────────────────────────────────────────────────────────────────

pub(crate) fn wall_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn install_clock<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "now",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| {
            Ok(Value::Int(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
            ))
        },
    );

    interp.register_fn(
        "now_ms",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| Ok(Value::Int(wall_ms())),
    );

    interp.register_fn(
        "now_ns",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| {
            Ok(Value::Int(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos() as i64)
                    .unwrap_or(0),
            ))
        },
    );

    interp.register_fn(
        "now_rfc3339",
        Arity::Exact(0),
        |_args: &[Value], _h: &mut H, _span| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            Ok(Value::Str(Arc::from(format_rfc3339_utc(now))))
        },
    );

    interp.register_fn(
        "sleep",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let secs = arg_int(&args[0], "sleep", span)?;
            if secs > 0 {
                std::thread::sleep(Duration::from_secs(secs as u64));
            }
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "sleep_ms",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let ms = arg_int(&args[0], "sleep_ms", span)?;
            if ms > 0 {
                std::thread::sleep(Duration::from_millis(ms as u64));
            }
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "elapsed_since",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let start_ns = arg_int(&args[0], "elapsed_since", span)?;
            let now_ns = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as i64)
                .unwrap_or(0);
            Ok(Value::Int(now_ns - start_ns))
        },
    );
}

/// Format a unix-seconds timestamp as RFC-3339 UTC (no external crate).
pub fn format_rfc3339_utc(unix_secs: i64) -> String {
    let (y, m, d, h, mi, s) = seconds_to_datetime(unix_secs);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

fn seconds_to_datetime(unix_secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = unix_secs.div_euclid(86_400);
    let rem = unix_secs.rem_euclid(86_400);
    let h = (rem / 3600) as u32;
    let mi = ((rem % 3600) / 60) as u32;
    let s = (rem % 60) as u32;
    let (y, m, d) = days_to_ymd(days);
    (y, m, d, h, mi, s)
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant "date
/// algorithm" civil-from-days.
fn days_to_ymd(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

// ── shared argument coercion ─────────────────────────────────────────────

pub(crate) fn arg_str(
    v: &Value,
    fname: &'static str,
    span: tatara_lisp::Span,
) -> Result<Arc<str>, EvalError> {
    match v {
        Value::Str(s) => Ok(s.clone()),
        other => Err(EvalError::native_fn(
            fname,
            format!("expected a string, got {}", other.type_name()),
            span,
        )),
    }
}

pub(crate) fn arg_int(
    v: &Value,
    fname: &'static str,
    span: tatara_lisp::Span,
) -> Result<i64, EvalError> {
    match v {
        Value::Int(n) => Ok(*n),
        other => Err(EvalError::native_fn(
            fname,
            format!("expected an integer, got {}", other.type_name()),
            span,
        )),
    }
}

const REMOVE_ATTEMPTS: u32 = 100;
const REMOVE_PAUSE: std::time::Duration = std::time::Duration::from_millis(20);

pub(crate) fn remove_tree(path: &Path) -> std::io::Result<()> {
    let mut attempt = 1;
    loop {
        match std::fs::remove_dir_all(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e)
                if e.kind() == std::io::ErrorKind::DirectoryNotEmpty
                    && attempt < REMOVE_ATTEMPTS =>
            {
                attempt += 1;
                std::thread::sleep(REMOVE_PAUSE);
            }
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rm_rf_removes_a_tree_a_child_process_is_still_writing_into() {
        let root = std::env::temp_dir().join(format!("blue-rm-rf-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let busy = root.join("work").join(".git").join("objects");
        std::fs::create_dir_all(&busy).expect("fixture");
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let writer = {
            let stop = std::sync::Arc::clone(&stop);
            let busy = busy.clone();
            std::thread::spawn(move || {
                let mut n = 0u64;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = std::fs::create_dir_all(&busy);
                    let _ = std::fs::write(busy.join(format!("o{n}")), b"x");
                    n += 1;
                }
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(20));
        let stopper = {
            let stop = std::sync::Arc::clone(&stop);
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(150));
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            })
        };
        let removed = super::remove_tree(&root);
        stopper.join().expect("stopper");
        writer.join().expect("writer");
        let _ = std::fs::remove_dir_all(&root);
        removed.expect("the tree is removed once its writer stops");
    }

    use super::*;
    use crate::interpreter;

    /// A fresh per-test scratch file, cleaned up on drop. `sys` tests hit the
    /// real filesystem — that is the point of the module — so each test gets
    /// an owned path and nothing leaks.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let mut p = std::env::temp_dir();
            p.push(format!("blue-sys-{name}-{}", std::process::id()));
            Scratch(p)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn run(src: &str) -> Value {
        let mut interp = interpreter(&mut ());
        let forms = tatara_lisp::read_spanned(src).expect("read");
        interp
            .eval_program(&forms, &mut ())
            .unwrap_or_else(|e| panic!("{src:?}: {e}"))
    }

    fn run_err(src: &str) -> String {
        let mut interp = interpreter(&mut ());
        let forms = tatara_lisp::read_spanned(src).expect("read");
        interp
            .eval_program(&forms, &mut ())
            .expect_err("must raise")
            .to_string()
    }

    // ---- process --------------------------------------------------------

    #[test]
    fn exec_capture_returns_the_capture_form() {
        let v = run(r#"(exec_capture "printf" "hi")"#);
        let Value::List(entries) = v else {
            panic!("expected an alist, got {v:?}");
        };
        assert_eq!(entries.len(), 3, "status, stdout, stderr");
        let stdout = entries
            .iter()
            .find_map(|entry| {
                let Value::List(pair) = entry else {
                    return None;
                };
                if pair.len() == 2 && matches!(&pair[0], Value::Keyword(k) if &**k == "stdout") {
                    Some(pair[1].clone())
                } else {
                    None
                }
            })
            .expect("a :stdout entry");
        assert!(matches!(stdout, Value::Str(s) if &*s == "hi"));
    }

    #[test]
    fn exec_ok_is_true_on_success() {
        assert!(matches!(run(r#"(exec_ok? "true")"#), Value::Bool(true)));
        assert!(matches!(run(r#"(exec_ok? "false")"#), Value::Bool(false)));
    }

    #[test]
    fn sh_exec_runs_a_shell_script() {
        let v = run(r#"(sh_exec "printf 'x'")"#);
        let Value::List(entries) = v else {
            panic!("expected an alist, got {v:?}");
        };
        let stdout = entries.iter().find_map(|entry| {
            let Value::List(pair) = entry else {
                return None;
            };
            if pair.len() == 2 && matches!(&pair[0], Value::Keyword(k) if &**k == "stdout") {
                Some(pair[1].clone())
            } else {
                None
            }
        });
        assert!(matches!(stdout, Some(Value::Str(s)) if &*s == "x"));
    }

    #[test]
    fn exec_with_env_sets_children_only() {
        let v = run(
            r#"(exec_with_env (list (list "BLUE_SYS_TEST" "42")) "sh" "-c" "printf \"$BLUE_SYS_TEST\"")"#,
        );
        let Value::List(entries) = v else {
            panic!("expected an alist, got {v:?}");
        };
        let stdout = entries.iter().find_map(|entry| {
            let Value::List(pair) = entry else {
                return None;
            };
            if pair.len() == 2 && matches!(&pair[0], Value::Keyword(k) if &**k == "stdout") {
                Some(pair[1].clone())
            } else {
                None
            }
        });
        assert!(matches!(stdout, Some(Value::Str(s)) if &*s == "42"));
    }

    fn stdout_bytes(v: &Value) -> Vec<i64> {
        let Value::List(entries) = v else {
            panic!("expected an alist, got {v:?}");
        };
        let stdout = entries.iter().find_map(|entry| match entry {
            Value::List(pair)
                if pair.len() == 2 && matches!(&pair[0], Value::Keyword(k) if &**k == "stdout") =>
            {
                Some(pair[1].clone())
            }
            _ => None,
        });
        let Some(Value::List(bytes)) = stdout else {
            panic!("stdout must be a list of bytes");
        };
        bytes
            .iter()
            .map(|b| match b {
                Value::Int(n) => *n,
                _ => -1,
            })
            .collect()
    }

    #[test]
    fn exec_exchange_round_trips_bytes_that_are_not_utf8() {
        let v = run(r#"(exec_exchange (list 235 157 12 57 0) 5 5000 "sh" "-c" "head -c 5")"#);
        assert_eq!(stdout_bytes(&v), vec![235, 157, 12, 57, 0]);
    }

    #[test]
    fn exec_exchange_keeps_stdin_open_until_the_reply_arrives() {
        let v = run(
            r#"(exec_exchange (list 65) 1 5000 "bash" "-c" "head -c 1 >/dev/null; read -t 0.3 x; if [ $? -gt 128 ]; then printf O; else printf C; fi")"#,
        );
        assert_eq!(stdout_bytes(&v), vec![79]);
    }

    #[test]
    fn exec_exchange_stops_at_the_deadline_and_ends_the_child() {
        let start = std::time::Instant::now();
        let v = run(r#"(exec_exchange (list) 4 200 "sh" "-c" "printf ab; sleep 30")"#);
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
        assert_eq!(stdout_bytes(&v), vec![97, 98]);
    }

    fn entry_of(v: &Value, key: &str) -> Value {
        let Value::List(entries) = v else {
            panic!("expected an alist, got {v:?}");
        };
        entries
            .iter()
            .find_map(|entry| match entry {
                Value::List(pair)
                    if pair.len() == 2 && matches!(&pair[0], Value::Keyword(k) if &**k == key) =>
                {
                    Some(pair[1].clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no :{key} in {v:?}"))
    }

    #[test]
    fn exec_within_returns_the_capture_of_a_child_that_ends_in_time() {
        let v = run(r#"(exec_within 5000 "sh" "-c" "printf out; printf err >&2; exit 3")"#);
        assert!(matches!(entry_of(&v, "status"), Value::Int(3)));
        assert!(matches!(entry_of(&v, "stdout"), Value::Str(s) if &*s == "out"));
        assert!(matches!(entry_of(&v, "stderr"), Value::Str(s) if &*s == "err"));
        assert!(matches!(entry_of(&v, "timed_out"), Value::Bool(false)));
    }

    #[test]
    fn exec_within_ends_the_whole_process_group_at_the_deadline() {
        let start = std::time::Instant::now();
        let v = run(r#"(exec_within 300 "sh" "-c" "printf ab; sleep 60 & wait")"#);
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
        assert!(matches!(entry_of(&v, "timed_out"), Value::Bool(true)));
        assert!(matches!(entry_of(&v, "status"), Value::Int(-1)));
        assert!(matches!(entry_of(&v, "stdout"), Value::Str(s) if &*s == "ab"));
    }

    #[test]
    fn exec_within_refuses_a_negative_deadline() {
        let err = run_err(r#"(exec_within -1 "true")"#);
        assert!(err.contains("must not be negative"), "{err}");
    }

    #[test]
    fn exec_exchange_refuses_a_value_that_is_not_a_byte() {
        let err = run_err(r#"(exec_exchange (list 256) 1 100 "cat")"#);
        assert!(err.contains("256 is not a byte"), "{err}");
        let err = run_err(r#"(exec_exchange "abc" 1 100 "cat")"#);
        assert!(err.contains("expected a list of bytes"), "{err}");
    }

    #[test]
    fn exec_with_stdin_feeds_the_child() {
        let v = run(r#"(exec_with_stdin "payload" "sh" "-c" "cat")"#);
        let Value::List(entries) = v else {
            panic!("expected an alist, got {v:?}");
        };
        let stdout = entries.iter().find_map(|entry| {
            let Value::List(pair) = entry else {
                return None;
            };
            if pair.len() == 2 && matches!(&pair[0], Value::Keyword(k) if &**k == "stdout") {
                Some(pair[1].clone())
            } else {
                None
            }
        });
        assert!(matches!(stdout, Some(Value::Str(s)) if &*s == "payload"));
    }

    #[test]
    fn a_missing_binary_is_a_named_error() {
        let err = run_err(r#"(exec_capture "definitely-not-a-real-binary-xyz")"#);
        assert!(
            err.contains("exec_capture"),
            "must name the primitive: {err}"
        );
    }

    // ---- filesystem -----------------------------------------------------

    #[test]
    fn write_then_read_round_trips() {
        let s = Scratch::new("roundtrip");
        run(&format!(
            r#"(write_file "{}" "hello world")"#,
            s.0.display()
        ));
        assert!(matches!(
            run(&format!(r#"(read_file "{}")"#, s.0.display())),
            Value::Str(v) if &*v == "hello world"
        ));
        assert!(matches!(
            run(&format!(r#"(file_size "{}")"#, s.0.display())),
            Value::Int(11)
        ));
        assert!(matches!(
            run(&format!(r#"(is_file? "{}")"#, s.0.display())),
            Value::Bool(true)
        ));
    }

    #[test]
    fn append_adds_to_the_end() {
        let s = Scratch::new("append");
        run(&format!(r#"(write_file "{}" "a")"#, s.0.display()));
        run(&format!(r#"(append_file "{}" "b")"#, s.0.display()));
        assert!(matches!(
            run(&format!(r#"(read_file "{}")"#, s.0.display())),
            Value::Str(v) if &*v == "ab"
        ));
    }

    #[test]
    fn rename_file_replaces_the_target_whole() {
        let from = Scratch::new("rename-from");
        let to = Scratch::new("rename-to");
        run(&format!(r#"(write_file "{}" "old")"#, to.0.display()));
        run(&format!(r#"(write_file "{}" "new")"#, from.0.display()));
        run(&format!(
            r#"(rename_file "{}" "{}")"#,
            from.0.display(),
            to.0.display()
        ));
        assert!(matches!(
            run(&format!(r#"(read_file "{}")"#, to.0.display())),
            Value::Str(v) if &*v == "new"
        ));
        // The source is gone: a rename, not a copy.
        assert!(matches!(
            run(&format!(r#"(path_exists "{}")"#, from.0.display())),
            Value::Bool(false)
        ));
        let _ = std::fs::remove_file(&to.0);
    }

    #[test]
    fn rename_file_from_nowhere_is_a_named_error() {
        let to = Scratch::new("rename-missing");
        let err = run_err(&format!(
            r#"(rename_file "/nonexistent-blue-rename" "{}")"#,
            to.0.display()
        ));
        assert!(err.contains("rename_file"), "{err}");
    }

    #[test]
    fn predicates_distinguish_dirs_and_files() {
        assert!(matches!(
            run(&format!(
                r#"(is_dir? "{}")"#,
                std::env::temp_dir().display()
            )),
            Value::Bool(true)
        ));
        assert!(matches!(
            run(&format!(
                r#"(is_file? "{}")"#,
                std::env::temp_dir().display()
            )),
            Value::Bool(false)
        ));
        assert!(matches!(
            run(r#"(path_exists "/definitely/not/here/xyz")"#),
            Value::Bool(false)
        ));
    }

    #[test]
    fn file_mtime_ms_is_a_recent_unix_timestamp() {
        let s = Scratch::new("mtime");
        run(&format!(r#"(write_file "{}" "x")"#, s.0.display()));
        let ms = match run(&format!(r#"(file_mtime_ms "{}")"#, s.0.display())) {
            Value::Int(n) => n,
            other => panic!("expected Int, got {other:?}"),
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        assert!(
            now - ms < 60_000,
            "mtime {ms} should be within a minute of now {now}"
        );
    }

    #[test]
    fn reading_a_missing_file_is_a_named_error() {
        let err = run_err(r#"(read_file "/definitely/not/here/xyz")"#);
        assert!(err.contains("read_file"), "must name the primitive: {err}");
    }

    #[test]
    fn path_ops_split_and_join() {
        assert!(matches!(
            run(r#"(path_join "a" "b" "c")"#),
            Value::Str(v) if v.ends_with("a/b/c")
        ));
        assert!(matches!(
            run(r#"(path_basename "/a/b/c.txt")"#),
            Value::Str(v) if &*v == "c.txt"
        ));
        assert!(matches!(
            run(r#"(path_dirname "/a/b/c.txt")"#),
            Value::Str(v) if &*v == "/a/b"
        ));
        assert!(matches!(
            run(r#"(path_extension "/a/b/c.txt")"#),
            Value::Str(v) if &*v == "txt"
        ));
    }

    // ---- environment ----------------------------------------------------

    #[test]
    fn an_env_layer_answers_first_and_its_pop_restores() {
        assert!(matches!(
            run(r#"(begin (env_push (list (list "BLUE_SYS_LAYER" "held"))) (getenv "BLUE_SYS_LAYER"))"#),
            Value::Str(v) if &*v == "held"
        ));
        assert!(matches!(
            run(r#"(begin (env_push (list (list "BLUE_SYS_LAYER2" "a"))) (env_push (list (list "BLUE_SYS_LAYER2" "b"))) (env_pop) (getenv "BLUE_SYS_LAYER2"))"#),
            Value::Str(v) if &*v == "a"
        ));
        assert!(matches!(
            run(
                r#"(begin (env_push (list (list "BLUE_SYS_LAYER3" "x"))) (env_pop) (getenv "BLUE_SYS_LAYER3"))"#
            ),
            Value::Nil
        ));
    }

    #[test]
    fn a_stdin_layer_answers_its_lines_then_nil() {
        assert_eq!(
            format!(
                "{:?}",
                run(
                    r#"(begin (stdin_push (list "one" "two")) (list (read_line_stdin) (read_line_stdin) (read_line_stdin)))"#
                )
            ),
            format!("{:?}", run(r#"(list "one" "two" ())"#))
        );
    }

    #[test]
    fn getenv_reads_real_environment() {
        std::env::set_var("BLUE_SYS_TEST_ENV", "present");
        assert!(matches!(
            run(r#"(getenv "BLUE_SYS_TEST_ENV")"#),
            Value::Str(v) if &*v == "present"
        ));
        assert!(matches!(
            run(r#"(getenv "BLUE_SYS_TEST_MISSING")"#),
            Value::Nil
        ));
        assert!(matches!(
            run(r#"(getenv "BLUE_SYS_TEST_MISSING" "fallback")"#),
            Value::Str(v) if &*v == "fallback"
        ));
        std::env::remove_var("BLUE_SYS_TEST_ENV");
    }

    #[test]
    fn env_required_raises_with_the_name() {
        let err = run_err(r#"(env_required "BLUE_SYS_TEST_MISSING")"#);
        assert!(
            err.contains("BLUE_SYS_TEST_MISSING"),
            "must name the variable: {err}"
        );
    }

    // ---- clock ----------------------------------------------------------

    #[test]
    fn now_ms_is_recent_and_monotonic() {
        let a = match run(r#"(now_ms)"#) {
            Value::Int(n) => n,
            other => panic!("expected Int, got {other:?}"),
        };
        let b = match run(r#"(now_ms)"#) {
            Value::Int(n) => n,
            other => panic!("expected Int, got {other:?}"),
        };
        assert!(b >= a);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        assert!(
            (now - a).abs() < 60_000,
            "now_ms {a} should be near wall clock {now}"
        );
    }

    #[test]
    fn rfc3339_epoch_and_y2k() {
        assert_eq!(format_rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_rfc3339_utc(946_684_800), "2000-01-01T00:00:00Z");
    }

    #[test]
    fn sleep_ms_blocks_then_returns_nil() {
        let start = SystemTime::now();
        assert!(matches!(run(r#"(sleep_ms 20)"#), Value::Nil));
        assert!(
            start.elapsed().unwrap_or_default().as_millis() >= 15,
            "sleep_ms must actually block"
        );
    }
}

/// `temp_dir` for one run: the directories it makes are released when the
/// interpreter it is installed in is released, the run's end however it
/// ends, rather than when the process exits. Installed with the system words
/// and again on every fork a door attaches a node to, so each run holds its own.
pub fn install_temp_dir<H: 'static>(interp: &mut Interpreter<H>) {
    let made: Arc<std::sync::Mutex<Vec<std::path::PathBuf>>> = Arc::default();
    let ended = Arc::clone(&made);
    interp.on_release(move || {
        let dirs = std::mem::take(
            &mut *ended
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        for dir in dirs {
            crate::scratch::release(&dir);
        }
    });
    interp.register_fn(
        "temp_dir",
        Arity::Exact(1),
        move |args: &[Value], _h: &mut H, span| {
            let label = arg_str(&args[0], "temp_dir", span)?;
            let root = crate::scratch::root();
            writable(&root.to_string_lossy(), "temp_dir", span)?;
            let dir = crate::scratch::held(&label).map_err(|e| {
                EvalError::native_fn("temp_dir", format!("{}: {e}", root.display()), span)
            })?;
            made.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(dir.clone());
            Ok(Value::Str(dir.to_string_lossy().into_owned().into()))
        },
    );
}
