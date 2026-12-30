//! `mondou` (問答, *question and answer*): blue's query engine.
//!
//! Every tool that needs to know something about a blue program — the
//! language server, `blue check`, a REPL, an agent — asks this crate, and
//! each answer is computed once from the same queries. Today that is milestones E1 and E2:
//!
//! | query | key | memo |
//! |---|---|---|
//! | [`Engine::parse`] | the text (SipHash, verified on a hit) | a document's revisions are bounded; a package's files are kept |
//! | [`Engine::package`] | the bidama's name | loaded once per session: a bidama is durable until a document overlaying one of its files changes |
//! | [`items`] | a parse | per analysis |
//! | scope and resolve ([`Analysis`]) | a document revision | one per revision, shared by every request against it |
//! | [`def_hash`] ([`Analysis::def_hashes`]) | the resolved tree | one per revision |
//! | [`reach`] ([`Analysis::host_reach`], [`Analysis::reach`]) | the erased tree and the call graph | one per revision |
//!
//! A call of a definition [`reach`] proves pure can be answered by its
//! `def_hash` and its arguments' encoding ([`canon`]): [`recall::Recall`]
//! holds those answers for one run and [`store::Store`] keeps them on disk
//! between runs. Both are off unless a door turns them on. The same hook
//! and store keep what each loose definition's calls showed
//! ([`witness`]), by the same `def_hash`, for `blueshift: lock invariants`.
//!
//! The check stage is the pipeline's (`blue_lang_runtime::pipeline::
//! check_entry`), handed a [`Loader`] that answers from these memos, so the
//! engine adds no second checker: what `blue check FILE` reports is what an
//! editor shows.
//!
//! The views an editor asks for — completion, definition, references,
//! rename, symbols, signatures — are computed from those queries in byte
//! offsets ([`Span`]); a transport converts positions.

pub mod canon;
mod complete;
pub mod def_hash;
pub mod docview;
pub mod facts;
mod items;
mod locals;
mod memo;
mod navigate;
mod query;
pub mod reach;
pub mod recall;
pub mod settle;
mod signature;
pub mod store;
pub mod witness;

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use blue_lang_check::names::Resolved;
use blue_lang_check::{NameTable, Namespace};
use blue_lang_runtime::pipeline::{check_entry, Checked, Checking};
use blue_lang_runtime::uses::{Entry, Loader, OneScope, ResolvedProgram, Scopes};
use blue_lang_syntax::{ParseError, Span, Spanned};

pub use complete::{Completion, CompletionKind, Tier};
pub use def_hash::{DefHash, DefHashes, DefKind, HashedDef};
pub use items::{Item, ItemKind};
pub use locals::{LocalBinding, Locals};
pub use memo::Stats;
pub use navigate::{Located, Refusal, Symbol, WorkspaceSymbol};
pub use query::{Hit, Query, QueryError, Reaches, MATCH_STEPS};
pub use reach::{HostReach, Reach, Volatility};
pub use signature::{parameters_of, Signature};

/// A parse: the spanned tree, or why there is none.
pub type Parsed = Result<Vec<Spanned>, ParseError>;

/// Which file a [`Span`] indexes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileRef {
    /// An open document, by its id.
    Document(String),
    /// A file the loader read.
    Path(PathBuf),
}

/// A bidama as the loader handed it over, with each file's text.
#[derive(Debug)]
pub struct Package {
    pub name: String,
    pub files: Vec<(String, Rc<str>)>,
    canonical: Vec<PathBuf>,
}

struct Document {
    text: Rc<str>,
    path: Option<PathBuf>,
    canonical: Option<PathBuf>,
    revision: u64,
}

/// The engine: the open documents, the loader, and the memo every query
/// reads through.
pub struct Engine {
    scopes: Box<dyn Scopes>,
    loaders: RefCell<BTreeMap<Vec<PathBuf>, Rc<dyn Loader>>>,
    memo: Rc<memo::Memo>,
    documents: BTreeMap<String, Document>,
    revision: u64,
    generation: std::cell::Cell<u64>,
    analyses: RefCell<HashMap<String, Rc<Analysis>>>,
    last_good: RefCell<HashMap<String, Rc<Analysis>>>,
    builtins: OnceCell<NameTable>,
    overlay: RefCell<BTreeMap<PathBuf, Rc<str>>>,
    repo: RefCell<HashMap<docview::Sources, Rc<docview::RepoData>>>,
}

