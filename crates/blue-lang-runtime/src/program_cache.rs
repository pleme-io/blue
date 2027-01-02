use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use tatara_lisp::Spanned;

use crate::check_cache::{digest, CheckCache, Pass};
use crate::def_hash::DefHash;
use crate::uses::{Entry, Frontend, Loader, PackageMove, Role};

pub const ENV: &str = "BLUE_PROGRAM_CACHE";

const FORMAT: &[u8] = b"blue program v4";

pub fn enabled(value: Option<&str>) -> Result<bool, String> {
    crate::check_cache::switched(ENV, value)
}

static ON: AtomicBool = AtomicBool::new(false);

pub fn install(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

#[must_use]
pub fn installed() -> Option<CheckCache<'static>> {
    if ON.load(Ordering::Relaxed) {
        crate::check_cache::installed()
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    method: String,
    args: Vec<Option<String>>,
    answer: [u8; 32],
    settled: bool,
}

fn sum_of<T: std::fmt::Debug>(answer: &T) -> [u8; 32] {
    digest(&[format!("{answer:?}").as_bytes()])
}

fn sum_loaded(answer: &Result<Vec<(String, String)>, String>) -> [u8; 32] {
    let mut parts: Vec<&[u8]> = Vec::new();
    match answer {
        Ok(sources) => {
            parts.push(b"ok");
            for (label, text) in sources {
                parts.push(label.as_bytes());
                parts.push(text.as_bytes());
            }
        }
        Err(why) => {
            parts.push(b"err");
            parts.push(why.as_bytes());
        }
    }
    digest(&parts)
}

fn path_of(a: &Option<String>) -> Option<&Path> {
    a.as_deref().map(Path::new)
}

fn answered(loader: &dyn Loader, method: &str, args: &[Option<String>]) -> Option<[u8; 32]> {
    Some(match (method, args) {
        ("load", [Some(name)]) => sum_loaded(&loader.load(name)),
        ("entry_package", [Some(p)]) => sum_of(&loader.entry_package(Path::new(p))),
        ("needs", [Some(pkg), dir]) => sum_of(&loader.needs(pkg, path_of(dir))),
        ("version", [Some(pkg), dir]) => sum_of(&loader.version(pkg, path_of(dir))),
        ("available", []) => sum_of(&loader.available()),
        ("frontend", [Some(p)]) => sum_of(&loader.frontend(Path::new(p))),
        ("roles", [Some(p)]) => sum_of(&loader.roles(Path::new(p))),
        ("kept", [Some(p)]) => sum_of(&loader.kept(Path::new(p))),
        ("children", [Some(name)]) => sum_of(&loader.children(name)),
        ("moved", [Some(name)]) => sum_of(&loader.moved(name)),
        ("compiled_in", [Some(name)]) => sum_of(&loader.compiled_in(name)),
        _ => return None,
    })
}

struct Recording<'l> {
    inner: &'l dyn Loader,
    asked: RefCell<Vec<Asked>>,
    faithful: Cell<bool>,
}

impl<'l> Recording<'l> {
    fn new(inner: &'l dyn Loader) -> Self {
        Self {
            inner,
            asked: RefCell::new(Vec::new()),
            faithful: Cell::new(true),
        }
    }

    fn path(&self, p: Option<&Path>) -> Option<String> {
        let p = p?;
        let shown = p.to_str().map(str::to_string);
        if shown.is_none() {
            self.faithful.set(false);
        }
        shown
    }

    fn note(&self, method: &str, args: Vec<Option<String>>, answer: [u8; 32]) {
        self.noted(method, args, answer, false);
    }

    fn noted(&self, method: &str, args: Vec<Option<String>>, answer: [u8; 32], settled: bool) {
        let mut asked = self.asked.borrow_mut();
        if !asked.iter().any(|a| a.method == method && a.args == args) {
            asked.push(Asked {
                method: method.to_string(),
                args,
                answer,
                settled,
            });
        }
    }

    fn note_named(&self, method: &str, name: &str, dir: Option<String>, answer: [u8; 32]) {
        let compiled_in = self.inner.compiled_in(name);
        let mut args = vec![Some(name.to_string())];
        if matches!(method, "needs" | "version") {
            args.push(dir.clone());
        }
        let settled = compiled_in && dir.is_none();
        if settled {
            self.note("compiled_in", vec![Some(name.to_string())], sum_of(&true));
        }
        self.noted(method, args, answer, settled);
    }
}

