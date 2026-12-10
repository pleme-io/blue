use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use tatara_lisp::Spanned;

use crate::check_cache::{digest, CheckCache, Pass};
use crate::def_hash::DefHash;
use crate::uses::{Entry, Frontend, Loader, PackageMove, Role};

pub const ENV: &str = "BLUE_PROGRAM_CACHE";

const FORMAT: &[u8] = b"blue program v2";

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
    let trees: Vec<serde_json::Value> = chunk
        .iter()
        .map(blue_lang_proc::trace::form_to_json)
        .collect();
    serde_json::to_vec(&trees).unwrap_or_default()
}

fn decoded(bytes: &[u8]) -> Option<Vec<Spanned>> {
    let trees: Vec<serde_json::Value> = serde_json::from_slice(bytes).ok()?;
    trees
        .iter()
        .map(|t| blue_lang_proc::trace::form_from_json(t).ok())
        .collect()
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

fn payload_of(prepared: &crate::pipeline::Prepared) -> Option<(Vec<u8>, Vec<Vec<u8>>)> {
    let (meta, trees) = prepared.parts()?;
    let meta = serde_json::to_vec(&meta).ok()?;
    let chunks: Vec<&[Spanned]> = trees.iter().flat_map(|t| chunked(t)).collect();
    let encoded = on_workers(chunks.len(), |i| encoded(chunks[i]))?;
    Some((meta, encoded))
}

const PART: usize = 4 << 20;

fn chunk_key(cache: &CheckCache<'_>, entry: &[u8; 32], i: usize) -> [u8; 32] {
    cache.key(Pass::Program, &[b"chunk", entry, &(i as u64).to_le_bytes()])
}

fn parts_for(chunks: &[Vec<u8>]) -> usize {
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
    i: usize,
) -> DefHash {
    if parts == 1 {
        return DefHash(*program);
    }
    let part = (i * parts / (3 * CHUNKS)) as u64;
    DefHash(cache.key(Pass::Program, &[b"part", entry, &part.to_le_bytes()]))
}

fn parts_of(bytes: &[u8]) -> Option<usize> {
    let parts = usize::try_from(u64::from_le_bytes(bytes.try_into().ok()?)).ok()?;
    (1..=3 * CHUNKS).contains(&parts).then_some(parts)
}

fn stored_chunks(
    cache: &CheckCache<'_>,
    program: &[u8; 32],
    entry: &[u8; 32],
    parts: usize,
) -> Option<Vec<Vec<u8>>> {
    let buckets: Vec<DefHash> = (0..3 * CHUNKS)
        .map(|i| part_bucket(cache, program, entry, parts, i))
        .collect();
    cache.prefetch(&buckets);
    (0..3 * CHUNKS)
        .map(|i| {
            let k = chunk_key(cache, entry, i);
            cache.get(
                Pass::Program,
                &part_bucket(cache, program, entry, parts, i),
                &k,
            )
        })
        .collect()
}

fn prepared_of(
    meta: &[u8],
    trees: Option<Vec<Option<Vec<Spanned>>>>,
) -> Option<crate::pipeline::Prepared> {
    let meta: serde_json::Value = serde_json::from_slice(meta).ok()?;
    let mut trees = trees?.into_iter();
    let mut tree = || -> Option<Vec<Spanned>> {
        let mut out = Vec::new();
        for _ in 0..CHUNKS {
            out.extend(trees.next()??);
        }
        Some(out)
    };
    let forms = tree()?;
    let lowered = tree()?;
    let erased = tree()?;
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
        let Some(chunks) =
            parts_of(parts).and_then(|parts| stored_chunks(cache, program, &key, parts))
        else {
            continue;
        };
        let (same, trees) = std::thread::scope(|scope| {
            let trees = scope.spawn(|| on_workers(chunks.len(), |i| decoded(&chunks[i])));
            (still_answered(&asked, loader), trees.join().ok().flatten())
        });
        if !same {
            continue;
        }
        return prepared_of(meta, trees);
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
) {
    let asked = asked_to_bytes(asked);
    let key = cache.key(Pass::Program, &[program, &asked]);
    let bucket = DefHash(*program);
    let whole = cache
        .entries(Pass::Program, &bucket)
        .iter()
        .find(|(k, _)| *k == key)
        .and_then(|(_, v)| unframed(v)?.get(2).copied().and_then(parts_of))
        .is_some_and(|parts| stored_chunks(cache, program, &key, parts).is_some());
    if whole {
        return;
    }
    let Some((meta, chunks)) = payload_of(prepared) else {
        return;
    };
    let parts = parts_for(&chunks);
    for (i, chunk) in chunks.into_iter().enumerate() {
        let k = chunk_key(cache, &key, i);
        cache.put(&part_bucket(cache, program, &key, parts, i), k, chunk);
    }
    cache.put(
        &bucket,
        key,
        framed(&[&asked, &meta, &(parts as u64).to_le_bytes()]),
    );
    cache.flush();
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
    let prepared = prepare(&recording)?;
    if recording.faithful.get() {
        crate::timings::stage(crate::timings::Stage::Erase, || {
            keep(&cache, &program, &recording.asked.borrow(), &prepared);
        });
    }
    Ok(prepared)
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