impl Engine {
    #[must_use]
    pub fn new(loader: Box<dyn Loader>) -> Self {
        Self::with_scopes(Box::new(OneScope(Rc::from(loader))))
    }

    #[must_use]
    pub fn with_scopes(scopes: Box<dyn Scopes>) -> Self {
        Self {
            scopes,
            loaders: RefCell::new(BTreeMap::new()),
            memo: Rc::default(),
            documents: BTreeMap::new(),
            revision: 0,
            generation: std::cell::Cell::new(0),
            analyses: RefCell::new(HashMap::new()),
            last_good: RefCell::new(HashMap::new()),
            builtins: OnceCell::new(),
            overlay: RefCell::new(BTreeMap::new()),
            repo: RefCell::new(HashMap::new()),
        }
    }

    /// Open or replace a document. `path` is the file it is a buffer of, when
    /// it is one: it decides the document's bidama and where its relative
    /// paths resolve, exactly as for `blue check FILE`.
    pub fn set_document(&mut self, id: &str, path: Option<PathBuf>, text: &str) {
        self.revision += 1;
        let canonical = path.as_deref().map(canonical);
        if let Some(c) = &canonical {
            self.invalidate_path(c);
        }
        self.documents.insert(
            id.to_string(),
            Document {
                text: Rc::from(text),
                path,
                canonical,
                revision: self.revision,
            },
        );
    }

    pub fn close_document(&mut self, id: &str) {
        if let Some(doc) = self.documents.remove(id) {
            if let Some(c) = &doc.canonical {
                self.invalidate_path(c);
            }
        }
        self.analyses.borrow_mut().remove(id);
        self.last_good.borrow_mut().remove(id);
    }

    #[must_use]
    pub fn document_text(&self, id: &str) -> Option<Rc<str>> {
        self.documents.get(id).map(|d| d.text.clone())
    }

    #[must_use]
    pub fn document_ids(&self) -> Vec<String> {
        self.documents.keys().cloned().collect()
    }

    /// The document whose file is `path`, if one is open.
    #[must_use]
    pub fn document_at(&self, path: &Path) -> Option<String> {
        let c = canonical(path);
        self.documents
            .iter()
            .find(|(_, d)| d.canonical.as_deref() == Some(c.as_path()))
            .map(|(id, _)| id.clone())
    }

    pub fn set_workspace(&mut self, folders: Vec<PathBuf>) {
        self.scopes.set_workspace(folders);
        self.loaders.borrow_mut().clear();
        self.memo = Rc::default();
        self.repo.borrow_mut().clear();
        self.generation.set(self.generation.get() + 1);
    }

    #[must_use]
    pub fn scope_of(&self, path: Option<&Path>) -> Vec<PathBuf> {
        self.scopes.scope(path)
    }

    fn loader(&self, scope: &[PathBuf]) -> Rc<dyn Loader> {
        if let Some(l) = self.loaders.borrow().get(scope) {
            return l.clone();
        }
        let l = self.scopes.loader(scope);
        self.loaders.borrow_mut().insert(scope.to_vec(), l.clone());
        l
    }

    /// The other file a fix of the document `id` may edit, and its text.
    #[must_use]
    pub fn bluefile(&self, id: &str, home: blue_lang_check::Home) -> Option<(PathBuf, String)> {
        let a = self.analysis(id)?;
        if let blue_lang_check::Home::Form(i) = home {
            let program = &a.checked.as_ref()?.as_ref().ok()?.program;
            let file = program.file(program.owner_of(i)?)?;
            let path = file.path.clone()?;
            let there = path.is_file() || self.document_at(&path).is_some();
            return there.then(|| (path, file.text.to_string()));
        }
        let (path, text) = self.loader(&a.scope).bluefile(a.path.as_deref()?, home)?;
        let open = self
            .document_at(&path)
            .and_then(|id| self.document_text(&id));
        open.is_none_or(|t| *t == *text).then_some((path, text))
    }