impl Loader for Recording<'_> {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        let answer = self.inner.load(name);
        self.note_named("load", name, None, sum_loaded(&answer));
        answer
    }

    fn entry_package(&self, path: &Path) -> Option<String> {
        let answer = self.inner.entry_package(path);
        let p = self.path(Some(path));
        self.note("entry_package", vec![p], sum_of(&answer));
        answer
    }

    fn needs(&self, package: &str, entry_dir: Option<&Path>) -> Option<BTreeSet<String>> {
        let answer = self.inner.needs(package, entry_dir);
        let dir = self.path(entry_dir);
        self.note_named("needs", package, dir, sum_of(&answer));
        answer
    }

    fn version(&self, package: &str, entry_dir: Option<&Path>) -> Option<String> {
        let answer = self.inner.version(package, entry_dir);
        let dir = self.path(entry_dir);
        self.note_named("version", package, dir, sum_of(&answer));
        answer
    }

    fn parse(&self, src: &str) -> Result<Vec<Spanned>, blue_lang_syntax::ParseError> {
        self.inner.parse(src)
    }

    fn available(&self) -> Vec<String> {
        let answer = self.inner.available();
        self.note("available", Vec::new(), sum_of(&answer));
        answer
    }

    fn frontend(&self, entry: &Path) -> Option<Frontend> {
        let answer = self.inner.frontend(entry);
        let p = self.path(Some(entry));
        self.note("frontend", vec![p], sum_of(&answer));
        answer
    }

    fn roles(&self, entry: &Path) -> Vec<Role> {
        let answer = self.inner.roles(entry);
        let p = self.path(Some(entry));
        self.note("roles", vec![p], sum_of(&answer));
        answer
    }

    fn kept(&self, entry: &Path) -> bool {
        let answer = self.inner.kept(entry);
        let p = self.path(Some(entry));
        self.note("kept", vec![p], sum_of(&answer));
        answer
    }

    fn children(&self, name: &str) -> Vec<String> {
        let answer = self.inner.children(name);
        self.note_named("children", name, None, sum_of(&answer));
        answer
    }

    fn moved(&self, name: &str) -> Option<PackageMove> {
        let answer = self.inner.moved(name);
        self.note("moved", vec![Some(name.to_string())], sum_of(&answer));
        answer
    }
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    if text.len() != 64 {
        return None;
    }
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn asked_to_bytes(asked: &[Asked]) -> Vec<u8> {
    let rows: Vec<serde_json::Value> = asked
        .iter()
        .map(|a| serde_json::json!([a.method, a.args, hex(&a.answer), a.settled]))
        .collect();
    serde_json::to_vec(&rows).unwrap_or_default()
}

fn asked_from_bytes(bytes: &[u8]) -> Option<Vec<Asked>> {
    let rows: Vec<serde_json::Value> = serde_json::from_slice(bytes).ok()?;
    rows.iter()
        .map(|row| {
            let [method, args, answer, settled] = row.as_array()?.as_slice() else {
                return None;
            };
            let args = args
                .as_array()?
                .iter()
                .map(|a| match a {
                    serde_json::Value::Null => Some(None),
                    other => other.as_str().map(|s| Some(s.to_string())),
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Asked {
                method: method.as_str()?.to_string(),
                args,
                answer: unhex(answer.as_str()?)?,
                settled: settled.as_bool()?,
            })
        })
        .collect()
}

fn blue_settings() -> String {
    let mut settings: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(name, value)| {
            let name = name.to_str()?.to_string();
            name.starts_with("BLUE_")
                .then(|| (name, format!("{value:?}")))
        })
        .collect();
    settings.sort();
    format!("{settings:?}")
}

