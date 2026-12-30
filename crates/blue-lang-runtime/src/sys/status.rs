use std::path::Path;

use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Value};

use super::arg_str;
use crate::errors::raise_kind;

pub(crate) const WORD: &str = "file_status";

#[derive(Default)]
pub(crate) struct Status {
    pub kind: &'static str,
    pub size: u64,
    pub mode: u32,
    pub links: u64,
    pub inode: u64,
    pub device: u64,
    pub owner: u32,
    pub group: u32,
    pub accessed: i64,
    pub modified: i64,
    pub changed: i64,
}

pub(crate) fn record(s: &Status) -> Value {
    let n = |v: u64| Value::Int(i64::from_ne_bytes(v.to_ne_bytes()));
    crate::net::record(vec![
        ("kind", Value::Keyword(s.kind.into())),
        ("size", n(s.size)),
        ("mode", Value::Int(i64::from(s.mode))),
        ("links", n(s.links)),
        ("inode", n(s.inode)),
        ("device", n(s.device)),
        ("owner", Value::Int(i64::from(s.owner))),
        ("group", Value::Int(i64::from(s.group))),
        ("accessed", Value::Int(s.accessed)),
        ("modified", Value::Int(s.modified)),
        ("changed", Value::Int(s.changed)),
    ])
}

pub(crate) fn follows(args: &[Value], span: tatara_lisp::Span) -> Result<bool, EvalError> {
    match args.get(1) {
        None | Some(Value::Bool(true)) => Ok(true),
        Some(Value::Bool(false)) => Ok(false),
        Some(other) => Err(raise_kind(
            "bad_option",
            format!(
                "{WORD}: follow is true or false, got {}",
                other.type_name()
            ),
            span,
        )),
    }
}

#[cfg(unix)]
fn read(path: &Path, follow: bool) -> std::io::Result<Status> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let m = if follow {
        std::fs::metadata(path)?
    } else {
        std::fs::symlink_metadata(path)?
    };
    let t = m.file_type();
    let kind = [
        (t.is_file(), "file"),
        (t.is_dir(), "dir"),
        (t.is_symlink(), "link"),
        (t.is_fifo(), "pipe"),
        (t.is_socket(), "socket"),
        (t.is_char_device(), "char_device"),
        (t.is_block_device(), "block_device"),
    ]
    .iter()
    .find_map(|(yes, name)| yes.then_some(*name))
    .unwrap_or("other");
    let ns = |s: i64, n: i64| s.saturating_mul(1_000_000_000).saturating_add(n);
    Ok(Status {
        kind,
        size: m.size(),
        mode: m.mode() & 0o7777,
        links: m.nlink(),
        inode: m.ino(),
        device: m.dev(),
        owner: m.uid(),
        group: m.gid(),
        accessed: ns(m.atime(), m.atime_nsec()),
        modified: ns(m.mtime(), m.mtime_nsec()),
        changed: ns(m.ctime(), m.ctime_nsec()),
    })
}

#[cfg(not(unix))]
fn read(path: &Path, follow: bool) -> std::io::Result<Status> {
    let m = if follow {
        std::fs::metadata(path)?
    } else {
        std::fs::symlink_metadata(path)?
    };
    Ok(Status {
        kind: if m.is_dir() {
            "dir"
        } else if m.is_symlink() {
            "link"
        } else {
            "file"
        },
        size: m.len(),
        ..Status::default()
    })
}

pub(crate) fn install<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        WORD,
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let path = arg_str(&args[0], WORD, span)?;
            read(Path::new(&*path), follows(args, span)?)
                .map(|s| record(&s))
                .map_err(|e| EvalError::native_fn(WORD, format!("{path}: {e}"), span))
        },
    );
}