    /// What `blue check` reports of document `id`, the fixes a request asks
    /// for not written yet: a syntax error alone, or the findings of its
    /// check. A document whose imports do not load has those of the rules
    /// that need nothing imported.
    #[must_use]
    pub fn reported(&self, id: &str) -> Vec<blue_lang_check::Diagnostic> {
        use blue_lang_runtime::pipeline;
        let Some(a) = self.analysis(id) else {
            return Vec::new();
        };
        let unread = a.parsed.as_ref().as_ref().err().cloned();
        if let Some(d) = pipeline::syntax_diagnostic_of(&a.text, unread) {
            return vec![d];
        }
        match (&a.checked, a.parsed.as_ref()) {
            (Some(Ok(c)), _) => {
                let mut found = pipeline::reported(c, &a.text);
                found.retain(|d| pipeline::in_entry(c, d.top_level));
                found
            }
            (Some(Err(_)), Ok(forms)) => blue_lang_check::check_program(forms).diagnostics,
            _ => Vec::new(),
        }
    }

    /// Every finding of document `id` with its fixes, the counted ones too,
    /// as `blue check --format json` writes them: computed when it is first
    /// asked for, then kept until the document changes.
    #[must_use]
    pub fn findings(&self, id: &str) -> Rc<Vec<blue_lang_check::Diagnostic>> {
        let Some(a) = self.analysis(id) else {
            return Rc::default();
        };
        a.findings
            .get_or_init(|| {
                let loader = memo::MemoLoader {
                    engine: self,
                    entry: &a.text,
                    scope: &a.scope,
                };
                Rc::new(self.repaired(id, &a, &loader))
            })
            .clone()
    }

    fn repaired(
        &self,
        id: &str,
        a: &Analysis,
        loader: &dyn Loader,
    ) -> Vec<blue_lang_check::Diagnostic> {
        use blue_lang_runtime::{pipeline, uses};
        let entry = Entry {
            path: a.path.as_deref(),
            text: &a.text,
        };
        if let Some(d) = pipeline::syntax_finding(entry, loader) {
            return vec![d];
        }
        let mut found = self.reported(id);
        let package = a.checked().and_then(|c| {
            let census = c.outcome.census.iter();
            let own = census.filter(|d| pipeline::in_entry(c, d.top_level));
            found.extend(own.cloned());
            c.program.file(ResolvedProgram::ENTRY)?.package.as_deref()
        });
        uses::repair(loader, entry, package, found.iter_mut().collect());
        if let (Some(c), Some(text)) = (a.checked(), self.formatted(id)) {
            pipeline::rewritten(c, &mut found, &a.text, &text);
        }
        found
    }

    /// Forget every loaded bidama holding the file at `path`: it changed on
    /// disk or in a buffer, so its next load reads it again.
    pub fn invalidate_path(&mut self, path: &Path) {
        let c = canonical(path);
        self.repo.borrow_mut().retain(|s, _| !s.holds(&c));
        if self.memo.drop_packages_holding(path) {
            self.generation.set(self.generation.get() + 1);
        }
    }

    /// Every count the memo keeps: what was computed, not what was asked.
    #[must_use]
    pub fn stats(&self) -> Stats {
        self.memo.stats()
    }

    /// `parse(text)`: one parse per distinct text.
    #[must_use]
    pub fn parse(&self, text: &str) -> Rc<Parsed> {
        self.memo.parse(text, false)
    }

    /// `package(name)`: the bidama's files, loaded once per session.
    ///
    /// # Errors
    ///
    /// The loader's reason it could not be loaded.
    pub fn package(&self, scope: &[PathBuf], name: &str) -> Result<Rc<Package>, String> {
        let overlay = |path: &Path| {
            let c = canonical(path);
            if let Some(text) = self.overlay.borrow().get(&c) {
                return Some((c, text.clone()));
            }
            self.documents
                .values()
                .find(|d| d.canonical.as_deref() == Some(c.as_path()))
                .map(|d| (c.clone(), d.text.clone()))
        };
        self.memo
            .package(self.loader(scope).as_ref(), scope, name, &overlay)
    }