fn program_key(
    cache: &CheckCache<'_>,
    entry: Entry<'_>,
    builtins: &blue_lang_check::NameTable,
    folding: bool,
) -> Option<[u8; 32]> {
    let settings = blue_settings();
    let bounds = format!("{:?}", crate::execution_bounds());
    let names = builtins.fingerprint(&|_| None);
    let priced = if crate::fuse::enabled() && crate::saturation::enabled() {
        format!("{:?}", crate::cost::installed())
    } else {
        String::new()
    };
    let path = match entry.path {
        Some(p) => format!("path {}", p.to_str()?),
        None => "anonymous".to_string(),
    };
    Some(cache.key(
        Pass::Program,
        &[
            FORMAT,
            &[u8::from(folding), u8::from(crate::fuse::held_off())],
            settings.as_bytes(),
            bounds.as_bytes(),
            names.as_bytes(),
            priced.as_bytes(),
            path.as_bytes(),
            entry.text.as_bytes(),
        ],
    ))
}

const CHUNKS: usize = 8;

const STACK: usize = 64 << 20;

fn workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .clamp(1, CHUNKS)
}

fn on_workers<T: Send>(jobs: usize, job: impl Fn(usize) -> T + Sync) -> Option<Vec<T>> {
    let workers = workers().min(jobs.max(1));
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let job = &job;
        let handles: Vec<_> = (0..workers)
            .map(|w| {
                std::thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, move || {
                        (w..jobs)
                            .step_by(workers)
                            .map(|i| (i, job(i)))
                            .collect::<Vec<_>>()
                    })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.ok().and_then(|h| h.join().ok()).unwrap_or_default())
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    (done.len() == jobs).then(|| done.into_iter().map(|(_, t)| t).collect())
}

fn chunked(forms: &[Spanned]) -> Vec<&[Spanned]> {
    let size = forms.len().div_ceil(CHUNKS).max(1);
    let mut out: Vec<&[Spanned]> = forms.chunks(size).collect();
    out.resize(CHUNKS, &[]);
    out
}

fn encoded(chunk: &[Spanned]) -> Vec<u8> {
    let mut out = Vec::new();
    put_count(&mut out, chunk.len());
    for form in chunk {
        put_form(&mut out, form);
    }
    out
}

fn decoded(bytes: &[u8]) -> Option<Vec<Spanned>> {
    let mut at = Reader { bytes, at: 0 };
    let n = at.count()?;
    let forms = (0..n).map(|_| at.form()).collect::<Option<Vec<_>>>()?;
    (at.at == bytes.len()).then_some(forms)
}

const SPANNED: u8 = 0x80;

fn put_count(out: &mut Vec<u8>, n: usize) {
    put_varint(out, n as u64);
}

fn put_varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push((n as u8) | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    put_count(out, text.len());
    out.extend_from_slice(text.as_bytes());
}

fn put_form(out: &mut Vec<u8>, f: &Spanned) {
    use tatara_lisp::{Atom, SpannedForm};
    let tag = match &f.form {
        SpannedForm::Nil => 0,
        SpannedForm::Atom(Atom::Symbol(_)) => 1,
        SpannedForm::Atom(Atom::Keyword(_)) => 2,
        SpannedForm::Atom(Atom::Str(_)) => 3,
        SpannedForm::Atom(Atom::Int(_)) => 4,
        SpannedForm::Atom(Atom::Float(_)) => 5,
        SpannedForm::Atom(Atom::Bool(false)) => 6,
        SpannedForm::Atom(Atom::Bool(true)) => 7,
        SpannedForm::List(_) => 8,
        SpannedForm::Quote(_) => 9,
        SpannedForm::Quasiquote(_) => 10,
        SpannedForm::Unquote(_) => 11,
        SpannedForm::UnquoteSplice(_) => 12,
    };
    let spanned = f.span != tatara_lisp::Span::synthetic();
    out.push(if spanned { tag | SPANNED } else { tag });
    if spanned {
        put_count(out, f.span.start);
        put_count(out, f.span.end);
    }
    match &f.form {
        SpannedForm::Atom(Atom::Symbol(t) | Atom::Keyword(t) | Atom::Str(t)) => put_text(out, t),
        SpannedForm::Atom(Atom::Int(n)) => put_varint(out, ((n << 1) ^ (n >> 63)) as u64),
        SpannedForm::Atom(Atom::Float(x)) => out.extend_from_slice(&x.to_bits().to_le_bytes()),
        SpannedForm::List(items) => {
            put_count(out, items.len());
            for i in items {
                put_form(out, i);
            }
        }
        SpannedForm::Quote(x)
        | SpannedForm::Quasiquote(x)
        | SpannedForm::Unquote(x)
        | SpannedForm::UnquoteSplice(x) => put_form(out, x),
        SpannedForm::Nil | SpannedForm::Atom(Atom::Bool(_)) => {}
    }
}

