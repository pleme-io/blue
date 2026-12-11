use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use blue_lang_syntax::{Atom, Spanned, SpannedForm};

use crate::def_hash::DefHash;

pub const DOMAIN: &str = "blue check v1";

pub const ENV: &str = "BLUE_CHECK_CACHE";

#[must_use]
pub fn parse(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "on" | "1" | "true" | "yes" => Some(true),
        "off" | "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

pub fn enabled(value: Option<&str>) -> Result<bool, String> {
    switched(ENV, value)
}

pub fn switched(env: &str, value: Option<&str>) -> Result<bool, String> {
    match value {
        None => Ok(true),
        Some(v) => {
            parse(v).ok_or_else(|| format!("{env} is \"{v}\"; it takes on (the default) or off"))
        }
    }
}

pub trait CheckStore {
    fn load(&self, bucket: &DefHash) -> HashMap<[u8; 32], Vec<u8>>;
    fn append(&self, bucket: &DefHash, entries: &[([u8; 32], Vec<u8>)]);

    /// The engine identity this store keeps entries under, asked when a
    /// check first runs ([`install_deferred`]); `None` when the store cannot
    /// be opened, and then no check is cached.
    fn identity(&self) -> Option<[u8; 32]> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pass {
    Resolve,
    Names,
    Rule,
    Fold,
    Saturate,
    Program,
}

impl Pass {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Resolve => "resolve",
            Self::Names => "names",
            Self::Rule => "rule",
            Self::Fold => "fold",
            Self::Saturate => "saturate",
            Self::Program => "program",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub asked: usize,
    pub checked: Vec<usize>,
}

impl Tally {
    #[must_use]
    pub fn reused(&self) -> usize {
        self.asked.saturating_sub(self.checked.len())
    }
}

type Entries = HashMap<[u8; 32], Vec<u8>>;

type Installed = (&'static (dyn CheckStore + Sync), Option<[u8; 32]>);

static INSTALLED: std::sync::OnceLock<Installed> = std::sync::OnceLock::new();

/// Make `store` the check cache of every check this process runs through
/// [`crate::pipeline::check_entry`] or [`crate::pipeline::run`]'s stages.
/// The first store installed stays; returns whether this one was.
pub fn install(store: &'static (dyn CheckStore + Sync), identity: [u8; 32]) -> bool {
    INSTALLED.set((store, Some(identity))).is_ok()
}

/// [`install`], with the identity asked of the store when a check first
/// runs ([`CheckStore::identity`]), so a command that checks nothing opens
/// and hashes nothing.
pub fn install_deferred(store: &'static (dyn CheckStore + Sync)) -> bool {
    INSTALLED.set((store, None)).is_ok()
}

/// A fresh cache over the installed store, or `None` when none is installed
/// or its store has no identity.
#[must_use]
pub fn installed() -> Option<CheckCache<'static>> {
    let (store, identity) = INSTALLED.get()?;
    let identity = identity.or_else(|| store.identity())?;
    Some(CheckCache::new(*store, identity))
}

thread_local! {
    static PENDING_PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The entries [`CheckCache::get`] has compared a key against among the
/// results not yet flushed, on this thread.
#[must_use]
pub fn pending_probes() -> usize {
    PENDING_PROBES.with(std::cell::Cell::get)
}

pub struct CheckCache<'s> {
    store: &'s (dyn CheckStore + Sync),
    identity: [u8; 32],
    loaded: RefCell<HashMap<DefHash, Entries>>,
    pending: RefCell<BTreeMap<DefHash, Vec<([u8; 32], Vec<u8>)>>>,
    pending_at: RefCell<HashMap<DefHash, HashMap<[u8; 32], usize>>>,
    tally: RefCell<BTreeMap<Pass, Tally>>,
}

fn length_prefixed(h: &mut blake3::Hasher, part: &[u8]) {
    h.update(&(part.len() as u64).to_le_bytes());
    h.update(part);
}

#[must_use]
pub fn digest(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key("blue check read v1");
    for p in parts {
        length_prefixed(&mut h, p);
    }
    *h.finalize().as_bytes()
}

#[must_use]
pub fn tree_digest(form: &Spanned) -> [u8; 32] {
    let mut bytes = Vec::new();
    tree_into(form, form.span, &mut bytes);
    let mut h = blake3::Hasher::new_derive_key("blue check tree v1");
    h.update(&bytes);
    *h.finalize().as_bytes()
}

fn prefixed(h: &mut Vec<u8>, part: &[u8]) {
    h.extend_from_slice(&(part.len() as u64).to_le_bytes());
    h.extend_from_slice(part);
}

fn tree_into(form: &Spanned, base: tatara_lisp::Span, h: &mut Vec<u8>) {
    if form.span == tatara_lisp::Span::synthetic() {
        h.extend_from_slice(&[0]);
    } else {
        h.extend_from_slice(&[1]);
        h.extend_from_slice(&(form.span.start.wrapping_sub(base.start) as u64).to_le_bytes());
        h.extend_from_slice(&(form.span.end.wrapping_sub(base.start) as u64).to_le_bytes());
    }
    match &form.form {
        SpannedForm::Nil => {
            h.extend_from_slice(&[10]);
        }
        SpannedForm::Atom(a) => match a {
            Atom::Symbol(s) => {
                h.extend_from_slice(&[11]);
                prefixed(h, s.as_bytes());
            }
            Atom::Keyword(s) => {
                h.extend_from_slice(&[12]);
                prefixed(h, s.as_bytes());
            }
            Atom::Str(s) => {
                h.extend_from_slice(&[13]);
                prefixed(h, s.as_bytes());
            }
            Atom::Int(n) => {
                h.extend_from_slice(&[14]);
                h.extend_from_slice(&n.to_le_bytes());
            }
            Atom::Float(f) => {
                h.extend_from_slice(&[15]);
                h.extend_from_slice(&f.to_bits().to_le_bytes());
            }
            Atom::Bool(b) => {
                h.extend_from_slice(&[16, u8::from(*b)]);
            }
        },
        SpannedForm::List(items) => {
            h.extend_from_slice(&[17]);
            h.extend_from_slice(&(items.len() as u64).to_le_bytes());
            for i in items {
                tree_into(i, base, h);
            }
        }
        SpannedForm::Quote(i) => {
            h.extend_from_slice(&[18]);
            tree_into(i, base, h);
        }
        SpannedForm::Quasiquote(i) => {
            h.extend_from_slice(&[19]);
            tree_into(i, base, h);
        }
        SpannedForm::Unquote(i) => {
            h.extend_from_slice(&[20]);
            tree_into(i, base, h);
        }
        SpannedForm::UnquoteSplice(i) => {
            h.extend_from_slice(&[21]);
            tree_into(i, base, h);
        }
    }
}

impl<'s> CheckCache<'s> {
    #[must_use]
    pub fn new(store: &'s (dyn CheckStore + Sync), identity: [u8; 32]) -> Self {
        Self {
            store,
            identity,
            loaded: RefCell::new(HashMap::new()),
            pending: RefCell::new(BTreeMap::new()),
            pending_at: RefCell::new(HashMap::new()),
            tally: RefCell::new(BTreeMap::new()),
        }
    }

    #[must_use]
    pub fn key(&self, pass: Pass, parts: &[&[u8]]) -> [u8; 32] {
        let mut h = blake3::Hasher::new_derive_key(DOMAIN);
        length_prefixed(&mut h, &self.identity);
        length_prefixed(&mut h, pass.name().as_bytes());
        for p in parts {
            length_prefixed(&mut h, p);
        }
        *h.finalize().as_bytes()
    }

    #[must_use]
    pub fn get(&self, pass: Pass, bucket: &DefHash, key: &[u8; 32]) -> Option<Vec<u8>> {
        self.tally.borrow_mut().entry(pass).or_default().asked += 1;
        PENDING_PROBES.with(|n| n.set(n.get() + 1));
        let at = self
            .pending_at
            .borrow()
            .get(bucket)
            .and_then(|p| p.get(key).copied());
        if let Some(at) = at {
            return self.pending.borrow().get(bucket).map(|p| p[at].1.clone());
        }
        let mut loaded = self.loaded.borrow_mut();
        loaded
            .entry(*bucket)
            .or_insert_with(|| self.store.load(bucket))
            .get(key)
            .cloned()
    }

    #[must_use]
    pub fn entries(&self, pass: Pass, bucket: &DefHash) -> Vec<([u8; 32], Vec<u8>)> {
        self.tally.borrow_mut().entry(pass).or_default().asked += 1;
        let mut loaded = self.loaded.borrow_mut();
        let mut out: Vec<([u8; 32], Vec<u8>)> = loaded
            .entry(*bucket)
            .or_insert_with(|| self.store.load(bucket))
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect();
        if let Some(pending) = self.pending.borrow().get(bucket) {
            out.extend(pending.iter().cloned());
        }
        out
    }

    pub fn prefetch(&self, buckets: &[DefHash]) {
        let wanted: BTreeSet<DefHash> = {
            let loaded = self.loaded.borrow();
            buckets
                .iter()
                .filter(|b| !loaded.contains_key(b))
                .copied()
                .collect()
        };
        if wanted.len() < 2 {
            return;
        }
        let store = self.store;
        let found: Vec<(DefHash, Entries)> = std::thread::scope(|scope| {
            let loads: Vec<_> = wanted
                .iter()
                .map(|b| scope.spawn(move || (*b, store.load(b))))
                .collect();
            loads.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        self.loaded.borrow_mut().extend(found);
    }

    pub fn put(&self, bucket: &DefHash, key: [u8; 32], value: Vec<u8>) {
        let mut pending = self.pending.borrow_mut();
        let entries = pending.entry(*bucket).or_default();
        self.pending_at
            .borrow_mut()
            .entry(*bucket)
            .or_default()
            .entry(key)
            .or_insert(entries.len());
        entries.push((key, value));
    }

    pub fn checked(&self, pass: Pass, top_level: usize) {
        self.tally
            .borrow_mut()
            .entry(pass)
            .or_default()
            .checked
            .push(top_level);
    }

    #[must_use]
    pub fn tally(&self, pass: Pass) -> Tally {
        self.tally.borrow().get(&pass).cloned().unwrap_or_default()
    }

    pub fn flush(&self) {
        let pending = std::mem::take(&mut *self.pending.borrow_mut());
        self.pending_at.borrow_mut().clear();
        for (bucket, entries) in pending {
            self.store.append(&bucket, &entries);
            if let Some(l) = self.loaded.borrow_mut().get_mut(&bucket) {
                l.extend(entries);
            }
        }
    }
}

pub(crate) struct FormMemo<'c, 's> {
    pub cache: &'c CheckCache<'s>,
    pub pass: Pass,
    pub keys: Vec<([u8; 32], DefHash)>,
}

impl blue_lang_check::walk_cache::WalkMemo for FormMemo<'_, '_> {
    fn recall(&mut self, top_level: usize) -> Option<Vec<u8>> {
        let (key, bucket) = self.keys.get(top_level)?;
        self.cache.get(self.pass, bucket, key)
    }

    fn keep(&mut self, top_level: usize, value: Vec<u8>) {
        if let Some((key, bucket)) = self.keys.get(top_level) {
            self.cache.put(bucket, *key, value);
        }
    }

    fn walked(&mut self, top_level: usize) {
        self.cache.checked(self.pass, top_level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_digest_is_the_one_stored_keys_were_made_with() {
        let tree = blue_lang_syntax::parse_program_tree(
            "def f(x, ys)\n  append([x, :k, \"s\", 1.5, true, nil], ys)\nend\n",
        )
        .unwrap();
        let hex: String = tree_digest(&tree[0])
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hex,
            "2abeca1d6a2240ce3bcd248e277cd39fcaf2d483a3ed2ba49e7e7bf9121bf99d"
        );
    }

    #[test]
    fn the_cache_is_on_unless_named_off() {
        assert_eq!(enabled(None), Ok(true));
        for on in ["", "on", "1", "true", "YES"] {
            assert_eq!(parse(on), Some(true), "{on}");
        }
        for off in ["off", "0", "false", "no"] {
            assert_eq!(parse(off), Some(false), "{off}");
        }
        assert!(enabled(Some("store")).is_err());
    }

    #[test]
    fn a_pending_result_is_found_in_one_probe_however_many_share_its_bucket() {
        struct Nothing;
        impl CheckStore for Nothing {
            fn load(&self, _: &DefHash) -> HashMap<[u8; 32], Vec<u8>> {
                HashMap::new()
            }
            fn append(&self, _: &DefHash, _: &[([u8; 32], Vec<u8>)]) {}
        }
        let cache = CheckCache::new(&Nothing, [1; 32]);
        let bucket = DefHash([7; 32]);
        let keys: Vec<[u8; 32]> = (0..500u32)
            .map(|i| cache.key(Pass::Names, &[&i.to_le_bytes()]))
            .collect();
        for (i, k) in keys.iter().enumerate() {
            cache.put(&bucket, *k, vec![i as u8]);
        }
        cache.put(&bucket, keys[3], vec![9]);
        let before = pending_probes();
        for (i, k) in keys.iter().enumerate() {
            assert_eq!(cache.get(Pass::Names, &bucket, k), Some(vec![i as u8]));
        }
        assert_eq!(pending_probes() - before, keys.len());
    }

    #[test]
    fn a_key_moves_with_the_identity_the_pass_and_each_part() {
        struct Nothing;
        impl CheckStore for Nothing {
            fn load(&self, _: &DefHash) -> HashMap<[u8; 32], Vec<u8>> {
                HashMap::new()
            }
            fn append(&self, _: &DefHash, _: &[([u8; 32], Vec<u8>)]) {}
        }
        let a = CheckCache::new(&Nothing, [1; 32]);
        let b = CheckCache::new(&Nothing, [2; 32]);
        let k = a.key(Pass::Names, &[b"x", b"y"]);
        assert_ne!(k, b.key(Pass::Names, &[b"x", b"y"]));
        assert_ne!(k, a.key(Pass::Resolve, &[b"x", b"y"]));
        assert_ne!(k, a.key(Pass::Names, &[b"xy"]));
        assert_eq!(k, a.key(Pass::Names, &[b"x", b"y"]));
    }
}