    /// The bidamas the loader can enumerate.
    #[must_use]
    pub fn available(&self, scope: &[PathBuf]) -> Vec<String> {
        self.memo.available(self.loader(scope).as_ref(), scope)
    }

    /// The analysis of document `id` at its current revision: computed once,
    /// then shared by every request until the document or a bidama it loads
    /// changes.
    #[must_use]
    pub fn analysis(&self, id: &str) -> Option<Rc<Analysis>> {
        let doc = self.documents.get(id)?;
        if let Some(a) = self.analyses.borrow().get(id) {
            if a.revision == doc.revision && a.generation == self.generation.get() {
                return Some(a.clone());
            }
        }
        let mut a = self.analyse(Some(id), doc.path.clone(), doc.text.clone());
        a.revision = doc.revision;
        let a = Rc::new(a);
        self.analyses.borrow_mut().insert(id.to_string(), a.clone());
        if matches!(a.checked, Some(Ok(_))) {
            self.last_good
                .borrow_mut()
                .insert(id.to_string(), a.clone());
        }
        Some(a)
    }

    /// The newest analysis of `id` that parsed and checked, for a request
    /// made while the buffer is mid-edit.
    #[must_use]
    pub fn last_good(&self, id: &str) -> Option<Rc<Analysis>> {
        let current = self.analysis(id)?;
        if matches!(current.checked, Some(Ok(_))) {
            return Some(current);
        }
        self.last_good.borrow().get(id).cloned()
    }

    /// Run `f` as if each file of `texts` held its text: a bidama holding one
    /// is loaded with it, and loaded again from the documents afterwards.
    fn with_overlay<T>(&self, texts: &[(PathBuf, Rc<str>)], f: impl FnOnce() -> T) -> T {
        for (path, text) in texts {
            let c = canonical(path);
            self.memo.drop_packages_holding(&c);
            self.overlay.borrow_mut().insert(c, text.clone());
        }
        let out = f();
        let overlaid: Vec<PathBuf> = std::mem::take(&mut *self.overlay.borrow_mut())
            .into_keys()
            .collect();
        for c in overlaid {
            self.memo.drop_packages_holding(&c);
        }
        out
    }

    /// Analyse `text` as if it were the file at `path`, without opening it:
    /// what a rename is verified against.
    #[must_use]
    pub fn analyse_text(&self, path: Option<PathBuf>, text: &str) -> Analysis {
        self.analyse(None, path, Rc::from(text))
    }

    fn analyse(&self, id: Option<&str>, path: Option<PathBuf>, text: Rc<str>) -> Analysis {
        self.memo.count_analysis();
        let parsed = self.memo.parse(&text, false);
        let documented = self.memo.documented(&text, false);
        let scope = self.scope_of(path.as_deref());
        let checked = parsed.as_ref().as_ref().ok().map(|_| {
            let loader = memo::MemoLoader {
                engine: self,
                entry: &text,
                scope: &scope,
            };
            check_entry(
                Entry {
                    path: path.as_deref(),
                    text: &text,
                },
                &loader,
                None,
                Checking::WithTests,
            )
            .map_err(|e| e.to_string())
        });
        Analysis {
            id: id.map(str::to_string),
            revision: 0,
            generation: self.generation.get(),
            memo: self.memo.clone(),
            text,
            path,
            scope,
            parsed,
            documented,
            checked,
            resolved: OnceCell::new(),
            locals: OnceCell::new(),
            items: OnceCell::new(),
            lowered: OnceCell::new(),
            def_hashes: OnceCell::new(),
            host_reach: OnceCell::new(),
            reach: OnceCell::new(),
            erased: OnceCell::new(),
            defaults: OnceCell::new(),
            findings: OnceCell::new(),
        }
    }

    /// The interpreter's own names, for a document whose imports did not
    /// load: the builtins need no program.
    #[must_use]
    pub fn builtins(&self) -> &NameTable {
        self.builtins.get_or_init(|| {
            let mut interp = blue_lang_runtime::interpreter_hostless();
            blue_lang_runtime::inputs::install_input_primitives(
                &mut interp,
                blue_lang_runtime::Inputs::new(),
            );
            blue_lang_runtime::pipeline::builtin_names(&interp)
        })
    }