struct Reader<'b> {
    bytes: &'b [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn varint(&mut self) -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            n |= u64::from(b & 0x7f) << shift;
            if b < 0x80 {
                return Some(n);
            }
        }
        None
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.varint()?).ok()
    }

    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(n)?;
        let out = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(out)
    }

    fn text(&mut self) -> Option<String> {
        let n = self.count()?;
        std::str::from_utf8(self.take(n)?).ok().map(str::to_string)
    }

    fn form(&mut self) -> Option<Spanned> {
        use tatara_lisp::{Atom, SpannedForm};
        let tag = self.byte()?;
        let span = if tag & SPANNED == 0 {
            tatara_lisp::Span::synthetic()
        } else {
            tatara_lisp::Span::new(self.count()?, self.count()?)
        };
        let boxed = |r: &mut Self| r.form().map(Box::new);
        let form = match tag & !SPANNED {
            0 => SpannedForm::Nil,
            1 => SpannedForm::Atom(Atom::Symbol(self.text()?)),
            2 => SpannedForm::Atom(Atom::Keyword(self.text()?)),
            3 => SpannedForm::Atom(Atom::Str(self.text()?)),
            4 => {
                let z = self.varint()?;
                SpannedForm::Atom(Atom::Int(((z >> 1) as i64) ^ -((z & 1) as i64)))
            }
            5 => SpannedForm::Atom(Atom::Float(f64::from_bits(u64::from_le_bytes(
                self.take(8)?.try_into().ok()?,
            )))),
            6 => SpannedForm::Atom(Atom::Bool(false)),
            7 => SpannedForm::Atom(Atom::Bool(true)),
            8 => {
                let n = self.count()?;
                let mut items = Vec::with_capacity(n.min(self.bytes.len() - self.at));
                for _ in 0..n {
                    items.push(self.form()?);
                }
                SpannedForm::List(items)
            }
            9 => SpannedForm::Quote(boxed(self)?),
            10 => SpannedForm::Quasiquote(boxed(self)?),
            11 => SpannedForm::Unquote(boxed(self)?),
            12 => SpannedForm::UnquoteSplice(boxed(self)?),
            _ => return None,
        };
        Some(Spanned::new(span, form))
    }
}

fn framed(blobs: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(blobs.iter().map(|b| b.len() + 8).sum());
    for blob in blobs {
        out.extend_from_slice(&(blob.len() as u64).to_le_bytes());
        out.extend_from_slice(blob);
    }
    out
}

fn unframed(mut bytes: &[u8]) -> Option<Vec<&[u8]>> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let len = usize::try_from(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?)).ok()?;
        out.push(bytes.get(8..8 + len)?);
        bytes = bytes.get(8 + len..)?;
    }
    Some(out)
}

fn payload_of(prepared: &crate::pipeline::Prepared) -> Option<(Vec<u8>, Vec<Vec<u8>>, [usize; 3])> {
    let (meta, trees) = prepared.parts()?;
    let meta = serde_json::to_vec(&meta).ok()?;
    let chunks: Vec<&[Spanned]> = trees.iter().flat_map(|t| chunked(t)).collect();
    let fitted = on_workers(chunks.len(), |i| fitted(chunks[i]))?;
    let mut counts = [0usize; 3];
    for (i, blobs) in fitted.iter().enumerate() {
        counts[i / CHUNKS] += blobs.len();
    }
    Some((meta, fitted.into_iter().flatten().collect(), counts))
}

const PART: usize = 4 << 20;