    /// The canonical text of document `id`, from the tree its revision was
    /// parsed into: `None` when it does not parse or cannot be formatted
    /// without losing a comment.
    #[must_use]
    pub fn formatted(&self, id: &str) -> Option<String> {
        let a = self.analysis(id)?;
        if let Some(Ok(checked)) = &a.checked {
            if let Some(tree) = checked.canonical_entry(&a.text) {
                return blue_lang_fmt::format_tree_lossless(&a.text, &tree).ok();
            }
        }
        let tree = a.parsed.as_ref().as_ref().ok()?;
        blue_lang_fmt::format_tree_lossless(&a.text, tree).ok()
    }

    /// `blue check --fix` on document `id`: every machine-applicable fix, then
    /// with `proofs` each suggestion one shows right ([`settle`]), then the
    /// one formatting, repeated while a fix exposes another, as the CLI does.
    /// `None` when nothing applies.
    #[must_use]
    pub fn fix_all(&self, id: &str, proofs: Option<settle::Tests<'_>>) -> Option<String> {
        let a = self.analysis(id)?;
        let original = a.text.to_string();
        let mut text = original.clone();
        let mut current = a;
        let mut limits = settle::Limits::of(&text);
        for _ in 0..if proofs.is_some() { settle::ROUNDS } else { 4 } {
            let Some(Ok(checked)) = &current.checked else {
                break;
            };
            let all: Vec<blue_lang_check::Diagnostic> = checked
                .outcome
                .diagnostics
                .iter()
                .chain(&checked.outcome.census)
                .cloned()
                .collect();
            let (fixed, applied) = blue_lang_check::fixes::apply_machine_fixes(
                &all,
                &|i| checked.program.owner_of(i) == Some(ResolvedProgram::ENTRY),
                &text,
            );
            text = if applied > 0 {
                blue_lang_fmt::format_source_lossless(&fixed).unwrap_or(fixed)
            } else if let Some(proved) = self.proved(&current, checked, proofs, &mut limits) {
                proved
            } else {
                break;
            };
            current = Rc::new(self.analyse_text(current.path.clone(), &text));
        }
        if let Some(Ok(checked)) = &current.checked {
            if let Some(tree) = checked.canonical_entry(&text) {
                if let Ok(canonical) = blue_lang_fmt::format_tree_lossless(&text, &tree) {
                    text = canonical;
                }
            }
        }
        (text != original).then_some(text)
    }

    /// The text of `a` after the suggestions a proof shows right.
    fn proved(
        &self,
        a: &Analysis,
        checked: &Checked,
        tests: Option<settle::Tests<'_>>,
        limits: &mut settle::Limits,
    ) -> Option<String> {
        let loader = memo::MemoLoader {
            engine: self,
            entry: &a.text,
            scope: &a.scope,
        };
        let site = settle::Site {
            path: a.path.as_deref(),
            loader: &loader,
            tests: Some(tests?),
            limits: *limits,
            rules: &|_| 0,
        };
        let pass = site.settle(&a.text, Some(checked), None).ok()?;
        *limits = limits.after(&pass);
        pass.text
    }

    fn analyses_of_open_documents(&self) -> Vec<Rc<Analysis>> {
        self.documents
            .keys()
            .filter_map(|id| self.analysis(id))
            .collect()
    }

    /// A file as the engine names it: an open document when one is a buffer
    /// of `path`, else the path.
    fn file_ref(&self, path: &Path) -> FileRef {
        self.document_at(path)
            .map_or_else(|| FileRef::Path(path.to_path_buf()), FileRef::Document)
    }
}