fn fitted(chunk: &[Spanned]) -> Vec<Vec<u8>> {
    let blob = encoded(chunk);
    if blob.len() <= PART || chunk.len() < 2 {
        return vec![blob];
    }
    let (left, right) = chunk.split_at(chunk.len() / 2);
    let mut out = fitted(left);
    out.extend(fitted(right));
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Layout {
    parts: usize,
    trees: [usize; 3],
    meta: usize,
}

impl Layout {
    fn blobs(self) -> usize {
        self.trees.iter().sum::<usize>() + self.meta
    }

    fn bytes(self) -> Vec<u8> {
        let mut out = (self.parts as u64).to_le_bytes().to_vec();
        let mut words: Vec<usize> = Vec::new();
        if self.trees != [CHUNKS; 3] || self.meta > 0 {
            words.extend(self.trees);
        }
        if self.meta > 0 {
            words.push(self.meta);
        }
        for n in words {
            out.extend_from_slice(&(n as u64).to_le_bytes());
        }
        out
    }

    fn of(bytes: &[u8]) -> Option<Self> {
        let word = |i: usize| -> Option<usize> {
            usize::try_from(u64::from_le_bytes(
                bytes.get(i * 8..i * 8 + 8)?.try_into().ok()?,
            ))
            .ok()
        };
        let (trees, meta) = match bytes.len() {
            8 => ([CHUNKS; 3], 0),
            32 => ([word(1)?, word(2)?, word(3)?], 0),
            40 => ([word(1)?, word(2)?, word(3)?], word(4)?),
            _ => return None,
        };
        let layout = Self {
            parts: word(0)?,
            trees,
            meta,
        };
        (trees.iter().all(|&n| n >= 1) && (1..=layout.blobs()).contains(&layout.parts))
            .then_some(layout)
    }
}

fn chunk_key(cache: &CheckCache<'_>, entry: &[u8; 32], i: usize) -> [u8; 32] {
    cache.key(Pass::Program, &[b"chunk", entry, &(i as u64).to_le_bytes()])
}

fn parts_for(chunks: &[Vec<u8>]) -> usize {
    if chunks.len() != 3 * CHUNKS {
        return chunks.len();
    }
    chunks
        .iter()
        .map(Vec::len)
        .sum::<usize>()
        .div_ceil(PART)
        .clamp(1, 3 * CHUNKS)
}

fn part_bucket(
    cache: &CheckCache<'_>,
    program: &[u8; 32],
    entry: &[u8; 32],
    parts: usize,
    total: usize,
    i: usize,
) -> DefHash {
    if parts == 1 {
        return DefHash(*program);
    }
    let part = (i * parts / total) as u64;
    DefHash(cache.key(Pass::Program, &[b"part", entry, &part.to_le_bytes()]))
}

fn stored_chunks(
    cache: &CheckCache<'_>,
    program: &[u8; 32],
    entry: &[u8; 32],
    parts: usize,
    total: usize,
) -> Option<Vec<Vec<u8>>> {
    let buckets: Vec<DefHash> = (0..total)
        .map(|i| part_bucket(cache, program, entry, parts, total, i))
        .collect();
    cache.prefetch(&buckets);
    buckets
        .iter()
        .enumerate()
        .map(|(i, bucket)| cache.get(Pass::Program, bucket, &chunk_key(cache, entry, i)))
        .collect()
}

fn prepared_of(
    meta: &[u8],
    trees: Option<Vec<Option<Vec<Spanned>>>>,
    counts: [usize; 3],
) -> Option<crate::pipeline::Prepared> {
    let meta: serde_json::Value = serde_json::from_slice(meta).ok()?;
    let mut trees = trees?.into_iter();
    let mut tree = |n: usize| -> Option<Vec<Spanned>> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.extend(trees.next()??);
        }
        Some(out)
    };
    let forms = tree(counts[0])?;
    let lowered = tree(counts[1])?;
    let erased = tree(counts[2])?;
    crate::pipeline::Prepared::from_parts(&meta, [forms, lowered, erased])
}

fn recalled(
    cache: &CheckCache<'_>,
    program: &[u8; 32],
    loader: &dyn Loader,
) -> Option<crate::pipeline::Prepared> {
    let bucket = DefHash(*program);
    for (key, value) in cache.entries(Pass::Program, &bucket) {
        let Some(blobs) = unframed(&value) else {
            continue;
        };
        let [asked, meta, parts] = blobs.as_slice() else {
            continue;
        };
        if key != cache.key(Pass::Program, &[program, asked]) {
            continue;
        }
        let Some(asked) = asked_from_bytes(asked) else {
            continue;
        };
        let Some(layout) = Layout::of(parts) else {
            continue;
        };
        let Some(mut chunks) = stored_chunks(cache, program, &key, layout.parts, layout.blobs())
        else {
            continue;
        };
        let pieces = chunks.split_off(layout.blobs() - layout.meta);
        let meta: Vec<u8> = if layout.meta == 0 {
            meta.to_vec()
        } else {
            pieces.concat()
        };
        let (same, trees) = std::thread::scope(|scope| {
            let trees = scope.spawn(|| on_workers(chunks.len(), |i| decoded(&chunks[i])));
            (still_answered(&asked, loader), trees.join().ok().flatten())
        });
        if !same {
            continue;
        }
        return prepared_of(&meta, trees, layout.trees).map(|mut p| {
            p.identify(key);
            p
        });
    }
    None
}