/// One document revision, through every query: the parse, the program its
/// imports resolve to, the check stage's findings and name table, and the
/// views read off them.
pub struct Analysis {
    id: Option<String>,
    revision: u64,
    generation: u64,
    memo: Rc<memo::Memo>,
    pub text: Rc<str>,
    pub path: Option<PathBuf>,
    pub scope: Vec<PathBuf>,
    pub parsed: Rc<Parsed>,
    /// The same parse with its `@doc` and `@moduledoc` nodes.
    pub documented: Rc<Parsed>,
    /// `None` when the text does not parse; `Some(Err)` when its imports do
    /// not load.
    pub checked: Option<Result<Checked, String>>,
    resolved: OnceCell<Option<Resolved>>,
    locals: OnceCell<Locals>,
    items: OnceCell<Vec<Item>>,
    lowered: OnceCell<Option<Vec<Spanned>>>,
    def_hashes: OnceCell<Option<DefHashes>>,
    host_reach: OnceCell<Option<Vec<HostReach>>>,
    reach: OnceCell<Option<Vec<Reach>>>,
    erased: OnceCell<Option<Vec<Spanned>>>,
    defaults: OnceCell<Option<Vec<blue_lang_runtime::defaults::Atom>>>,
    findings: OnceCell<Rc<Vec<blue_lang_check::Diagnostic>>>,
}

impl Analysis {
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The program through the check stage, when it got there.
    #[must_use]
    pub fn checked(&self) -> Option<&Checked> {
        self.checked.as_ref()?.as_ref().ok()
    }

    /// Every non-local reference of the program, resolved: computed on the
    /// first request that needs it.
    #[must_use]
    pub fn resolved(&self) -> Option<&Resolved> {
        self.resolved
            .get_or_init(|| self.checked().map(Checked::resolve))
            .as_ref()
    }

    /// Every definition of the program, the document's and its imports',
    /// hashed by its resolved tree ([`def_hash`]).
    #[must_use]
    pub fn def_hashes(&self) -> Option<&DefHashes> {
        self.def_hashes
            .get_or_init(|| {
                let c = self.checked()?;
                let documented = |t: &str| self.memo.documented(t, t != &*self.text);
                Some(hash_checked_with(&c.program, self.lowered()?, &documented))
            })
            .as_ref()
    }

    /// The program's top-level forms as the runtime lowers them, before type
    /// erasure: every reference to a definition written as its key.
    #[must_use]
    pub fn lowered(&self) -> Option<&[Spanned]> {
        self.lowered
            .get_or_init(|| {
                self.checked()
                    .map(|c| blue_lang_runtime::pipeline::lower(&c.program, &c.names))
            })
            .as_deref()
    }

    /// Each definition's facts and the defaults they decide
    /// ([`blue_lang_runtime::defaults::explain`]), computed on the first
    /// request that needs them.
    #[must_use]
    pub fn defaults(&self) -> Option<&[blue_lang_runtime::defaults::Atom]> {
        self.defaults
            .get_or_init(|| self.lowered().map(blue_lang_runtime::defaults::explain))
            .as_deref()
    }