fn still_answered(asked: &[Asked], loader: &dyn Loader) -> bool {
    asked
        .iter()
        .filter(|a| !a.settled)
        .all(|a| answered(loader, &a.method, &a.args) == Some(a.answer))
}

fn keep(
    cache: &CheckCache<'_>,
    program: &[u8; 32],
    asked: &[Asked],
    prepared: &crate::pipeline::Prepared,
) -> Option<[u8; 32]> {
    let asked = asked_to_bytes(asked);
    let key = cache.key(Pass::Program, &[program, &asked]);
    let bucket = DefHash(*program);
    let whole = cache
        .entries(Pass::Program, &bucket)
        .iter()
        .find(|(k, _)| *k == key)
        .and_then(|(_, v)| unframed(v)?.get(2).copied().and_then(Layout::of))
        .is_some_and(|layout| {
            stored_chunks(cache, program, &key, layout.parts, layout.blobs()).is_some()
        });
    if whole {
        return Some(key);
    }
    let (mut meta, mut chunks, trees) = payload_of(prepared)?;
    let mut pieces = 0;
    if meta.len() > PART {
        let split: Vec<Vec<u8>> = meta.chunks(PART).map(<[u8]>::to_vec).collect();
        pieces = split.len();
        chunks.extend(split);
        meta = Vec::new();
    }
    let parts = parts_for(&chunks);
    let layout = Layout {
        parts,
        trees,
        meta: pieces,
    };
    let total = chunks.len();
    for (i, chunk) in chunks.into_iter().enumerate() {
        let k = chunk_key(cache, &key, i);
        cache.put(
            &part_bucket(cache, program, &key, parts, total, i),
            k,
            chunk,
        );
    }
    cache.put(&bucket, key, framed(&[&asked, &meta, &layout.bytes()]));
    cache.flush();
    Some(key)
}

pub(crate) fn prepared(
    entry: Entry<'_>,
    loader: &dyn Loader,
    builtins: &blue_lang_check::NameTable,
    folding: bool,
    cacheable: bool,
    prepare: impl FnOnce(&dyn Loader) -> Result<crate::pipeline::Prepared, crate::pipeline::RunError>,
) -> Result<crate::pipeline::Prepared, crate::pipeline::RunError> {
    let cache = installed().filter(|_| cacheable);
    let Some(cache) = cache else {
        return prepare(loader);
    };
    let found = crate::timings::stage(crate::timings::Stage::Resolve, || {
        let program = program_key(&cache, entry, builtins, folding)?;
        Some((program, recalled(&cache, &program, loader)))
    });
    let Some((program, hit)) = found else {
        return prepare(loader);
    };
    if let Some(prepared) = hit {
        prepared.replay_levers();
        crate::timings::count("recalled", 1);
        return Ok(prepared);
    }
    let recording = Recording::new(loader);
    let mut prepared = prepare(&recording)?;
    if recording.faithful.get() {
        let kept = crate::timings::stage(crate::timings::Stage::Erase, || {
            keep(&cache, &program, &recording.asked.borrow(), &prepared)
        });
        if let Some(key) = kept {
            prepared.identify(key);
        }
    }
    Ok(prepared)
}

/// A value derived from the program a cache entry names, kept beside it: the
/// bytes `derive` returns for `label` the first time, read back on every later
/// run of the same program. `identity` is [`crate::pipeline::Watched::identity`].
pub fn derived(identity: &[u8; 32], label: &str, derive: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    let Some(cache) = installed() else {
        return derive();
    };
    let key = cache.key(Pass::Program, &[b"derived", identity, label.as_bytes()]);
    if let Some(kept) = cache.get(Pass::Program, &DefHash(key), &key) {
        return kept;
    }
    let made = derive();
    cache.put(&DefHash(key), key, made.clone());
    cache.flush();
    made
}

fn canonical_key(cache: &CheckCache<'_>, text: &str) -> [u8; 32] {
    cache.key(Pass::Program, &[b"canonical", text.as_bytes()])
}

#[must_use]
pub fn known_canonical(text: &str) -> bool {
    installed().is_some_and(|cache| {
        let key = canonical_key(&cache, text);
        cache.get(Pass::Program, &DefHash(key), &key).is_some()
    })
}

pub fn mark_canonical(text: &str) {
    if let Some(cache) = installed() {
        let key = canonical_key(&cache, text);
        cache.put(&DefHash(key), key, b"canonical".to_vec());
        cache.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_larger_than_a_part_is_stored_in_pieces_that_each_fit_and_read_back_whole() {
        let text = "x".repeat(4096);
        let src: String = (0..2000)
            .map(|i| format!("(define (f{i}) \"{text}\")\n"))
            .collect();
        let forms = tatara_lisp::read_spanned(&src).expect("reads");
        assert!(encoded(&forms).len() > PART);
        let pieces = fitted(&forms);
        assert!(pieces.len() > 1);
        assert!(pieces.iter().all(|p| p.len() <= PART));
        let back: Vec<Spanned> = pieces
            .iter()
            .flat_map(|p| decoded(p).expect("decodes"))
            .collect();
        assert_eq!(back, forms);
    }

    #[test]
    fn a_program_whose_chunks_fit_keeps_the_layout_bytes_it_had() {
        let fits = Layout {
            parts: 5,
            trees: [CHUNKS; 3],
            meta: 0,
        };
        assert_eq!(fits.bytes(), 5u64.to_le_bytes().to_vec());
        assert_eq!(Layout::of(&fits.bytes()), Some(fits));
        for layout in [
            Layout {
                parts: 40,
                trees: [9, 20, 11],
                meta: 0,
            },
            Layout {
                parts: 29,
                trees: [CHUNKS; 3],
                meta: 5,
            },
        ] {
            assert_eq!(Layout::of(&layout.bytes()), Some(layout));
            let over = Layout {
                parts: layout.blobs() + 1,
                ..layout
            };
            assert_eq!(Layout::of(&over.bytes()), None);
        }
        assert_eq!(Layout::of(&[]), None);
    }

    #[test]
    fn a_stored_tree_reads_back_as_it_was_written_in_a_quarter_of_its_json() {
        let src = "(define (f x) (let ((y -42) (z 9223372036854775807) (n -9223372036854775808)) `(a ,x ,@y 'q :kw \"s\\n\" 1.5 #t #f nil)))";
        let mut forms = tatara_lisp::read_spanned(src).expect("reads");
        forms.push(Spanned::new(
            tatara_lisp::Span::synthetic(),
            tatara_lisp::SpannedForm::Atom(tatara_lisp::Atom::Float(f64::NAN)),
        ));
        let back = decoded(&encoded(&forms)).expect("decodes");
        assert_eq!(format!("{back:?}"), format!("{forms:?}"));
        assert_eq!(decoded(&encoded(&[])), Some(vec![]));
        let bytes = encoded(&forms);
        assert_eq!(decoded(&bytes[..bytes.len() - 1]), None);
        let json: Vec<serde_json::Value> = forms
            .iter()
            .map(blue_lang_proc::trace::form_to_json)
            .collect();
        let json = serde_json::to_vec(&json).expect("json");
        assert!(
            bytes.len() * 4 < json.len(),
            "{} bytes against {} of json",
            bytes.len(),
            json.len()
        );
    }

    #[test]
    fn the_cache_is_on_unless_named_off_and_a_bad_value_is_refused() {
        assert_eq!(enabled(None), Ok(true));
        assert_eq!(enabled(Some("off")), Ok(false));
        let refused = enabled(Some("sometimes")).expect_err("refused");
        assert!(refused.contains(ENV), "{refused}");
    }

    #[test]
    fn a_question_reads_back_as_it_was_written() {
        let asked = vec![
            Asked {
                method: "load".into(),
                args: vec![Some("moji".into())],
                answer: [7; 32],
                settled: true,
            },
            Asked {
                method: "needs".into(),
                args: vec![Some("moji".into()), None],
                answer: [9; 32],
                settled: false,
            },
        ];
        assert_eq!(asked_from_bytes(&asked_to_bytes(&asked)), Some(asked));
    }

    #[test]
    fn every_loader_question_the_recorder_writes_is_one_replay_asks() {
        struct Fixed;
        impl Loader for Fixed {
            fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
                Ok(vec![(format!("{name}.b"), "def x()\n  1\nend\n".into())])
            }
        }
        let recording = Recording::new(&Fixed);
        let _ = recording.load("a");
        let _ = recording.entry_package(Path::new("/p/x.b"));
        let _ = recording.needs("a", Some(Path::new("/p")));
        let _ = recording.version("a", None);
        let _ = recording.available();
        let _ = recording.frontend(Path::new("/p/x.b"));
        let _ = recording.roles(Path::new("/p/x.b"));
        let _ = recording.children("a");
        let _ = recording.moved("a");
        let asked = recording.asked.borrow();
        assert_eq!(asked.len(), 9);
        for a in asked.iter() {
            assert_eq!(
                answered(&Fixed, &a.method, &a.args),
                Some(a.answer),
                "{a:?}"
            );
            assert!(!a.settled, "{a:?}");
        }
    }

    #[test]
    fn a_compiled_in_answer_is_settled_by_one_question_that_is_asked_again() {
        struct Inside;
        impl Loader for Inside {
            fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
                Ok(vec![(format!("{name}.b"), String::new())])
            }
            fn compiled_in(&self, name: &str) -> bool {
                name == "inside"
            }
        }
        let recording = Recording::new(&Inside);
        let _ = recording.load("inside");
        let _ = recording.needs("inside", None);
        let _ = recording.needs("inside", Some(Path::new("/p")));
        let _ = recording.load("outside");
        let asked = recording.asked.borrow();
        let settled: Vec<(&str, bool)> = asked
            .iter()
            .map(|a| (a.method.as_str(), a.settled))
            .collect();
        assert_eq!(
            settled,
            [
                ("compiled_in", false),
                ("load", true),
                ("needs", true),
                ("needs", false),
                ("load", false),
            ]
        );
        assert_eq!(
            answered(&Inside, "compiled_in", &[Some("inside".into())]),
            Some(sum_of(&true))
        );
    }
}