    /// The default lines of the definition `key`, as hover and `blue doc` write
    /// them: `default R2: …` for a rule that fires, `R2 waits on: …` with the
    /// fact a rule lacks.
    #[must_use]
    pub fn default_lines(&self, key: &str) -> Vec<String> {
        self.defaults()
            .and_then(|atoms| atoms.iter().find(|a| a.key == key))
            .map(|a| {
                a.rules
                    .iter()
                    .map(|(id, v)| match v {
                        blue_lang_runtime::defaults::Verdict::Fires(what) => {
                            format!("default {id}: {what}")
                        }
                        blue_lang_runtime::defaults::Verdict::Missing(fact) => {
                            format!("{id} waits on: {fact}")
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// [`Self::lowered`] with its types erased: the tree the evaluator runs.
    fn erased(&self) -> Option<&[Spanned]> {
        self.erased
            .get_or_init(|| self.lowered().map(blue_lang_runtime::erase_types))
            .as_deref()
    }

    /// Every definition's host reach ([`reach::host_reach`]), in the order of
    /// [`Self::def_hashes`].
    #[must_use]
    pub fn host_reach(&self) -> Option<&[HostReach]> {
        self.host_reach
            .get_or_init(|| {
                let hashes = self.def_hashes()?;
                Some(reach::host_reach(self.erased()?, hashes))
            })
            .as_deref()
    }

    /// Whether each definition's answer is a function of its arguments
    /// alone ([`reach::reach_program`]), in the order of [`Self::def_hashes`].
    #[must_use]
    pub fn reach(&self) -> Option<&[Reach]> {
        self.reach
            .get_or_init(|| {
                let hashes = self.def_hashes()?;
                Some(reach::reach_program(self.erased()?, hashes))
            })
            .as_deref()
    }

    /// The reach of the definition top-level form `top_level` makes.
    #[must_use]
    pub fn reach_at(&self, top_level: usize) -> Option<&Reach> {
        let i = self.def_hashes()?.index_at(top_level)?;
        self.reach()?.get(i)
    }

    /// The host reach of the definition top-level form `top_level` makes.
    #[must_use]
    pub fn host_reach_at(&self, top_level: usize) -> Option<&HostReach> {
        let i = self.def_hashes()?.index_at(top_level)?;
        self.host_reach()?.get(i)
    }

    #[must_use]
    pub fn host_reach_of(&self, ns: &Namespace, name: &str) -> Option<&HostReach> {
        self.host_reach_at(self.binding(ns, name)?.top_level?)
    }

    /// The document's own top-level forms with their index in the program.
    fn entry_forms(&self) -> Vec<(usize, &Spanned)> {
        match self.checked() {
            Some(c) => c
                .program
                .forms()
                .iter()
                .enumerate()
                .filter(|(i, _)| c.program.owner_of(*i) == Some(ResolvedProgram::ENTRY))
                .collect(),
            None => match self.parsed.as_ref() {
                Ok(forms) => forms.iter().enumerate().collect(),
                Err(_) => Vec::new(),
            },
        }
    }

    /// The namespace the document's own definitions live in.
    #[must_use]
    pub fn own_namespace(&self) -> Namespace {
        match self.checked() {
            Some(c) => {
                let first = (0..c.program.forms().len())
                    .find(|i| c.program.owner_of(*i) == Some(ResolvedProgram::ENTRY));
                match first {
                    Some(i) => blue_lang_runtime::pipeline::namespace_of(&c.program, i),
                    None => match c
                        .program
                        .file(ResolvedProgram::ENTRY)
                        .and_then(|f| f.package.clone())
                    {
                        Some(p) => Namespace::Bidama(p),
                        None => Namespace::File(String::new()),
                    },
                }
            }
            None => Namespace::File(String::new()),
        }
    }

    /// Bindings below the top level: parameters, `let`s, locals.
    #[must_use]
    pub fn locals(&self, engine: &Engine) -> &Locals {
        self.locals
            .get_or_init(|| locals::index(self, engine.builtins()))
    }

    /// The document's top-level items.
    #[must_use]
    pub fn items(&self) -> &[Item] {
        self.items.get_or_init(|| match self.documented.as_ref() {
            Ok(forms) => items::of(forms),
            Err(_) => Vec::new(),
        })
    }

    /// The text of a file this analysis read.
    #[must_use]
    pub fn file_text(&self, file: &FileRef) -> Option<&str> {
        let path = match file {
            FileRef::Document(id) if Some(id) == self.id.as_ref() => return Some(&self.text),
            FileRef::Document(_) => return None,
            FileRef::Path(p) => p,
        };
        self.checked()?
            .program
            .files()
            .iter()
            .find(|f| f.path.as_deref() == Some(path.as_path()))
            .map(|f| f.text.as_str())
    }

    /// Which file top-level form `top_level` of the program came from.
    fn file_of(&self, engine: &Engine, top_level: usize) -> Option<FileRef> {
        let c = self.checked()?;
        let id = c.program.owner_of(top_level)?;
        if id == ResolvedProgram::ENTRY {
            return Some(match &self.id {
                Some(doc) => FileRef::Document(doc.clone()),
                None => FileRef::Path(self.path.clone().unwrap_or_default()),
            });
        }
        let path = c.program.file(id)?.path.clone()?;
        Some(engine.file_ref(&path))
    }

    /// The packages the document's `use` forms name, with each `use`.
    fn imports(&self) -> Vec<blue_lang_syntax::scope::Import> {
        match self.parsed.as_ref() {
            Ok(forms) => forms
                .iter()
                .filter_map(blue_lang_syntax::scope::use_targets)
                .flatten()
                .collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// Every definition of a checked `program` hashed as the engine hashes it
/// ([`Analysis::def_hashes`]): its `lowered` tree with its `@doc` text. The one
/// door, so a hash computed outside the engine (a witnessed run,
/// [`witness`]) names the same definition the engine does.
#[must_use]
pub fn hash_checked(program: &ResolvedProgram, lowered: &[Spanned]) -> DefHashes {
    hash_checked_with(program, lowered, &parse_documented)
}

fn hash_checked_with(
    program: &ResolvedProgram,
    lowered: &[Spanned],
    documented: &dyn Fn(&str) -> Rc<Parsed>,
) -> DefHashes {
    hash_documented_with(program, lowered, documented).0
}

#[must_use]
pub fn hash_checked_documented(
    program: &ResolvedProgram,
    lowered: &[Spanned],
) -> (DefHashes, HashMap<usize, String>) {
    hash_documented_with(program, lowered, &parse_documented)
}

fn hash_documented_with(
    program: &ResolvedProgram,
    lowered: &[Spanned],
    documented: &dyn Fn(&str) -> Rc<Parsed>,
) -> (DefHashes, HashMap<usize, String>) {
    let docs = program_docs_with(program, documented);
    let hashes = def_hash::hash_program_documented(lowered, &|i| docs.get(&i).cloned());
    (hashes, docs)
}

fn parse_documented(text: &str) -> Rc<Parsed> {
    Rc::new(blue_lang_syntax::parse_program_documented(text))
}

/// The `@doc` text of every documented top-level form of `program`, by its
/// index: each file's documented parse, matched to the program's forms by
/// span (a stripped definition spans its documentation).
#[must_use]
pub fn program_docs(program: &ResolvedProgram) -> HashMap<usize, String> {
    DocSources::of(program).docs()
}

fn program_docs_with(
    program: &ResolvedProgram,
    documented: &dyn Fn(&str) -> Rc<Parsed>,
) -> HashMap<usize, String> {
    DocSources::of(program).docs_with(documented)
}

/// What [`program_docs`] reads of a program, owned: each file's text and
/// each top-level form's file and span. Taken when a run starts, so the
/// parse it needs waits until an identity is asked for
/// ([`def_hash::identify`]).
pub(crate) struct DocSources {
    files: Vec<(blue_lang_runtime::uses::FileId, String)>,
    forms: Vec<(Option<blue_lang_runtime::uses::FileId>, Span)>,
}

impl DocSources {
    pub(crate) fn of(program: &ResolvedProgram) -> Self {
        Self {
            files: program
                .files()
                .iter()
                .map(|f| (f.id, f.text.clone()))
                .collect(),
            forms: program
                .forms()
                .iter()
                .enumerate()
                .map(|(i, f)| (program.owner_of(i), f.span))
                .collect(),
        }
    }

    pub(crate) fn docs(&self) -> HashMap<usize, String> {
        self.docs_with(&parse_documented)
    }

    fn docs_with(&self, documented: &dyn Fn(&str) -> Rc<Parsed>) -> HashMap<usize, String> {
        let mut out = HashMap::new();
        for (id, text) in &self.files {
            let parsed = documented(text);
            let Ok(documented) = parsed.as_ref() else {
                continue;
            };
            let texts: HashMap<Span, &str> = documented
                .iter()
                .filter_map(|f| blue_lang_syntax::doc::documented(f).map(|(t, _)| (f.span, t)))
                .collect();
            if texts.is_empty() {
                continue;
            }
            for (i, (owner, span)) in self.forms.iter().enumerate() {
                if *owner == Some(*id) {
                    if let Some(t) = texts.get(span) {
                        out.insert(i, (*t).to_string());
                    }
                }
            }
        }
        out
    }
}

pub(crate) fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The span `node` names `name` at: a qualified reference (`retsu::first`)
/// is renamed or pointed at by its last part.
fn name_span(text: &str, span: Span, name: &str) -> Span {
    let part = blue_lang_syntax::qualified(name).map_or(name, |(_, n)| n);
    match text.get(span.start..span.end) {
        Some(written) if written.ends_with(part) => Span::new(span.end - part.len(), span.end),
        _ => span,
    }
}