fn resolved_canonical_key(cache: &CheckCache<'_>, path: &Path, text: &str) -> Option<[u8; 32]> {
    let surface = format!("{:?}", crate::host_surface::near(path).ok()?);
    Some(cache.key(
        Pass::Program,
        &[
            b"resolved canonical",
            blue_settings().as_bytes(),
            surface.as_bytes(),
            path.to_str()?.as_bytes(),
            text.as_bytes(),
        ],
    ))
}

/// The resolution-aware layout of `text`: `format` runs only when no earlier run
/// found `text` already canonical against dependencies that still answer the
/// same, and an unchanged verdict is kept for the next run.
///
/// # Errors
///
/// As `format`.
pub fn resolved_layout<E>(
    path: &Path,
    text: &str,
    loader: &dyn Loader,
    format: impl FnOnce(&dyn Loader) -> Result<String, E>,
) -> Result<String, E> {
    let Some((cache, key)) =
        installed().and_then(|c| resolved_canonical_key(&c, path, text).map(|k| (c, k)))
    else {
        return format(loader);
    };
    let bucket = DefHash(key);
    let known = cache.entries(Pass::Program, &bucket).iter().any(|(k, v)| {
        unframed(v)
            .and_then(|b| b.first().copied())
            .filter(|asked| *k == cache.key(Pass::Program, &[&key, asked]))
            .and_then(asked_from_bytes)
            .is_some_and(|asked| still_answered(&asked, loader))
    });
    if known {
        crate::timings::count("layout recalled", 1);
        return Ok(text.to_string());
    }
    let recording = Recording::new(loader);
    let formatted = format(&recording);
    if recording.faithful.get()
        && formatted
            .as_ref()
            .is_ok_and(|f| f.trim_end() == text.trim_end())
    {
        let asked = asked_to_bytes(&recording.asked.borrow());
        cache.put(
            &bucket,
            cache.key(Pass::Program, &[&key, &asked]),
            framed(&[&asked]),
        );
        cache.flush();
    }
    formatted
}
