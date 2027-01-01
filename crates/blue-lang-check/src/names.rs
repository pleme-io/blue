//! Static name resolution: rules [`B0001`](crate::Code::B0001) (unbound name),
//! [`B0002`](crate::Code::B0002) (unused binding) and
//! [`B0009`](crate::Code::B0009) (ambiguous name).
//!
//! ## Why this exists
//!
//! Before it, a typo inside a function that did not run — `lenght(xs)` in an
//! error branch — passed `blue check`, `blue run` and `blue test`, and failed
//! only when that branch was finally taken, in production. The runtime does
//! resolve every name, but only the names on the path it executes.
//!
//! ## The table is scopes keyed (namespace, name), resolved by TIER
//!
//! [`NameTable`] is **not** one merged map. It is a list of [`Scope`]s, each
//! labelled with the [`Namespace`] its names belong to: the entry file's own
//! definitions, each imported bidama's (under the bidama's name), the test
//! harness's, then blue's builtins split by arbiter (special forms, macros,
//! values). Locals sit in front of all of it, on the walker's own stack.
//!
//! A reference resolves by [`RESOLUTION_ORDER`], the one place the priority is
//! written down:
//!
//! | tier | holds | relative to the referencing form |
//! |---|---|---|
//! | [`Tier::Local`] | parameters and local bindings, innermost first | its enclosing frames |
//! | [`Tier::Own`] | definitions in the same file (entry) or bidama | its own namespace |
//! | [`Tier::Imported`] | the names the file lists in its `use` forms (`use("retsu", [:first])`) | its own file's imports |
//! | [`Tier::Builtin`] | harness names, special forms, macros, runtime values | the interpreter |
//!
//! The first tier holding the name wins, deterministically: an own definition
//! beats a listed one, a listed one beats a builtin. **Two namespaces in the
//! SAME tier holding it is [`B0009`](crate::Code::B0009)**, an error: two `use`
//! forms listing one name. No tier holding it is
//! [`B0001`](crate::Code::B0001), with did-you-mean candidates that each name
//! their namespace — or [`B0012`](crate::Code::B0012) when a bidama the file's
//! imports loaded defines it. A qualified name (`retsu::first`, `blue::first`)
//! bypasses the tiers and is exact. A `use("x")` with no list makes only
//! `x::name` reachable; a transitive bidama is not visible at all.
//!
//! ## The runtime binds what the table resolved
//!
//! `pipeline::lower` evaluates the RESOLVED tree ([`Resolved::resolved_tree`]
//! under [`Rule::Namespaced`]): every definition runs under its [`key`]
//! (`retsu/first`, `%root/f`) and every reference to it as that key, and a
//! builtin stays bare. Keys cannot collide across namespaces, so a bidama's
//! `first` no longer replaces the builtin for files that did not list it, and
//! an importer's `helper` no longer replaces a bidama's own
//! (`blue-lang-runtime/tests/resolution_order.rs` pins both agreements; until
//! 2026-09-29 it pinned them as divergences of one global environment).
//!
//! ## Which arbiter a HEAD answers to
//!
//! A special form is in no tier and wins. A program definition the tiers reach
//! beats a builtin macro of the same name (it is keyed apart from it now, so it
//! can exist beside it); otherwise a macro beats a value, as the evaluator
//! consults them.
//!
//! For the head of a call, the evaluator does not consult scopes in order: a
//! special form wins over everything, then a macro wins over any binding of the
//! same name, and only then is the environment searched (`Interpreter::
//! resolve_head` documents the three arbiters). [`NameTable::head_kind`]
//! answers in that order, so the walker treats `if` as a special form even
//! where a local named `if` could exist, exactly as the evaluator would.
//!
//! ## What the walker knows about each form
//!
//! It walks the tree the parser produced (annotations intact), with the
//! binding rules of tatara-lisp's special forms: `lambda` and `define`
//! introduce parameters; `let`, `let*` and `letrec` their bindings; `try`'s
//! `catch` clause its variable; a `define` inside a body binds in that body's
//! frame, including through `if`, `cond` and `begin`, which open no frame of
//! their own. `quote` is data and is not walked; inside a quasiquote only the
//! `unquote`d parts are code.
//!
//! **A call to a macro is opaque.** Its arguments are syntax the macro may
//! rebind or never evaluate, so names inside them are marked as read (no
//! false "unused" on a variable a macro consumes) but never reported unbound.
//! This is a scoped leniency, not a hole in the rule: it covers only a
//! macro's argument forms, and blue's own lowering calls no macro.

use std::collections::{BTreeMap, BTreeSet};

use blue_lang_syntax::scope::{self, BinderKind, HeadKind, Scopes};
use tatara_lisp::{Atom, Span, Spanned, SpannedForm};

use crate::rules::Code;
use crate::suggest;
use crate::{Applicability, Diagnostic, Edit, Fix};

/// A resolution priority level. See [`RESOLUTION_ORDER`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// A binding of an enclosing function, `let` or `catch`.
    Local,
    /// A definition in the referencing form's own file or bidama.
    Own,
    /// A name the referencing file's `use` forms list.
    Imported,
    /// What the interpreter binds before the program runs.
    Builtin,
}

/// **The resolution priority, as data.** The first tier that holds a name
/// wins; two namespaces in one tier is an ambiguity. The namespace track
/// re-points this list and [`Namespace::tier`], not the walker.
pub const RESOLUTION_ORDER: [Tier; 4] = [Tier::Local, Tier::Own, Tier::Imported, Tier::Builtin];

pub use blue_lang_syntax::BUILTIN_QUALIFIER;

fn captured_by_lowering(name: &str, tier: Tier) -> bool {
    matches!(tier, Tier::Own | Tier::Imported) && blue_lang_syntax::LOWERED_HEADS.contains(&name)
}

/// Where a name lives. The unit a qualified name selects.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Namespace {
    /// A parameter or binding of an enclosing function, `let`, or `catch`.
    Local,
    /// The file being checked, by the label it is reported under.
    File(String),
    /// An imported bidama, by the name `use` was given.
    Bidama(String),
    /// Names only the test harness binds (`blue-assert`).
    Harness,
    /// tatara-lisp's special forms: `if`, `lambda`, `define`, …
    SpecialForm,
    /// Macros the runtime registers.
    Macro,
    /// Every value the runtime binds: primitives, the stdlib, blue's core.
    Builtin,
}

impl std::fmt::Display for Namespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Namespace::Local => f.write_str("local"),
            Namespace::File(_) => f.write_str("this file"),
            Namespace::Bidama(b) => write!(f, "bidama `{b}`"),
            Namespace::Harness => f.write_str("test harness"),
            Namespace::SpecialForm => f.write_str("special form"),
            Namespace::Macro => f.write_str("builtin macro"),
            Namespace::Builtin => f.write_str("builtin"),
        }
    }
}

impl Namespace {
    /// The tier this namespace sits in for a reference made from `own`.
    #[must_use]
    pub fn tier(&self, own: &Namespace) -> Tier {
        match self {
            Namespace::Local => Tier::Local,
            Namespace::File(_) | Namespace::Bidama(_) if self == own => Tier::Own,
            Namespace::File(_) | Namespace::Bidama(_) => Tier::Imported,
            Namespace::Harness | Namespace::SpecialForm | Namespace::Macro | Namespace::Builtin => {
                Tier::Builtin
            }
        }
    }
}

/// What a reference resolved to.
#[derive(Debug)]
pub enum Resolution<'t> {
    Found {
        tier: Tier,
        scope: &'t Scope,
        binding: &'t Binding,
    },
    /// More than one namespace in the first tier that holds the name.
    Ambiguous {
        tier: Tier,
        namespaces: Vec<&'t Namespace>,
    },
    Unbound,
}

/// Which of the evaluator's three arbiters a name is bound by: the binder
/// grammar's own [`HeadKind`], so the walker and the table cannot disagree.
pub use blue_lang_syntax::scope::HeadKind as ScopeKind;

/// One bound name.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub name: String,
    pub kind: ScopeKind,
    /// Where it is defined, when it is defined in source.
    pub span: Option<Span>,
    /// The top-level form that defines it, when it is defined in source.
    pub top_level: Option<usize>,
    pub nullary: bool,
}

/// One namespace's names.
#[derive(Clone, Debug)]
pub struct Scope {
    pub namespace: Namespace,
    bindings: BTreeMap<String, Binding>,
    /// Second names for definitions, from the bidama's `legacy_names`.
    aliases: BTreeMap<String, Alias>,
    /// What each moved name's alias names: the definition in its new home.
    moved: BTreeMap<String, Binding>,
}

/// A second name for one definition (`legacy_names`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias {
    /// The definition it names.
    pub canonical: String,
    /// A bridge for callers still on the old, prefixed spelling (`lc_hours`
    /// for `hours`): open only inside its window, and reported (B0021) while
    /// it is. Otherwise the stripped name of a definition that keeps its
    /// prefix (`count` for `q_count`), valid for good.
    pub bridge: bool,
    /// Whether it resolves: a bridge outside its window does not, and is kept
    /// only as the ledger a late caller's fix is read from.
    pub open: bool,
    /// The `legacy_names` version it dates from.
    pub since: String,
    /// The bidama the definition moved to, when it moved: `canonical` is
    /// that bidama's name, and this one no longer defines it.
    pub home: Option<String>,
    /// A retired word's replacement arguments, appended after the caller's:
    /// the alias never resolves, and every call's fix writes them.
    pub append: Option<String>,
}

impl Alias {
    /// How a caller spells what this alias names, from bidama `pkg`'s side.
    #[must_use]
    pub fn spelled(&self, pkg: &str) -> String {
        format!(
            "{}::{}",
            blue_lang_syntax::spell_level(self.home.as_deref().unwrap_or(pkg)),
            self.canonical
        )
    }
}

impl Scope {
    #[must_use]
    pub fn new(namespace: Namespace) -> Self {
        Self {
            namespace,
            bindings: BTreeMap::new(),
            aliases: BTreeMap::new(),
            moved: BTreeMap::new(),
        }
    }

    /// Give a definition a second name.
    pub fn alias(&mut self, name: String, alias: Alias) {
        self.aliases.entry(name).or_insert(alias);
    }

    /// Keep `name` as an alias of a definition another bidama now holds:
    /// `binding` is that definition, as its home scope binds it.
    pub fn alias_moved(&mut self, name: String, alias: Alias, binding: Binding) {
        if !self.aliases.contains_key(&name) {
            self.moved.insert(name.clone(), binding);
            self.aliases.insert(name, alias);
        }
    }

    /// The namespace `name`, looked up here, lands in: this one, or the home
    /// of a moved definition.
    #[must_use]
    pub fn namespace_of_name(&self, name: &str) -> Namespace {
        match self.aliases.get(name).and_then(|a| a.home.as_ref()) {
            Some(home) if !self.bindings.contains_key(name) => Namespace::Bidama(home.clone()),
            _ => self.namespace.clone(),
        }
    }

    /// The alias `name` is, open or not.
    #[must_use]
    pub fn alias_of(&self, name: &str) -> Option<&Alias> {
        self.aliases.get(name)
    }

    /// Bind a name. A second binding of the same name keeps the first: that
    /// is where a reader should be sent.
    pub fn bind(&mut self, binding: Binding) {
        let nullary = binding.nullary;
        self.bindings
            .entry(binding.name.clone())
            .and_modify(|b| b.nullary &= nullary)
            .or_insert(binding);
    }

    /// The binding `name` names: a definition, or the definition an open
    /// alias names (one definition, two names).
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Binding> {
        self.bindings.get(name).or_else(|| {
            self.aliases
                .get(name)
                .filter(|a| a.open)
                .and_then(|a| match a.home {
                    Some(_) => self.moved.get(name),
                    None => self.bindings.get(&a.canonical),
                })
        })
    }

    pub fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.bindings.values()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }
}

/// Every non-local scope, in resolution order.
#[derive(Clone, Debug, Default)]
pub struct NameTable {
    scopes: Vec<Scope>,
    /// For each program-defined name, the namespace of the definition that
    /// is evaluated LAST — the one today's single global environment binds.
    last_definer: BTreeMap<String, (usize, Namespace)>,
    /// The file each top-level form came from, and what each file imports.
    form_file: Vec<usize>,
    imports: BTreeMap<usize, FileImports>,
    /// Each bidama's declared `needs`, where its Bluefile was read.
    needs: BTreeMap<String, BTreeSet<String>>,
    /// The bidamas each bidama's files `use`.
    pkg_uses: BTreeMap<String, BTreeSet<String>>,
    /// Each bidama's declared legacy prefix (`legacy_names`).
    legacy_prefix: BTreeMap<String, String>,
    flat_era: BTreeMap<String, BTreeMap<String, bool>>,
    /// Every level the program loaded, one that defines nothing included.
    levels: BTreeSet<String>,
    /// Each file's path, and each bidama's distribution root: whether a
    /// reference is inside the distribution a bidama ships in (B0021).
    file_paths: BTreeMap<usize, String>,
    pkg_roots: BTreeMap<String, String>,
    /// B0022 findings from [`NameTable::apply_legacy`], reported by the check.
    legacy_findings: Vec<Diagnostic>,
    spelled_bare: Option<BTreeSet<String>>,
    /// The `use` forms loaded through a moved bidama's bridge (B0074).
    bridges: Vec<PackageBridge>,
}

/// One import the resolver loaded through a moved bidama's bridge: the root
/// it moved into declares `legacy_packages(since, [[old, new]])`, and the
/// file still writes `old`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageBridge {
    /// The `use` form.
    pub top_level: usize,
    /// The path as the file wrote it: `bpf`, `bpf/asm`.
    pub written: String,
    /// The path it loaded: `kaaneru/bpf`, `kaaneru/bpf/asm`.
    pub to: String,
    /// The bidama that moved, and the level it is now.
    pub old: String,
    pub new: String,
    pub since: String,
    /// Whether the window is open: the root is at `since` or later and below
    /// the next minor, or its version is unknown.
    pub open: bool,
}

/// Is a bridge dated `since` open at version `now`? From `since` to the next
/// minor, and open when either version cannot be read, as a loader with no
/// versions keeps every window open.
#[must_use]
pub fn bridge_open(since: &str, now: Option<&str>) -> bool {
    match (version(since), now.and_then(version)) {
        (Some(since), Some(now)) => since <= now && now < (since.0, since.1 + 1, 0),
        _ => true,
    }
}

/// `a.b.c` as numbers; `None` for anything else.
fn version(v: &str) -> Option<(u64, u64, u64)> {
    let mut parts = v.split('.').map(|p| p.parse::<u64>().ok());
    let t = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(t)
}

/// What one file declares with `use`: every package it `use`s (so
/// `pkg::name` may be written), and the names it lists for bare use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileImports {
    pub uses: BTreeSet<String>,
    /// A listed name, and every package that lists it.
    pub names: BTreeMap<String, Vec<String>>,
    /// A bidama reachable only through a facade the file uses, and that
    /// facade: `use("zenbu")` makes `suugaku::toukei::` reachable.
    pub via: BTreeMap<String, String>,
    /// A level's second name, from `use({s: "thing/sub"})`.
    pub aliases: BTreeMap<String, String>,
    /// Where the file's first `use` starts: where a fix adds another.
    pub use_at: Option<usize>,
    /// Where the file's head ends (`doc::head_end`), for a file with no
    /// `use` yet.
    pub head_end: Option<usize>,
}

/// The edit that adds one `use` line to a file.
#[must_use]
pub fn use_insertion(imports: Option<&FileImports>, line: &str) -> Edit {
    let (at, replacement) = match imports.map_or((None, None), |i| (i.use_at, i.head_end)) {
        (Some(at), _) => (at, format!("{line}\n")),
        (None, Some(at)) => (at, format!("\n\n{line}")),
        (None, None) => (0, format!("{line}\n\n")),
    };
    Edit {
        home: crate::Home::Source,
        span: Span::new(at, at),
        original: String::new(),
        replacement,
    }
}

impl FileImports {
    /// Record one `use` declaration.
    pub fn add(&mut self, package: &str, names: impl IntoIterator<Item = String>) {
        self.uses.insert(package.to_string());
        for n in names {
            let pkgs = self.names.entry(n).or_default();
            if !pkgs.iter().any(|p| p == package) {
                pkgs.push(package.to_string());
            }
        }
    }
}

/// The level a written qualifier names, from one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelHit {
    Level(String),
    /// Two levels a relative path fits, and nothing says which.
    Ambiguous(Vec<String>),
    /// The file reaches no level this qualifier fits.
    Miss,
}

/// A "did you mean" candidate: a name, the namespace it lives in, and how far
/// it is from what was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub namespace: Namespace,
    pub distance: usize,
}

impl NameTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The table as text, spans relative to their forms and no file path in
    /// it: the paths are read only by [`NameTable::inside_distribution`],
    /// so they enter as the relation it reads (which file sits under which
    /// bidama's root), and one package checked from two places on two nodes
    /// prints the same.
    #[must_use]
    pub fn fingerprint(&self, form_start: &dyn Fn(usize) -> Option<usize>) -> String {
        let mut table = self.clone();
        table.legacy_findings.clear();
        let inside: Vec<(usize, &String, bool)> = self
            .file_paths
            .iter()
            .flat_map(|(file, path)| {
                self.pkg_roots
                    .iter()
                    .map(move |(pkg, root)| (*file, pkg, path.starts_with(root.as_str())))
            })
            .collect();
        let placed: Vec<usize> = self.file_paths.keys().copied().collect();
        let rooted: Vec<&String> = self.pkg_roots.keys().collect();
        table.file_paths.clear();
        table.pkg_roots.clear();
        let rebase = |b: &mut Binding| {
            if let (Some(span), Some(top)) = (b.span.as_mut(), b.top_level) {
                if let Some(start) = form_start(top).filter(|s| *s <= span.start) {
                    *span = Span::new(span.start - start, span.end.saturating_sub(start));
                }
            }
        };
        for scope in &mut table.scopes {
            scope.bindings.values_mut().for_each(rebase);
            scope.moved.values_mut().for_each(rebase);
        }
        format!("{table:?} {placed:?} {rooted:?} {inside:?}")
    }

    /// Append a scope; it resolves after every scope already present.
    pub fn push(&mut self, scope: Scope) {
        self.scopes.push(scope);
    }

    pub fn spell_bare_only(&mut self, builtins: BTreeSet<String>) {
        self.spelled_bare = Some(builtins);
    }

    pub fn spell_bare_like(&mut self, other: &NameTable) {
        self.spelled_bare.clone_from(&other.spelled_bare);
    }

    #[must_use]
    pub fn canonically_bare(&self, target: &Target) -> bool {
        self.nullary(target)
            && match (target, &self.spelled_bare) {
                (Target::Builtin(name), Some(known)) => known.contains(name),
                _ => true,
            }
    }

    /// The scope for `namespace`, created at the end of the order if absent.
    pub fn scope_mut(&mut self, namespace: Namespace) -> &mut Scope {
        if let Some(i) = self.scopes.iter().position(|s| s.namespace == namespace) {
            return &mut self.scopes[i];
        }
        self.scopes.push(Scope::new(namespace));
        self.scopes.last_mut().expect("just pushed")
    }

    #[must_use]
    pub fn scopes(&self) -> &[Scope] {
        &self.scopes
    }

    /// Bind every top-level definition in `forms` into the namespace
    /// `namespace_of(i)` names for form `i`.
    pub fn add_program(&mut self, forms: &[Spanned], namespace_of: impl Fn(usize) -> Namespace) {
        for (i, form) in forms.iter().enumerate() {
            let ns = namespace_of(i);
            let nullary = scope::nullary_definition(form);
            for (name, span, kind) in scope::definitions_of(form) {
                self.define(
                    ns.clone(),
                    Binding {
                        nullary: nullary == Some(name.as_str()),
                        name,
                        kind,
                        span: Some(span),
                        top_level: Some(i),
                    },
                );
            }
        }
    }

    /// Bind a program definition in `ns`, and note it for the flat rule if it
    /// is evaluated after every earlier definition of its name.
    pub fn define(&mut self, ns: Namespace, binding: Binding) {
        if let Some(i) = binding.top_level {
            let later = self
                .last_definer
                .get(&binding.name)
                .is_none_or(|(prev, _)| i >= *prev);
            if later {
                self.last_definer
                    .insert(binding.name.clone(), (i, ns.clone()));
            }
        }
        self.scope_mut(ns).bind(binding);
    }

    /// Say which file each top-level form came from (`form_file[i]`) and
    /// what each file imports. Without it, no file imports anything.
    pub fn attach_files(&mut self, form_file: Vec<usize>, imports: BTreeMap<usize, FileImports>) {
        self.form_file = form_file;
        self.imports = imports;
    }

    /// Record each file's path and each bidama's distribution root.
    pub fn attach_paths(
        &mut self,
        file_paths: BTreeMap<usize, String>,
        pkg_roots: BTreeMap<String, String>,
    ) {
        self.file_paths = file_paths;
        self.pkg_roots = pkg_roots;
    }

    /// Is the file of form `top_level` inside the distribution bidama `pkg`
    /// ships in? Unknown paths count as inside: the error is the safe side.
    #[must_use]
    pub fn inside_distribution(&self, top_level: usize, pkg: &str) -> bool {
        match (
            self.file_paths.get(&self.file_of(top_level)),
            self.pkg_roots.get(pkg),
        ) {
            (Some(file), Some(root)) => file.starts_with(root.as_str()),
            (Some(_), None) => false,
            (None, _) => true,
        }
    }

    /// Bidama `pkg`'s declared legacy prefix.
    #[must_use]
    pub fn legacy_prefix(&self, pkg: &str) -> Option<&str> {
        self.legacy_prefix.get(pkg).map(String::as_str)
    }

    #[must_use]
    pub fn flat_era_open(&self, pkg: &str, name: &str) -> bool {
        self.flat_era
            .get(pkg)
            .and_then(|names| names.get(name))
            .copied()
            .unwrap_or(false)
    }

    fn apply_flat_era(
        &mut self,
        pkg: &str,
        names: &[(String, Span)],
        open: bool,
        top_level: usize,
    ) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let refuse = |msg: String, span: Span| {
            Diagnostic::new(Code::B0022, msg, span).at_top_level(top_level)
        };
        let mut era = BTreeMap::new();
        for (name, span) in names {
            let span = *span;
            if era.contains_key(name) {
                out.push(refuse(format!("`:{name}` is listed twice"), span));
                continue;
            }
            if !self
                .bidama(pkg)
                .is_some_and(|s| s.bindings.contains_key(name))
            {
                out.push(refuse(
                    format!(
                        "bidama `{pkg}` defines no `{name}`, so no caller ever reached it bare"
                    ),
                    span,
                ));
                continue;
            }
            if !self.builtin(name) {
                out.push(refuse(
                    format!("`{pkg}::{name}` shares no builtin's name: an importer's bare `{name}` is unbound or listed, never a builtin"),
                    span,
                ));
                continue;
            }
            if blue_lang_syntax::MASTER_VERBS.contains(&name.as_str()) {
                out.push(refuse(
                    format!("`{name}` is a master verb: an importer's bare `{name}` dispatches on its subject's space, so `{pkg}::{name}` is never its flat meaning"),
                    span,
                ));
                continue;
            }
            era.insert(name.clone(), open);
        }
        self.flat_era.insert(pkg.to_string(), era);
        out
    }

    /// Read every `legacy_names` declaration in `forms` into aliases. A
    /// prefix declaration gives a bridge `prefix_x` for each definition `x`
    /// (open while the bidama's version is at least `since` and below the
    /// next minor), and the stripped name `y` for each definition that keeps
    /// its prefix (`prefix_y`), for good. A moves declaration gives each
    /// moved name a bridge to its new home over the same window; moves are
    /// read first, so `prefix_old` reaches the new home too. Returns B0022
    /// for each declaration that cannot mean one thing. `version_of` is a
    /// bidama's Bluefile version.
    pub fn apply_legacy(
        &mut self,
        forms: &[Spanned],
        namespace_of: &dyn Fn(usize) -> Namespace,
        version_of: &dyn Fn(&str) -> Option<String>,
    ) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let mut decls: Vec<(usize, scope::Legacy)> = forms
            .iter()
            .enumerate()
            .filter_map(|(i, f)| scope::legacy_target(f).map(|d| (i, d)))
            .collect();
        // Moves first: a prefix bridge may name a moved definition.
        decls.sort_by_key(|(_, d)| matches!(d.kind, scope::LegacyKind::Prefix(_)));
        let mut moved_by: BTreeSet<String> = BTreeSet::new();
        for (i, decl) in decls {
            let bad = |msg: String| Diagnostic::new(Code::B0022, msg, decl.span).at_top_level(i);
            let Namespace::Bidama(pkg) = namespace_of(i) else {
                out.push(bad("`legacy_names` declares a bidama's old names, and this file is not in a bidama".into()));
                continue;
            };
            let flat = matches!(decl.kind, scope::LegacyKind::Flat(_));
            let measured = version_of(&pkg).as_deref().and_then(version);
            let (Some(since), Some(now)) = (
                version(&decl.since),
                measured.or_else(|| flat.then(|| version(&decl.since)).flatten()),
            ) else {
                out.push(bad(format!(
                    "`legacy_names(\"{}\", …)`: `since` must be a version `a.b.c`, and {pkg}'s Bluefile must state one",
                    decl.since
                )));
                continue;
            };
            if since > now {
                out.push(bad(format!(
                    "`legacy_names` dates the rename from {}, and bidama `{pkg}` is at {}.{}.{}",
                    decl.since, now.0, now.1, now.2
                )));
                continue;
            }
            let open = now < (since.0, since.1 + 1, 0);
            match &decl.kind {
                scope::LegacyKind::Flat(names) => {
                    if self.flat_era.contains_key(&pkg) {
                        out.push(bad(format!(
                            "bidama `{pkg}` declares its flat-era names twice"
                        )));
                        continue;
                    }
                    let found = self.apply_flat_era(&pkg, names, open, i);
                    out.extend(found);
                }
                scope::LegacyKind::Moved(moves) => {
                    if !moved_by.insert(pkg.clone()) {
                        out.push(bad(format!(
                            "bidama `{pkg}` declares its moved names twice"
                        )));
                        continue;
                    }
                    for m in moves {
                        match self.moved_binding(&pkg, m) {
                            Ok(binding) => {
                                let alias = Alias {
                                    canonical: m.new.clone(),
                                    bridge: true,
                                    open: open && m.append.is_none(),
                                    since: decl.since.clone(),
                                    home: Some(m.home.clone()),
                                    append: m.append.clone(),
                                };
                                self.scope_mut(Namespace::Bidama(pkg.clone())).alias_moved(
                                    m.old.clone(),
                                    alias,
                                    binding,
                                );
                            }
                            Err(msg) => out.push(bad(msg)),
                        }
                    }
                }
                scope::LegacyKind::Prefix(prefix) => {
                    if self.legacy_prefix.contains_key(&pkg) {
                        out.push(bad(format!("bidama `{pkg}` declares `legacy_names` twice")));
                        continue;
                    }
                    if prefix.is_empty() || prefix.contains('_') {
                        out.push(bad("the legacy prefix is the letters before the `_`: `legacy_names(\"0.1.1\", \"lc\")`".into()));
                        continue;
                    }
                    self.legacy_prefix.insert(pkg.clone(), prefix.clone());
                    let Some(scope) = self.bidama(&pkg) else {
                        continue;
                    };
                    let names: Vec<String> = scope.bindings().map(|b| b.name.clone()).collect();
                    let moved: Vec<(String, Alias, Binding)> = scope
                        .moved
                        .iter()
                        .filter_map(|(old, b)| {
                            Some((old.clone(), scope.aliases.get(old)?.clone(), b.clone()))
                        })
                        .collect();
                    let prefix = format!("{prefix}_");
                    let mut aliases = Vec::new();
                    for name in &names {
                        let (alias, bridge) = match name.strip_prefix(&prefix) {
                            Some(stripped) if !stripped.is_empty() => (stripped.to_string(), false),
                            _ => (format!("{prefix}{name}"), true),
                        };
                        if names.contains(&alias) {
                            out.push(bad(format!(
                                "`{alias}` and `{name}` are both defined in `{pkg}`, so `{alias}` cannot also be a second name of `{name}`"
                            )));
                            continue;
                        }
                        aliases.push((
                            alias,
                            Alias {
                                canonical: name.clone(),
                                bridge,
                                open: open || !bridge,
                                since: decl.since.clone(),
                                home: None,
                                append: None,
                            },
                        ));
                    }
                    let scope = self.scope_mut(Namespace::Bidama(pkg));
                    for (a, al) in aliases {
                        scope.alias(a, al);
                    }
                    // `prefix_old` of a moved `old` bridges to its new home,
                    // over the rename's window.
                    for (old, al, b) in moved {
                        let al = Alias {
                            open: open && al.open,
                            ..al
                        };
                        scope.alias_moved(format!("{prefix}{old}"), al, b);
                    }
                }
            }
        }
        self.legacy_findings.clone_from(&out);
        out
    }

    /// The definition moved name `m` of bidama `pkg` now names, or why the
    /// move cannot mean one thing.
    fn moved_binding(&self, pkg: &str, m: &scope::Moved) -> Result<Binding, String> {
        if m.home.is_empty() || m.new.is_empty() {
            return Err(format!(
                "`{}` moved to `{}`: write the new home `bidama::name`",
                m.old, m.new
            ));
        }
        if m.home == pkg && m.append.is_some() {
            let own = self.bidama(pkg);
            if own.is_some_and(|s| s.bindings.contains_key(&m.old)) {
                return Err(format!(
                    "`{}` is still defined in `{pkg}`, so it cannot also be retired",
                    m.old
                ));
            }
            return own
                .and_then(|s| s.bindings.get(&m.new).cloned())
                .ok_or_else(|| {
                    format!(
                        "`{}` retires to `{pkg}::{}`, and `{pkg}` defines no `{}`",
                        m.old, m.new, m.new
                    )
                });
        }
        if m.home == pkg {
            return Err(format!(
                "`{}` moved within `{pkg}` is a rename: declare the prefix, or rename its callers",
                m.old
            ));
        }
        let own = self.bidama(pkg);
        if own.is_some_and(|s| s.bindings.contains_key(&m.old)) {
            return Err(format!(
                "`{}` is still defined in `{pkg}`, so it cannot also have moved to `{}::{}`",
                m.old, m.home, m.new
            ));
        }
        if own.is_some_and(|s| s.moved.contains_key(&m.old)) {
            return Err(format!("`{}` is moved twice in `{pkg}`", m.old));
        }
        let Some(home) = self.bidama(&m.home) else {
            return Err(format!(
                "`{}` moved to bidama `{}`, which is not loaded: `{pkg}`'s Bluefile must need it",
                m.old, m.home
            ));
        };
        home.bindings.get(&m.new).cloned().ok_or_else(|| {
            format!(
                "`{}` moved to `{}::{}`, and bidama `{}` defines no `{}`",
                m.old, m.home, m.new, m.home, m.new
            )
        })
    }

    /// Record which bidamas each bidama `use`s.
    pub fn attach_package_uses(&mut self, uses: BTreeMap<String, BTreeSet<String>>) {
        self.pkg_uses = uses;
    }

    /// Every bidama the file of form `top_level` reaches through its `use`
    /// forms, transitively: what its imports loaded, and nothing any other
    /// file of the program did.
    #[must_use]
    pub fn use_closure(&self, top_level: usize) -> BTreeSet<String> {
        USE_CLOSURES.with(|n| n.set(n.get() + 1));
        let mut out = BTreeSet::new();
        let mut todo: Vec<String> = self
            .imports_of(top_level)
            .map(|i| i.uses.iter().cloned().collect())
            .unwrap_or_default();
        while let Some(p) = todo.pop() {
            if out.insert(p.clone()) {
                todo.extend(self.pkg_uses.get(&p).into_iter().flatten().cloned());
            }
        }
        out
    }

    /// Record every level the program loaded.
    pub fn attach_levels(&mut self, levels: BTreeSet<String>) {
        self.levels = levels;
    }

    /// Every loaded level, by its full path, sorted.
    #[must_use]
    pub fn levels(&self) -> BTreeSet<&str> {
        self.levels
            .iter()
            .map(String::as_str)
            .chain(self.scopes.iter().filter_map(|s| match &s.namespace {
                Namespace::Bidama(p) => Some(p.as_str()),
                _ => None,
            }))
            .collect()
    }

    /// The levels a file of namespace `own` imported, and its own.
    fn roots_of<'a>(&'a self, own: &'a Namespace, top_level: usize) -> BTreeSet<&'a str> {
        let mut roots: BTreeSet<&str> = self
            .imports_of(top_level)
            .map(|i| i.uses.iter().map(String::as_str).collect())
            .unwrap_or_default();
        if let Namespace::Bidama(p) = own {
            roots.insert(p);
        }
        roots
    }

    /// **The level qualifier `q` names from this file, for name `n`.**
    ///
    /// In order: a second name the file gave a level; a level's full path;
    /// then a path relative to a level the file imported. A relative path is
    /// the tail of the level's full path, and it starts no lower than the
    /// first step below the import: after `use("thing/sub")`,
    /// `thing/sub/waka` is `sub::waka` and `waka`. Several levels fit: the
    /// one that defines `n` is meant, and two that define it are ambiguous,
    /// never load order. A full path is exact, so an ambiguity always has a
    /// way out.
    #[must_use]
    pub fn level_of(&self, q: &str, n: &str, own: &Namespace, top_level: usize) -> LevelHit {
        let (first, rest) = q.split_once('/').map_or((q, None), |(a, b)| (a, Some(b)));
        if let Some(to) = self
            .imports_of(top_level)
            .and_then(|i| i.aliases.get(first))
        {
            return LevelHit::Level(rest.map_or_else(|| to.clone(), |r| format!("{to}/{r}")));
        }
        let roots = self.roots_of(own, top_level);
        let known = self.levels();
        let under =
            |level: &str, root: &str| level.strip_prefix(root).is_some_and(|r| r.starts_with('/'));
        if roots.contains(q) || (known.contains(q) && roots.iter().any(|r| under(q, r))) {
            return LevelHit::Level(q.to_string());
        }
        let written: Vec<&str> = q.split('/').collect();
        let mut fits: BTreeSet<&str> = BTreeSet::new();
        for root in &roots {
            let depth = root.split('/').count();
            for level in known.iter().filter(|l| **l == *root || under(l, root)) {
                let segments: Vec<&str> = level.split('/').collect();
                let Some(start) = segments.len().checked_sub(written.len()) else {
                    continue;
                };
                let lowest = if level == root { depth - 1 } else { depth };
                if segments[start..] == written[..] && start <= lowest {
                    fits.insert(level);
                }
            }
        }
        self.meant(&fits, n)
    }

    fn meant(&self, fits: &BTreeSet<&str>, n: &str) -> LevelHit {
        let defining: Vec<&str> = fits
            .iter()
            .copied()
            .filter(|l| self.bidama(l).is_some_and(|s| s.get(n).is_some()))
            .collect();
        let all: Vec<&str> = fits.iter().copied().collect();
        match (defining.as_slice(), all.as_slice()) {
            ([one], _) | ([], [one]) => LevelHit::Level((*one).to_string()),
            ([], []) => LevelHit::Miss,
            ([], many) | (many, _) => {
                LevelHit::Ambiguous(many.iter().map(ToString::to_string).collect())
            }
        }
    }

    fn level_below(&self, q: &str, n: &str, own: &Namespace, top_level: usize) -> LevelHit {
        let tail = format!("/{q}");
        let roots = self.roots_of(own, top_level);
        let fits: BTreeSet<&str> = self
            .levels()
            .into_iter()
            .filter(|l| {
                l.ends_with(&tail)
                    && roots
                        .iter()
                        .any(|r| l.strip_prefix(r).is_some_and(|rest| rest.starts_with('/')))
            })
            .collect();
        self.meant(&fits, n)
    }

    /// What a level holds, for a miss to name: `None` for a bidama with no
    /// levels, whose miss reads as it always has.
    fn level_contents(&self, level: &str) -> Option<String> {
        let below = format!("{level}/");
        let children: Vec<String> = self
            .levels()
            .iter()
            .filter_map(|l| l.strip_prefix(&below))
            .filter(|r| !r.contains('/'))
            .map(|r| format!("`{}::{r}`", blue_lang_syntax::spell_level(level)))
            .collect();
        if children.is_empty() && !blue_lang_syntax::is_nested(level) {
            return None;
        }
        let spelled = blue_lang_syntax::spell_level(level);
        let defs: Vec<String> = self
            .bidama(level)
            .map(|s| s.bindings().map(|b| format!("`{}`", b.name)).collect())
            .unwrap_or_default();
        let defined = if defs.is_empty() {
            format!("`{spelled}` defines nothing itself")
        } else {
            format!("`{spelled}` defines {}", defs.join(", "))
        };
        Some(if children.is_empty() {
            format!("{defined}, and has no level below it")
        } else {
            format!("{defined}; below it: {}", children.join(", "))
        })
    }

    /// Record the imports loaded through a moved bidama's bridge.
    pub fn attach_bridges(&mut self, bridges: Vec<PackageBridge>) {
        self.bridges = bridges;
    }

    /// Every import loaded through a moved bidama's bridge.
    #[must_use]
    pub fn bridges(&self) -> &[PackageBridge] {
        &self.bridges
    }

    /// The bridge the `use` form `top_level` crossed for the path it wrote.
    #[must_use]
    pub fn bridge_of(&self, top_level: usize, written: &str) -> Option<&PackageBridge> {
        self.bridges
            .iter()
            .find(|b| b.top_level == top_level && b.written == written)
    }

    /// Whether some `use` of the program crossed a bridge written `written`:
    /// a qualifier through that old name is B0074's to rewrite.
    #[must_use]
    pub fn is_bridged_name(&self, written: &str) -> bool {
        self.bridges.iter().any(|b| b.written == written)
    }

    /// Record each bidama's Bluefile `needs`.
    pub fn attach_needs(&mut self, needs: BTreeMap<String, BTreeSet<String>>) {
        self.needs = needs;
    }

    /// Bidama `pkg`'s declared `needs`, if its Bluefile was read.
    #[must_use]
    pub fn needs_of(&self, pkg: &str) -> Option<&BTreeSet<String>> {
        self.needs.get(pkg)
    }

    /// The file top-level form `top_level` came from (`usize::MAX` when no
    /// file table was attached: one file).
    #[must_use]
    pub fn file_of(&self, top_level: usize) -> usize {
        self.form_file.get(top_level).copied().unwrap_or(usize::MAX)
    }

    /// What the file of top-level form `top_level` imports.
    #[must_use]
    pub fn imports_of(&self, top_level: usize) -> Option<&FileImports> {
        self.form_file
            .get(top_level)
            .and_then(|f| self.imports.get(f))
    }

    /// The program scope of bidama `pkg`, if it is loaded.
    #[must_use]
    pub fn bidama(&self, pkg: &str) -> Option<&Scope> {
        self.scopes
            .iter()
            .find(|s| matches!(&s.namespace, Namespace::Bidama(p) if p == pkg))
    }

    #[must_use]
    pub fn nullary(&self, target: &Target) -> bool {
        NULLARIES.with(|n| n.set(n.get() + 1));
        match target {
            Target::Def(ns, name) => self
                .scopes
                .iter()
                .filter(|s| &s.namespace == ns)
                .find_map(|s| s.get(name))
                .is_some_and(|b| b.kind == ScopeKind::Value && b.nullary),
            Target::Builtin(name) => self
                .scopes
                .iter()
                .filter(|s| s.namespace == Namespace::Builtin)
                .find_map(|s| s.get(name))
                .is_some_and(|b| b.nullary),
            _ => false,
        }
    }

    /// Is `name` bound by the interpreter itself?
    #[must_use]
    pub fn builtin(&self, name: &str) -> bool {
        self.scopes.iter().any(|s| {
            matches!(
                s.namespace,
                Namespace::Harness | Namespace::SpecialForm | Namespace::Macro | Namespace::Builtin
            ) && s.get(name).is_some()
        })
    }

    /// What the flat runtime before 2026-09-29 bound a non-local `name` to:
    /// the program definition evaluated last, else the builtin. A qualified
    /// name is lowered to its bare name first, as the flat runtime saw it.
    #[must_use]
    pub fn flat_target(&self, name: &str) -> Target {
        FLAT_TARGETS.with(|n| n.set(n.get() + 1));
        let bare = blue_lang_syntax::qualified(name).map_or(name, |(_, n)| n);
        if blue_lang_syntax::LOWERED_HEADS.contains(&bare) && self.builtin(bare) {
            return Target::Builtin(bare.to_string());
        }
        if let Some((_, ns)) = self.last_definer.get(bare) {
            return Target::Def(ns.clone(), bare.to_string());
        }
        // An open BRIDGE is the old name of a definition the program has:
        // under one global environment, that old name was the definition.
        // (A kept prefix's second name is new: the flat world never had it,
        // and a bare `filter` there was the builtin.)
        for s in &self.scopes {
            let bridged = s.alias_of(bare).is_some_and(|a| a.bridge);
            if let (Namespace::Bidama(_), true, Some(b)) = (&s.namespace, bridged, s.get(bare)) {
                return Target::Def(s.namespace_of_name(bare), b.name.clone());
            }
        }
        if self.builtin(bare) {
            return Target::Builtin(bare.to_string());
        }
        Target::Unbound
    }

    /// What per-bidama namespaces bind a non-local `name` to, referenced from
    /// `own`: [`RESOLUTION_ORDER`] over `own`'s definitions, the file's
    /// explicit imports, then builtins; a qualified name exactly.
    #[must_use]
    pub fn ns_target(&self, name: &str, own: &Namespace, top_level: usize) -> Target {
        if let Some((pkg, n)) = blue_lang_syntax::qualified(name) {
            if pkg == BUILTIN_QUALIFIER {
                return if self.builtin(n) {
                    Target::Builtin(n.to_string())
                } else {
                    Target::Unbound
                };
            }
            let level = match self.level_of(pkg, n, own, top_level) {
                LevelHit::Level(l) => l,
                LevelHit::Ambiguous(ls) => {
                    return Target::Ambiguous(ls.into_iter().map(Namespace::Bidama).collect())
                }
                LevelHit::Miss => pkg.to_string(),
            };
            let ns = Namespace::Bidama(level);
            let scope = self.scopes.iter().find(|s| s.namespace == ns);
            return match scope.and_then(|s| s.get(n).map(|b| (s, b))) {
                Some((s, b)) => Target::Def(s.namespace_of_name(n), b.name.clone()),
                None => Target::Unbound,
            };
        }
        Self::target_of(name, &self.resolve_from(name, own, top_level))
    }

    fn target_of(name: &str, resolution: &Resolution<'_>) -> Target {
        match resolution {
            Resolution::Found {
                tier: Tier::Builtin,
                ..
            } => Target::Builtin(name.to_string()),
            Resolution::Found { scope, binding, .. } => {
                Target::Def(scope.namespace_of_name(name), binding.name.clone())
            }
            Resolution::Ambiguous { namespaces, .. } => {
                Target::Ambiguous(namespaces.iter().copied().cloned().collect())
            }
            Resolution::Unbound => Target::Unbound,
        }
    }

    /// Every non-local tier's candidates for bare `name`, in
    /// [`RESOLUTION_ORDER`]: the path `blue explain-name` prints, and the data
    /// an override is recorded from.
    #[must_use]
    pub fn tiers_of(
        &self,
        name: &str,
        own: &Namespace,
        top_level: usize,
    ) -> Vec<(Tier, Vec<Namespace>)> {
        TIERS_OF.with(|n| n.set(n.get() + 1));
        let mut out = Vec::new();
        for tier in RESOLUTION_ORDER {
            if captured_by_lowering(name, tier) {
                out.push((tier, Vec::new()));
                continue;
            }
            let nss: Vec<Namespace> = match tier {
                Tier::Local => continue,
                Tier::Own => self
                    .scopes
                    .iter()
                    .filter(|s| &s.namespace == own && s.get(name).is_some())
                    .map(|s| s.namespace.clone())
                    .collect(),
                Tier::Imported => self
                    .imports_of(top_level)
                    .and_then(|i| i.names.get(name))
                    .map(|pkgs| {
                        pkgs.iter()
                            .filter(|p| self.bidama(p).is_some_and(|s| s.get(name).is_some()))
                            .map(|p| Namespace::Bidama(p.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
                Tier::Builtin => {
                    if self.builtin(name) {
                        vec![Namespace::Builtin]
                    } else {
                        vec![]
                    }
                }
            };
            out.push((tier, nss));
        }
        out
    }

    /// Resolve a bare `name` referenced from top-level form `top_level` in
    /// namespace `own`, by [`RESOLUTION_ORDER`]: `own`'s definitions, then
    /// the names that form's file lists in its `use` forms, then builtins.
    /// Locals are the walker's; this starts at [`Tier::Own`]. The first tier
    /// holding the name wins, deterministically; two namespaces in one tier
    /// is [`Resolution::Ambiguous`].
    #[must_use]
    pub fn resolve_from(&self, name: &str, own: &Namespace, top_level: usize) -> Resolution<'_> {
        RESOLVES.with(|n| n.set(n.get() + 1));
        for tier in RESOLUTION_ORDER {
            if captured_by_lowering(name, tier) {
                continue;
            }
            let hits: Vec<(&Scope, &Binding)> = match tier {
                Tier::Local => continue,
                Tier::Own => self
                    .scopes
                    .iter()
                    .filter(|s| &s.namespace == own)
                    .filter_map(|s| s.get(name).map(|b| (s, b)))
                    .collect(),
                Tier::Imported => self
                    .imports_of(top_level)
                    .and_then(|i| i.names.get(name))
                    .map(|pkgs| {
                        pkgs.iter()
                            .filter_map(|p| self.bidama(p))
                            .filter_map(|s| s.get(name).map(|b| (s, b)))
                            .collect()
                    })
                    .unwrap_or_default(),
                Tier::Builtin => self
                    .scopes
                    .iter()
                    .filter(|s| s.namespace.tier(own) == Tier::Builtin)
                    .filter_map(|s| s.get(name).map(|b| (s, b)))
                    .collect(),
            };
            match hits.as_slice() {
                [] => {}
                [(scope, binding)] => {
                    return Resolution::Found {
                        tier,
                        scope,
                        binding,
                    }
                }
                many => {
                    // The builtin tier's scopes are split by ARBITER, and a
                    // name has one arbiter (`builtin_names` sorts each name
                    // into the scope `resolve_head` names), so several hits
                    // there are the evaluator's head order, not ambiguity.
                    if tier == Tier::Builtin {
                        let (scope, binding) = many[0];
                        return Resolution::Found {
                            tier,
                            scope,
                            binding,
                        };
                    }
                    return Resolution::Ambiguous {
                        tier,
                        namespaces: many.iter().map(|(s, _)| &s.namespace).collect(),
                    };
                }
            }
        }
        Resolution::Unbound
    }

    /// Which arbiter claims `name` in HEAD position, in the evaluator's order:
    /// special form, then macro, then value.
    #[must_use]
    pub fn head_kind(&self, name: &str) -> Option<ScopeKind> {
        HEAD_KINDS.with(|n| n.set(n.get() + 1));
        let kinds: Vec<ScopeKind> = self
            .scopes
            .iter()
            .filter_map(|s| s.get(name).map(|b| b.kind))
            .collect();
        [ScopeKind::SpecialForm, ScopeKind::Macro, ScopeKind::Value]
            .into_iter()
            .find(|k| kinds.contains(k))
    }

    #[must_use]
    pub fn answered_before_a_definition(&self, name: &str) -> bool {
        captured_by_lowering(name, Tier::Own)
            || self
                .scopes
                .iter()
                .any(|s| matches!(s.namespace, Namespace::SpecialForm) && s.get(name).is_some())
    }

    /// Every name in every scope, with its namespace.
    pub fn all(&self) -> impl Iterator<Item = (&Namespace, &Binding)> {
        self.scopes
            .iter()
            .flat_map(|s| s.bindings().map(move |b| (&s.namespace, b)))
    }

    /// The nearest names to `wanted`, best first, at most `limit`, drawn from
    /// `locals` and every scope. Ties break on resolution order, then name.
    #[must_use]
    pub fn candidates(&self, wanted: &str, locals: &[&str], limit: usize) -> Vec<Candidate> {
        let mut seen = BTreeSet::new();
        let mut out: Vec<(usize, usize, Candidate)> = Vec::new();
        let scoped = locals
            .iter()
            .map(|n| (Namespace::Local, *n))
            .chain(self.all().map(|(ns, b)| (ns.clone(), b.name.as_str())));
        for (order, (namespace, name)) in scoped.enumerate() {
            if !seen.insert(name.to_string()) {
                continue;
            }
            // A name the surface cannot spell is no suggestion: `hash-map` is
            // bound, and nobody can type it.
            if !spellable(name) {
                continue;
            }
            if let Some(distance) = suggest::closeness(wanted, name) {
                out.push((
                    distance,
                    order,
                    Candidate {
                        name: name.to_string(),
                        namespace,
                        distance,
                    },
                ));
            }
        }
        out.sort_by_key(|a| (a.0, a.1));
        out.into_iter().take(limit).map(|(_, _, c)| c).collect()
    }
}

/// Can a blue author write this name as an identifier?
fn spellable(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '?' || c == '!' || !c.is_ascii())
}

/// The names `form` defines into the frame it is evaluated in, with the
/// span of each name and whether it is a value or a macro — the binder
/// grammar's answer (`blue_lang_syntax::scope::definitions_of`). What
/// [`NameTable::add_program`] reads from each top-level form; public so a
/// caller that EXPANDS a form first (a top-level call to `defflow`, whose
/// expansion is a `define`) can bind what the expansion defines.
#[must_use]
pub fn definitions_of(form: &Spanned) -> Vec<(String, Span, ScopeKind)> {
    scope::definitions_of(form)
}

/// The unused-binding message's noun for what introduced a local.
fn noun(kind: BinderKind) -> &'static str {
    match kind {
        BinderKind::Parameter => "parameter",
        BinderKind::Assignment | BinderKind::Let => "binding",
        BinderKind::Function => "local function",
        BinderKind::Catch => "caught error",
    }
}

#[derive(Debug)]
struct Local {
    name: String,
    span: Span,
    kind: BinderKind,
    used: bool,
}

// ---- what a reference is bound to --------------------------------------

/// The qualifier a ROOT namespace's definitions are keyed under at run time:
/// a script's `def f` is the binding `%root/f`. Not a package name the
/// surface can spell (`%` starts no identifier), so no package can own it,
/// and a script's definition can never replace a builtin or a bidama's.
pub const ROOT_QUALIFIER: &str = "%root";

/// The runtime key of definition `name` in namespace `ns`: `retsu/first`,
/// or `%root/f` for a script. The one function that says how a definition
/// is keyed, so the resolved tree and every reader of it agree.
#[must_use]
pub fn key(ns: &Namespace, name: &str) -> String {
    match ns {
        Namespace::Bidama(p) => blue_lang_syntax::qualify(p, name),
        _ => format!("{ROOT_QUALIFIER}{}{name}", blue_lang_syntax::QUALIFIER),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Value,
    Call(usize),
    Place,
    Syntax,
}

/// What one reference is bound to, under one resolution rule.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// A parameter or local binding.
    Local,
    /// A program definition: the namespace that defines it, and its name.
    Def(Namespace, String),
    /// A name the interpreter binds before the program runs.
    Builtin(String),
    /// Two namespaces in the tier that holds it.
    Ambiguous(Vec<Namespace>),
    /// Nothing binds it.
    Unbound,
}

impl Target {
    /// The symbol this reference is written as in the RESOLVED tree: a
    /// definition's [`key`], a builtin's bare name. `None` leaves the symbol
    /// as written (a local, or nothing).
    #[must_use]
    pub fn resolved_symbol(&self) -> Option<String> {
        match self {
            Target::Def(ns, name) => Some(key(ns, name)),
            Target::Builtin(name) => Some(name.clone()),
            Target::Local | Target::Ambiguous(_) | Target::Unbound => None,
        }
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Target::Local => f.write_str("local"),
            Target::Def(ns, name) => write!(f, "{name} ({ns})"),
            Target::Builtin(name) => write!(f, "{name} (builtin)"),
            Target::Ambiguous(nss) => write!(
                f,
                "ambiguous ({})",
                nss.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Target::Unbound => f.write_str("unbound"),
        }
    }
}

/// One non-local reference in a program, and what it binds to under both
/// resolution rules.
///
/// **Both rules, side by side, is what the migration is proven on.** `flat`
/// is what the runtime does today: one global environment, the definition
/// evaluated last wins, a builtin only when no program form defines the
/// name. `ns` is per-bidama namespaces: [`RESOLUTION_ORDER`] over this file's
/// own namespace and its explicit imports, with a qualified name exact. A
/// program whose every reference has `flat == ns` means the same thing under
/// either rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    /// The top-level form it is in.
    pub top_level: usize,
    pub span: Span,
    /// The symbol as the tree has it: `first`, or `retsu/first` for
    /// `retsu::first`.
    pub written: String,
    /// Inside a macro call's arguments.
    pub opaque: bool,
    pub flat: Target,
    pub ns: Target,
    /// For a bare name the namespaced rule bound, every candidate in a
    /// LOWER tier it won over: a cross-tier override (an own `count` over the
    /// builtin, a listed `first` over the builtin). Recorded, never an error:
    /// each tier is something the author wrote.
    pub shadowed: Vec<(Tier, Namespace)>,
    /// The locals in scope where it is written, innermost first: a rename
    /// that would make it one of these must write it qualified.
    pub locals: Vec<String>,
    pub position: Position,
    pub nullary_flat: bool,
    pub nullary_ns: bool,
    pub canonically_bare: bool,
    /// The node's address in the forms it was resolved over: the join key
    /// [`resolved_tree`] rewrites by, since spans are not unique (every node
    /// of an interpolation carries the string's span).
    pub(crate) node: usize,
}

/// A top-level definition's name node, keyed.
#[derive(Clone, Debug)]
struct DefSite {
    node: usize,
    key: String,
}

/// Every non-local reference in `forms`, resolved both ways, and every
/// top-level definition site. `namespace_of(i)` is top-level form `i`'s
/// namespace, as for [`check_names`].
#[must_use]
pub fn resolve_program(
    forms: &[Spanned],
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
) -> Resolved {
    resolve_program_with(forms, table, namespace_of, None)
}

thread_local! {
    static PROGRAM_RESOLUTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many whole-program resolutions ([`resolve_program_with`]) this thread
/// has run: the check stage runs one per program, and a rule reads its
/// result rather than walking the program again.
#[must_use]
pub fn program_resolutions() -> usize {
    PROGRAM_RESOLUTIONS.with(std::cell::Cell::get)
}

#[must_use]
pub fn resolve_program_with(
    forms: &[Spanned],
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
    mut memo: Option<&mut dyn crate::walk_cache::WalkMemo>,
) -> Resolved {
    PROGRAM_RESOLUTIONS.with(|n| n.set(n.get() + 1));
    let mut w = Walker::new(table, &|_| false);
    let mut defs = Vec::new();
    for (i, form) in forms.iter().enumerate() {
        let ns = namespace_of(i);
        w.walk_form(i, ns.clone(), form, false, memo.as_deref_mut());
        scope::definition_nodes(form, &mut |node, _| {
            if let Some(n) = node.as_symbol() {
                defs.push(DefSite {
                    node: std::ptr::from_ref(node) as usize,
                    key: key(&ns, n),
                });
            }
        });
    }
    Resolved {
        references: w.references,
        local_reads: w.local_reads,
        defs,
        respellings: w.respellings,
    }
}

fn to_is_operator(r: crate::respell::Respell) -> bool {
    matches!(r, crate::respell::Respell::Rename("mod"))
}

/// A read of a local: a parameter or a binding inside the definition, where
/// it is written. The non-local references are [`Reference`]s; these are what
/// a memory fact about a local (its last read) is placed by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalRead {
    /// The top-level form it is in.
    pub top_level: usize,
    pub span: Span,
    pub name: String,
}

/// [`resolve_program`]'s result.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub references: Vec<Reference>,
    pub local_reads: Vec<LocalRead>,
    defs: Vec<DefSite>,
    pub respellings: Vec<(usize, crate::respell::Respelling)>,
}

/// Which resolution rule a resolved tree is built under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Today's runtime: last definition wins.
    Flat,
    /// Per-bidama namespaces.
    Namespaced,
}

impl Resolved {
    /// The references whose two rules disagree: the program means something
    /// different once namespaces resolve it.
    pub fn divergent(&self) -> impl Iterator<Item = &Reference> {
        self.references.iter().filter(|r| r.flat != r.ns)
    }

    /// `forms` with every definition renamed to its [`key`] and every
    /// reference to what `rule` binds it to. **Must be given the same forms
    /// [`resolve_program`] walked**: the rewrite joins on node identity.
    #[must_use]
    pub fn resolved_tree(&self, forms: &[Spanned], rule: Rule) -> Vec<Spanned> {
        let mut map: std::collections::HashMap<usize, (String, bool)> =
            std::collections::HashMap::new();
        let mut hiding: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
        for d in &self.defs {
            map.insert(d.node, (d.key.clone(), false));
        }
        for r in &self.references {
            let target = match rule {
                Rule::Flat => &r.flat,
                Rule::Namespaced => &r.ns,
            };
            if let Target::Builtin(name) = target {
                if r.locals.contains(name) {
                    hiding.entry(r.top_level).or_default().insert(name);
                }
            }
            if let Some(sym) = target.resolved_symbol() {
                let nullary = match rule {
                    Rule::Flat => r.nullary_flat,
                    Rule::Namespaced => r.nullary_ns,
                };
                map.insert(r.node, (sym, r.called_bare_under(nullary)));
            }
        }
        for (i, names) in &hiding {
            if let Some(form) = forms.get(*i) {
                rename_locals(form, names, &mut map);
            }
        }
        forms.iter().map(|f| rewrite(f, &map)).collect()
    }

    #[must_use]
    pub fn call_explicit_tree(&self, forms: &[Spanned]) -> Vec<Spanned> {
        let mut map: std::collections::HashMap<usize, (String, bool)> =
            std::collections::HashMap::new();
        for r in self.bare_calls() {
            map.insert(r.node, (r.written.clone(), true));
        }
        forms.iter().map(|f| rewrite(f, &map)).collect()
    }

    #[must_use]
    pub fn bare_calls(&self) -> Vec<&Reference> {
        self.references
            .iter()
            .filter(|r| r.position == Position::Value && !r.opaque && r.nullary_ns)
            .collect()
    }

    #[must_use]
    pub fn parenthesized_nullary_calls(&self) -> Vec<&Reference> {
        self.references
            .iter()
            .filter(|r| r.position == Position::Call(0) && !r.opaque && r.canonically_bare)
            .collect()
    }
}

impl Reference {
    #[must_use]
    pub fn node_address(&self) -> usize {
        self.node
    }

    fn called_bare_under(&self, nullary: bool) -> bool {
        nullary && self.position == Position::Value && !self.opaque
    }
}

/// In a form where a local hides a builtin the syntax beside it needs, the
/// local is the one renamed: every symbol `names` holds that the map does not
/// bind is the local's binder or a read of it. The new name is one no source
/// can spell, and only the tree that runs carries it.
fn rename_locals(
    form: &Spanned,
    names: &BTreeSet<&str>,
    map: &mut std::collections::HashMap<usize, (String, bool)>,
) {
    match &form.form {
        SpannedForm::Atom(Atom::Symbol(s)) if names.contains(s.as_str()) => {
            map.entry(std::ptr::from_ref(form) as usize)
                .or_insert_with(|| (format!("{s}-local"), false));
        }
        SpannedForm::List(items) => {
            if items.first().and_then(Spanned::as_symbol) != Some("quote") {
                for i in items {
                    rename_locals(i, names, map);
                }
            }
        }
        SpannedForm::Quasiquote(i) => rename_unquoted(i, names, map),
        SpannedForm::Unquote(i) | SpannedForm::UnquoteSplice(i) => rename_locals(i, names, map),
        _ => {}
    }
}

fn rename_unquoted(
    form: &Spanned,
    names: &BTreeSet<&str>,
    map: &mut std::collections::HashMap<usize, (String, bool)>,
) {
    match &form.form {
        SpannedForm::Unquote(i) | SpannedForm::UnquoteSplice(i) => rename_locals(i, names, map),
        SpannedForm::List(items) => {
            for i in items {
                rename_unquoted(i, names, map);
            }
        }
        _ => {}
    }
}

fn rewrite(form: &Spanned, map: &std::collections::HashMap<usize, (String, bool)>) -> Spanned {
    let at = std::ptr::from_ref(form) as usize;
    let inner = match &form.form {
        SpannedForm::Atom(Atom::Symbol(s)) => match map.get(&at) {
            Some((key, true)) => {
                return Spanned::new(
                    form.span,
                    SpannedForm::List(vec![Spanned::new(
                        form.span,
                        SpannedForm::Atom(Atom::Symbol(key.clone())),
                    )]),
                );
            }
            Some((key, false)) => SpannedForm::Atom(Atom::Symbol(key.clone())),
            None => SpannedForm::Atom(Atom::Symbol(s.clone())),
        },
        SpannedForm::List(items) => {
            SpannedForm::List(items.iter().map(|i| rewrite(i, map)).collect())
        }
        SpannedForm::Quote(i) => SpannedForm::Quote(Box::new(rewrite(i, map))),
        SpannedForm::Quasiquote(i) => SpannedForm::Quasiquote(Box::new(rewrite(i, map))),
        SpannedForm::Unquote(i) => SpannedForm::Unquote(Box::new(rewrite(i, map))),
        SpannedForm::UnquoteSplice(i) => SpannedForm::UnquoteSplice(Box::new(rewrite(i, map))),
        other => other.clone(),
    };
    Spanned::new(form.span, inner)
}

// ---- the walker ----------------------------------------------------------

/// What the walker reports into.
struct Walker<'t> {
    table: &'t NameTable,
    head_kinds: std::cell::RefCell<std::collections::HashMap<String, Option<HeadKind>>>,
    flat_targets: std::cell::RefCell<std::collections::HashMap<String, Target>>,
    use_closures:
        std::cell::RefCell<std::collections::HashMap<usize, std::rc::Rc<BTreeSet<String>>>>,
    shadows: std::cell::RefCell<std::collections::HashMap<(usize, String), Vec<(Tier, Namespace)>>>,
    bare_facts: std::cell::RefCell<std::collections::HashMap<Target, (bool, bool)>>,
    /// The namespace of the top-level form being walked: its [`Tier::Own`].
    own: Namespace,
    frames: Vec<Vec<Local>>,
    top_level: usize,
    report_unused: bool,
    unused_for: &'t dyn Fn(usize) -> bool,
    /// Every symbol written in the current top-level form, so a rename fix
    /// can prove its new name is not already in use there.
    symbols: BTreeSet<String>,
    diagnostics: Vec<Diagnostic>,
    /// Names resolved, for the report.
    resolved: usize,
    references: Vec<Reference>,
    local_reads: Vec<LocalRead>,
    position: Position,
    /// Where the call being walked ends its last argument: a retired word's
    /// fix appends the replacement's arguments there.
    call_tail: Option<usize>,
    respellings: Vec<(usize, crate::respell::Respelling)>,
    missing_uses: Vec<MissingUse>,
    suggested: BTreeMap<(String, Vec<String>), Vec<Candidate>>,
}

/// Names the parser synthesizes. Never reported unused: the author did not
/// write them.
const SYNTHESIZED: &[&str] = &[
    "case-subject",
    blue_lang_syntax::RESCUED,
    blue_lang_syntax::pattern::BIND_SUBJECT,
    blue_lang_syntax::try_op::TRY_SUBJECT,
];

/// Resolve every name in `forms` against `table`.
///
/// `namespace_of(i)` is the namespace top-level form `i` was defined in — the
/// same function [`NameTable::add_program`] was given — which decides what is
/// [`Tier::Own`] for it. `report_unused(i)` says whether top-level form `i` gets unused-binding
/// warnings — the caller's entry file does, an imported package does not
/// (its warnings are its own author's). Unbound names are reported
/// everywhere: an imported package with one is broken for its importer.
///
/// Returns the diagnostics (stamped with their top-level index) and the count
/// of names resolved.
#[must_use]
pub fn check_names(
    forms: &[Spanned],
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
    report_unused: &dyn Fn(usize) -> bool,
) -> (Vec<Diagnostic>, usize) {
    check_names_whole(forms, table, namespace_of, report_unused, report_unused)
}

/// [`check_names`], saying separately which forms belong to a file checked
/// WHOLE — its test blocks included — which is the only kind of file that can
/// say a name it lists is never read (B0016). `blue run` drops the entry's
/// tests before checking; `blue check` and `blue test` keep them.
#[must_use]
pub fn check_names_whole(
    forms: &[Spanned],
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
    report_unused: &dyn Fn(usize) -> bool,
    whole_file: &dyn Fn(usize) -> bool,
) -> (Vec<Diagnostic>, usize) {
    check_names_whole_with(forms, table, namespace_of, report_unused, whole_file, None)
}

pub fn check_names_whole_with(
    forms: &[Spanned],
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
    report_unused: &dyn Fn(usize) -> bool,
    whole_file: &dyn Fn(usize) -> bool,
    mut memo: Option<&mut dyn crate::walk_cache::WalkMemo>,
) -> (Vec<Diagnostic>, usize) {
    let mut w = Walker::new(table, report_unused);
    for (i, form) in forms.iter().enumerate() {
        // A top-level form's own defines are globals, already in `table`.
        w.walk_form(i, namespace_of(i), form, true, memo.as_deref_mut());
    }
    w.attach_missing_uses();
    let file_rules =
        crate::namespace_rules::check(forms, table, namespace_of, &w.references, whole_file);
    w.diagnostics.extend(file_rules);
    w.diagnostics.extend(table.legacy_findings.iter().cloned());
    (w.diagnostics, w.resolved)
}

fn collect_symbols(form: &Spanned, out: &mut BTreeSet<String>) {
    match &form.form {
        SpannedForm::Atom(Atom::Symbol(s)) => {
            out.insert(s.clone());
        }
        SpannedForm::List(items) => items.iter().for_each(|i| collect_symbols(i, out)),
        SpannedForm::Quote(i)
        | SpannedForm::Quasiquote(i)
        | SpannedForm::Unquote(i)
        | SpannedForm::UnquoteSplice(i) => collect_symbols(i, out),
        _ => {}
    }
}

fn write_fix(span: Span, original: String, replacement: String) -> Fix {
    Fix {
        then: crate::Then::Nothing,
        claim: crate::Claim::Open,
        message: format!("write `{replacement}`"),
        edits: vec![Edit {
            home: crate::Home::Source,
            span,
            original,
            replacement,
        }],
        applicability: Applicability::MachineApplicable,
    }
}

impl<'t> Walker<'t> {
    fn new(table: &'t NameTable, unused_for: &'t dyn Fn(usize) -> bool) -> Self {
        Walker {
            table,
            head_kinds: std::cell::RefCell::default(),
            flat_targets: std::cell::RefCell::default(),
            use_closures: std::cell::RefCell::default(),
            shadows: std::cell::RefCell::default(),
            bare_facts: std::cell::RefCell::default(),
            own: Namespace::Local,
            frames: Vec::new(),
            top_level: 0,
            report_unused: false,
            unused_for,
            symbols: BTreeSet::new(),
            diagnostics: Vec::new(),
            resolved: 0,
            references: Vec::new(),
            local_reads: Vec::new(),
            position: Position::Value,
            call_tail: None,
            respellings: Vec::new(),
            missing_uses: Vec::new(),
            suggested: BTreeMap::new(),
        }
    }

    fn flat_target(&self, name: &str) -> Target {
        if let Some(t) = self.flat_targets.borrow().get(name) {
            return t.clone();
        }
        let t = self.table.flat_target(name);
        self.flat_targets
            .borrow_mut()
            .insert(name.to_string(), t.clone());
        t
    }

    fn bare_facts(&self, target: &Target) -> (bool, bool) {
        if let Some(known) = self.bare_facts.borrow().get(target) {
            return *known;
        }
        let facts = (
            self.table.nullary(target),
            self.table.canonically_bare(target),
        );
        self.bare_facts.borrow_mut().insert(target.clone(), facts);
        facts
    }

    fn use_closure(&self) -> std::rc::Rc<BTreeSet<String>> {
        if let Some(c) = self.use_closures.borrow().get(&self.top_level) {
            return std::rc::Rc::clone(c);
        }
        let c = std::rc::Rc::new(self.table.use_closure(self.top_level));
        self.use_closures
            .borrow_mut()
            .insert(self.top_level, std::rc::Rc::clone(&c));
        c
    }

    fn suggestions(&mut self, name: &str) -> Vec<Candidate> {
        let locals: Vec<String> = self
            .locals_in_scope()
            .into_iter()
            .map(str::to_string)
            .collect();
        let table = self.table;
        self.suggested
            .entry((name.to_string(), locals))
            .or_insert_with_key(|(name, locals)| {
                let locals: Vec<&str> = locals.iter().map(String::as_str).collect();
                table.candidates(name, &locals, 3)
            })
            .clone()
    }

    fn walk_form<'m>(
        &mut self,
        i: usize,
        own: Namespace,
        form: &Spanned,
        imports: bool,
        memo: Option<&mut (dyn crate::walk_cache::WalkMemo + 'm)>,
    ) {
        let Some(memo) = memo else {
            self.enter(i, own, form);
            if imports {
                self.check_import_list(form);
            }
            scope::walk_top(form, self);
            return;
        };
        if let Some(walked) = memo
            .recall(i)
            .and_then(|bytes| crate::walk_cache::decode(form, i, &bytes))
        {
            self.references.extend(walked.references);
            self.local_reads.extend(walked.local_reads);
            self.resolved += walked.resolved;
            return;
        }
        memo.walked(i);
        let before = (
            self.diagnostics.len(),
            self.references.len(),
            self.missing_uses.len(),
            self.respellings.len(),
            self.resolved,
        );
        let reads_before = self.local_reads.len();
        self.enter(i, own, form);
        if imports {
            self.check_import_list(form);
        }
        scope::walk_top(form, self);
        let clean = self.diagnostics.len() == before.0
            && self.missing_uses.len() == before.2
            && self.respellings.len() == before.3;
        if clean {
            if let Some(bytes) = crate::walk_cache::encode(
                form,
                &self.references[before.1..],
                &self.local_reads[reads_before..],
                self.resolved - before.4,
            ) {
                memo.keep(i, bytes);
            }
        }
    }

    /// Start top-level form `i`.
    fn enter(&mut self, i: usize, own: Namespace, form: &Spanned) {
        self.top_level = i;
        self.own = own;
        self.report_unused = (self.unused_for)(i);
        self.symbols.clear();
        collect_symbols(form, &mut self.symbols);
    }

    fn locals_in_scope(&self) -> Vec<&str> {
        self.frames
            .iter()
            .rev()
            .flat_map(|f| f.iter().map(|l| l.name.as_str()))
            .collect()
    }

    /// Resolve a local by name, innermost first, marking it read.
    fn read_local(&mut self, name: &str) -> bool {
        for frame in self.frames.iter_mut().rev() {
            if let Some(l) = frame.iter_mut().rev().find(|l| l.name == name) {
                l.used = true;
                return true;
            }
        }
        false
    }

    fn is_local(&self, name: &str) -> bool {
        self.frames.iter().flatten().any(|l| l.name == name)
    }

    /// Record a non-local reference under both rules.
    fn record(&mut self, node: &Spanned, name: &str, opaque: bool) {
        let ns = self.table.ns_target(name, &self.own, self.top_level);
        self.record_as(node, name, opaque, ns);
    }

    fn record_as(&mut self, node: &Spanned, name: &str, opaque: bool, ns: Target) {
        let flat = self.flat_target(name);
        self.record_targets(node, name, opaque, flat, ns);
    }

    fn record_builtin(&mut self, node: &Spanned, name: &str, opaque: bool) {
        let builtin = Target::Builtin(name.to_string());
        self.record_targets(node, name, opaque, builtin.clone(), builtin);
    }

    fn record_targets(
        &mut self,
        node: &Spanned,
        name: &str,
        opaque: bool,
        flat: Target,
        ns: Target,
    ) {
        // B0012: another bidama's definition, reached bare only because the
        // one global environment holds it.
        if let Target::Def(Namespace::Bidama(owner), n) = &flat {
            // Only a bidama this file's own imports loaded: a definition some
            // OTHER file of the program brought in says nothing about what
            // this file meant, and must not make its builtin call an error.
            let foreign = &Namespace::Bidama(owner.clone()) != &self.own
                && self.use_closure().contains(owner);
            let bridged = match &ns {
                Target::Unbound => true,
                Target::Builtin(_) => {
                    !blue_lang_syntax::MASTER_VERBS.contains(&name)
                        && self.table.flat_era_open(owner, n)
                }
                _ => false,
            };
            if foreign && blue_lang_syntax::qualified(name).is_none() && bridged {
                let uses = self
                    .table
                    .imports_of(self.top_level)
                    .is_some_and(|i| i.uses.contains(owner));
                let written = format!("{}::{n}", blue_lang_syntax::spell_level(owner));
                let mut d = Diagnostic::new(
                    Code::B0012,
                    format!(
                        "`{n}` is bidama `{owner}`'s, and this file reaches it only because something loaded `{owner}`"
                    ),
                    node.span,
                )
                .at_top_level(self.top_level)
                .with_help(format!(
                    "list it, `use(\"{owner}\", [:{n}])`, or write `{written}`{}",
                    if uses {
                        String::new()
                    } else {
                        format!("; the file must `use(\"{owner}\")` (and, in a bidama, `needs` it)")
                    }
                ));
                if uses {
                    d = d.with_fix(Fix {
                        then: crate::Then::Nothing,
                        claim: crate::Claim::Open,
                        message: format!("write `{written}`"),
                        edits: vec![Edit {
                            home: crate::Home::Source,
                            span: node.span,
                            original: name.to_string(),
                            replacement: written,
                        }],
                        applicability: Applicability::MachineApplicable,
                    });
                } else if matches!(self.own, Namespace::File(_)) {
                    self.missing_uses.push(MissingUse {
                        diagnostic: self.diagnostics.len(),
                        top_level: self.top_level,
                        owner: owner.clone(),
                        name: n.clone(),
                    });
                }
                self.diagnostics.push(d);
            }
        }
        self.legacy_reference(node.span, name, &ns);
        let position = std::mem::replace(&mut self.position, Position::Value);
        self.references.push(Reference {
            top_level: self.top_level,
            span: node.span,
            written: name.to_string(),
            opaque,
            shadowed: self.shadowed(name, &ns),
            locals: self
                .locals_in_scope()
                .into_iter()
                .map(str::to_string)
                .collect(),
            position,
            nullary_flat: self.bare_facts(&flat).0,
            nullary_ns: self.bare_facts(&ns).0,
            canonically_bare: self.bare_facts(&ns).1,
            flat,
            ns,
            node: std::ptr::from_ref(node) as usize,
        });
    }

    /// B0021: a reference through a bridge alias — an old, prefixed name of a
    /// renamed definition. Its severity is derived: an error inside the
    /// distribution the bidama ships in, a warning for any other caller.
    fn legacy_reference(&mut self, span: Span, name: &str, ns: &Target) {
        let (qualifier, part) = match blue_lang_syntax::qualified(name) {
            Some((p, n)) => (Some(p), n),
            None => (None, name),
        };
        let Target::Def(target @ Namespace::Bidama(_), canonical) = ns else {
            return;
        };
        // The bidama the old name was spelled against: the qualifier's, or
        // for a bare name the bidama whose alias lands where it resolved.
        let found = self.table.scopes.iter().find_map(|s| match &s.namespace {
            Namespace::Bidama(p) if qualifier.is_none_or(|q| q == p) => s
                .alias_of(part)
                .filter(|a| {
                    a.bridge && &a.canonical == canonical && &s.namespace_of_name(part) == target
                })
                .map(|a| (p.clone(), a.clone())),
            _ => None,
        });
        let Some((pkg, alias)) = found else {
            return;
        };
        // A bare name the file imports from the new home IS the new name,
        // even where the moved-from bidama's own alias also spells it.
        if let (None, Some(home)) = (qualifier, &alias.home) {
            let imported = self
                .table
                .imports_of(self.top_level)
                .and_then(|i| i.names.get(part))
                .is_some_and(|ps| ps.contains(home));
            if imported && &alias.canonical == part {
                return;
            }
        }
        let replacement = match (&alias.home, qualifier) {
            (Some(_), _) | (None, Some(_)) => alias.spelled(&pkg),
            (None, None) => canonical.clone(),
        };
        let original = qualifier.map_or_else(|| part.to_string(), |q| format!("{q}::{part}"));
        let d = self.legacy_diagnostic(span, &pkg, part, &alias, original, replacement);
        let d = self.using_home(d, &alias);
        self.diagnostics.push(d);
    }

    /// A moved name's fix spells its new home qualified, so the file must
    /// `use` that home: every fix of `d` also adds the `use` it lacks.
    /// The fix that writes `replacement` for the name at `span`, and, for a
    /// retired word, its replacement's arguments after the call's own. None
    /// when the word is retired and the reference is not a call with
    /// arguments: there is nowhere to put them.
    fn retired_edits(
        &self,
        span: Span,
        original: String,
        replacement: String,
        alias: &Alias,
    ) -> Option<Fix> {
        let mut edits = vec![Edit {
            home: crate::Home::Source,
            span,
            original,
            replacement: replacement.clone(),
        }];
        if let Some(args) = &alias.append {
            let at = self.call_tail?;
            edits.push(Edit {
                home: crate::Home::Source,
                span: Span::new(at, at),
                original: String::new(),
                replacement: format!(", {args}"),
            });
        }
        Some(Fix {
            then: crate::Then::Nothing,
            claim: crate::Claim::Open,
            message: format!("write `{replacement}`"),
            edits,
            applicability: Applicability::MachineApplicable,
        })
    }

    fn using_home(&self, mut d: Diagnostic, alias: &Alias) -> Diagnostic {
        let Some(home) = &alias.home else {
            return d;
        };
        let imports = self.table.imports_of(self.top_level);
        let used = self.own == Namespace::Bidama(home.clone())
            || imports.is_some_and(|i| i.uses.contains(home));
        if used {
            return d;
        }
        let edit = use_insertion(imports, &format!("use(\"{home}\")"));
        for fix in &mut d.fixes {
            fix.edits.push(edit.clone());
        }
        d
    }

    fn legacy_diagnostic(
        &self,
        span: Span,
        pkg: &str,
        old: &str,
        alias: &Alias,
        original: String,
        replacement: String,
    ) -> Diagnostic {
        let (new, since) = (&alias.canonical, &alias.since);
        let message = match &alias.home {
            Some(home) => format!(
                "`{old}` is the old name of `{}::{new}`, moved out of bidama `{pkg}` in {since}",
                blue_lang_syntax::spell_level(home)
            ),
            None => {
                format!("`{old}` is the old name of bidama `{pkg}`'s `{new}` (renamed in {since})")
            }
        };
        let mut d = Diagnostic::new(Code::B0021, message, span)
            .at_top_level(self.top_level)
            .with_help(format!(
                "write `{replacement}`; the old name resolves only until `{pkg}`'s next minor version"
            ))
            .with_fix(Fix { then: crate::Then::Nothing, claim: crate::Claim::Open,
                message: format!("write `{replacement}`"),
                edits: vec![Edit { home: crate::Home::Source,
                    span,
                    original,
                    replacement,
                }],
                applicability: Applicability::MachineApplicable,
            });
        if !self.table.inside_distribution(self.top_level, pkg) {
            d.severity = crate::Severity::Warning;
        }
        d
    }

    /// The candidates `ns` won over, for a bare name.
    fn shadowed(&self, name: &str, ns: &Target) -> Vec<(Tier, Namespace)> {
        if blue_lang_syntax::qualified(name).is_some()
            || !matches!(ns, Target::Def(..) | Target::Builtin(_))
        {
            return Vec::new();
        }
        let key = (self.top_level, name.to_string());
        if let Some(known) = self.shadows.borrow().get(&key) {
            return known.clone();
        }
        let found = self.shadowed_afresh(name);
        self.shadows.borrow_mut().insert(key, found.clone());
        found
    }

    fn shadowed_afresh(&self, name: &str) -> Vec<(Tier, Namespace)> {
        let tiers = self.table.tiers_of(name, &self.own, self.top_level);
        let Some(win) = tiers.iter().position(|(_, nss)| !nss.is_empty()) else {
            return Vec::new();
        };
        tiers[win + 1..]
            .iter()
            .flat_map(|(t, nss)| nss.iter().map(move |n| (*t, n.clone())))
            .collect()
    }

    /// A reference to `name` at `span`. `opaque`: inside a macro's arguments,
    /// where an unresolved name is not reported.
    fn reference_at(&mut self, node: &Spanned, name: &str, opaque: bool) {
        let span = node.span;
        if self.read_local(name) {
            self.local_reads.push(LocalRead {
                top_level: self.top_level,
                span,
                name: name.to_owned(),
            });
            self.resolved += 1;
            return;
        }
        if let Some((pkg, n)) = blue_lang_syntax::qualified(name) {
            self.record(node, name, opaque);
            self.qualified_reference(span, pkg, n);
            return;
        }
        let table = self.table;
        let resolution = table.resolve_from(name, &self.own, self.top_level);
        self.record_as(node, name, opaque, NameTable::target_of(name, &resolution));
        match resolution {
            Resolution::Found { .. } => {
                self.resolved += 1;
                return;
            }
            Resolution::Ambiguous { tier, namespaces } => {
                let list = namespaces
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" and ");
                let mut d = Diagnostic::new(
                    Code::B0009,
                    format!("`{name}` is defined in both {list}"),
                    span,
                )
                .at_top_level(self.top_level)
                .with_help(format!(
                    "both are {tier:?}-tier definitions, so nothing says which is meant; list it from one `use` and write the other by its full path"
                ));
                for ns in &namespaces {
                    if let Some(b) = self
                        .table
                        .scopes()
                        .iter()
                        .find(|s| &&s.namespace == ns)
                        .and_then(|s| s.get(name))
                    {
                        // Related spans must be in THIS form's file; a
                        // definition elsewhere is named in the message only.
                        if b.top_level == Some(self.top_level) {
                            if let Some(sp) = b.span {
                                d = d.with_related(sp, format!("defined in {ns}"));
                            }
                        }
                    }
                }
                self.diagnostics.push(d);
                return;
            }
            Resolution::Unbound => {}
        }
        if name == blue_lang_syntax::guard::RETURN {
            return;
        }
        if name == "use" && !opaque {
            let d = Diagnostic::new(
                Code::B0073,
                "this `use` names no path the loader can read before the program runs".to_string(),
                span,
            )
            .at_top_level(self.top_level)
            .with_help(
                "write the path as a literal at the top of the file: `use(\"thing/sub\")`; a path held in a variable is known only when the program runs, and imports are read before that",
            );
            self.diagnostics.push(d);
            return;
        }
        // Names blue cannot spell and no program binds (`a/b` module paths
        // from `require`) are the module system's, not this pass's.
        if name.contains('/') || opaque {
            return;
        }
        // Another bidama defines it, and the file neither lists nor
        // qualifies it: that is B0012's, reported with its fix in `record`.
        if let Target::Def(Namespace::Bidama(owner), _) = self.flat_target(name) {
            if self.use_closure().contains(&owner) {
                return;
            }
        }
        if self.table.bidama(name).is_some() {
            let d = Diagnostic::new(
                Code::B0020,
                format!("`{name}` is a bidama, not a value"),
                span,
            )
            .at_top_level(self.top_level)
            .with_help(format!(
                "blue qualifies with `::`: `{name}.f(x)` is read as `f({name}, x)` (B0028) and `{name} / f` is a division, each of a value named `{name}`; write `{name}::f(x)`"
            ));
            self.diagnostics.push(d);
            return;
        }
        let renamed: Vec<(String, Alias)> = self
            .use_closure()
            .iter()
            .filter_map(|p| {
                let a = self.table.bidama(p)?.alias_of(name)?;
                Some((p.clone(), a.clone()))
            })
            .collect();
        if let [(pkg, alias)] = renamed.as_slice() {
            let since = &alias.since;
            let replacement = if alias.home.as_deref() == Some(pkg.as_str()) {
                alias.canonical.clone()
            } else {
                alias.spelled(pkg)
            };
            let help = match &alias.append {
                Some(args) => format!(
                    "`{name}` retired from bidama `{pkg}` at {since}: `{name}(x)` is `{replacement}(x, {args})`; `blue check --fix` writes it"
                ),
                None => format!(
                    "`{name}` was bidama `{pkg}`'s, `{replacement}` since {since}, and the bridge has closed"
                ),
            };
            let d = Diagnostic::new(Code::B0001, format!("unbound name `{name}`"), span)
                .at_top_level(self.top_level)
                .with_help(help);
            let d = match self.retired_edits(span, name.to_string(), replacement, alias) {
                Some(fix) => self.using_home(d.with_fix(fix), alias),
                None => d,
            };
            self.diagnostics.push(d);
            return;
        }
        let candidates = self.suggestions(name);
        let mut d = Diagnostic::new(Code::B0001, format!("unbound name `{name}`"), span)
            .at_top_level(self.top_level);
        d = match candidates.as_slice() {
            [] => d.with_help(
                "no name in scope is close to it; define it, or `use` the bidama that defines it",
            ),
            [one] => d.with_help(format!("did you mean `{}` ({})?", one.name, one.namespace)),
            many => d.with_help(format!(
                "did you mean {}?",
                many.iter()
                    .map(|c| format!("`{}` ({})", c.name, c.namespace))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        };
        for c in &candidates {
            d = d.with_fix(Fix {
                then: crate::Then::Nothing,
                claim: crate::Claim::Open,
                message: format!("replace with `{}` ({})", c.name, c.namespace),
                edits: vec![Edit {
                    home: crate::Home::Source,
                    span,
                    original: name.to_string(),
                    replacement: c.name.clone(),
                }],
                applicability: Applicability::MaybeIncorrect,
            });
        }
        self.diagnostics.push(d);
    }
}

struct MissingUse {
    diagnostic: usize,
    top_level: usize,
    owner: String,
    name: String,
}

impl Walker<'_> {
    fn use_insertion(&self, top_level: usize, line: &str) -> Edit {
        use_insertion(self.table.imports_of(top_level), line)
    }

    fn attach_missing_uses(&mut self) {
        let mut wanted: BTreeMap<(usize, String), BTreeSet<String>> = BTreeMap::new();
        for m in &self.missing_uses {
            wanted
                .entry((self.table.file_of(m.top_level), m.owner.clone()))
                .or_default()
                .insert(m.name.clone());
        }
        let pending = std::mem::take(&mut self.missing_uses);
        for m in pending {
            let names = &wanted[&(self.table.file_of(m.top_level), m.owner.clone())];
            let listed: Vec<&str> = names.iter().map(String::as_str).collect();
            let line = format!(
                "use(\"{}\", {})",
                m.owner,
                blue_lang_syntax::words::render_keywords(&listed)
            );
            let edit = self.use_insertion(m.top_level, &line);
            let d = &mut self.diagnostics[m.diagnostic];
            d.fixes.push(Fix {
                then: crate::Then::Nothing,
                claim: crate::Claim::Open,
                message: format!("add `{line}`"),
                edits: vec![edit],
                applicability: Applicability::MachineApplicable,
            });
        }
    }

    fn bare_builtin(&self, name: &str) -> bool {
        let builtin = Target::Builtin(name.to_string());
        !self.locals_in_scope().contains(&name)
            && self.table.ns_target(name, &self.own, self.top_level) == builtin
            && self.flat_target(name) == builtin
    }

    fn chain_call(&mut self, node: &Spanned, whole: &Spanned, name: &str, argc: usize) {
        let resolved_builtin = self.references.last().is_some_and(|r| {
            matches!(&r.ns, Target::Builtin(b) if b == name)
                && matches!(&r.flat, Target::Builtin(b) if b == name)
        });
        if argc != 1 || !resolved_builtin || self.locals_in_scope().contains(&name) {
            return;
        }
        let Some(arg) = whole.as_list().and_then(|items| items.get(1)) else {
            return;
        };
        let Some(rule) = crate::chains::simplifies(name, arg, &|h| self.bare_builtin(h)) else {
            return;
        };
        self.respellings.push((
            std::ptr::from_ref(node) as usize,
            crate::respell::Respelling {
                span: whole.span,
                respell: crate::respell::Respell::Chain(rule),
                qualify: false,
                error_builtin: false,
            },
        ));
        if !self.report_unused {
            return;
        }
        self.diagnostics.push(
            Diagnostic::new(
                Code::B0045,
                format!(
                    "`{name}` leaves its argument alone here ({} {}); the call is its argument",
                    rule.id, rule.slug
                ),
                whole.span,
            )
            .at_top_level(self.top_level)
            .with_help("`blue fmt --write`, `blue run` and `blue check --fix` replace the call with its argument"),
        );
    }

    fn text_name_call(&mut self, node: &Spanned, whole: &Spanned, name: &str) {
        let resolved_builtin = matches!(
            self.references.last().map(|r| &r.ns),
            Some(Target::Builtin(b)) if b == name
        );
        if !resolved_builtin {
            return;
        }
        let Some(at) = crate::respell::text_name(name) else {
            return;
        };
        let Some(arg) = whole.as_list().and_then(|items| items.get(at)) else {
            return;
        };
        let Some(text) = crate::respell::name_string(arg) else {
            return;
        };
        self.respellings.push((
            std::ptr::from_ref(node) as usize,
            crate::respell::Respelling {
                span: whole.span,
                respell: crate::respell::Respell::TextName(at),
                qualify: false,
                error_builtin: false,
            },
        ));
        if !self.report_unused {
            return;
        }
        self.diagnostics.push(
            Diagnostic::new(
                Code::B0067,
                format!("`{name}` reads `\"{text}\"` as a name: write `:{text}`"),
                arg.span,
            )
            .at_top_level(self.top_level)
            .with_help(format!(
                "`{name}` treats the string and the keyword as the same text; `blue fmt --write`, `blue run` and `blue check --fix` write `:{text}`"
            ))
            .with_fix(Fix { then: crate::Then::Nothing, claim: crate::Claim::Open,
                message: format!("write `:{text}`"),
                edits: vec![Edit { home: crate::Home::Source,
                    span: arg.span,
                    original: format!("\"{text}\""),
                    replacement: format!(":{text}"),
                }],
                applicability: Applicability::MachineApplicable,
            }),
        );
    }

    fn synonym_call(&mut self, node: &Spanned, whole: &Spanned, name: &str, argc: usize) {
        let resolved_builtin = matches!(
            self.references.last().map(|r| &r.ns),
            Some(Target::Builtin(b)) if b == name
        );
        if !resolved_builtin {
            return;
        }
        let Some(syn) = crate::respell::synonym(name, argc) else {
            return;
        };
        let target = match syn.respell {
            crate::respell::Respell::Rename(to) => Some(to),
            crate::respell::Respell::Raise => Some("raise"),
            _ => None,
        };
        let qualify = target.is_some_and(|t| t != "mod" && !self.bare_builtin(t));
        let error_builtin = self.bare_builtin("error");
        self.respellings.push((
            std::ptr::from_ref(node) as usize,
            crate::respell::Respelling {
                span: whole.span,
                respell: syn.respell,
                qualify,
                error_builtin,
            },
        ));
        if !self.report_unused {
            return;
        }
        let mut d = Diagnostic::new(
            syn.code,
            format!("`{name}` is written `{}`", syn.written),
            whole.span,
        )
        .at_top_level(self.top_level)
        .with_help("`blue fmt --write`, `blue run` and `blue check --fix` rewrite it");
        if let (crate::respell::Respell::Rename(to), false) =
            (syn.respell, to_is_operator(syn.respell))
        {
            let replacement = if qualify {
                format!("blue::{to}")
            } else {
                to.to_string()
            };
            d = d.with_fix(Fix {
                then: crate::Then::Nothing,
                claim: crate::Claim::Open,
                message: format!("write `{replacement}`"),
                edits: vec![Edit {
                    home: crate::Home::Source,
                    span: node.span,
                    original: name.to_string(),
                    replacement,
                }],
                applicability: Applicability::MachineApplicable,
            });
        }
        self.diagnostics.push(d);
    }

    /// `pkg::n`: exact, and checked to be what it says. The package must be
    /// one this file `use`s (B0010) and must define `n` (B0011); `blue::n`
    /// must name a builtin.
    fn qualified_reference(&mut self, span: Span, pkg: &str, n: &str) {
        if pkg == BUILTIN_QUALIFIER {
            if self.table.builtin(n) {
                self.resolved += 1;
                let builtin = Target::Builtin(n.to_string());
                if !self.is_local(n)
                    && self.table.ns_target(n, &self.own, self.top_level) == builtin
                    && self.flat_target(n) == builtin
                    && !TWINS.get().is_some_and(|twinned| twinned(n))
                {
                    self.redundant(span, pkg, n, "the bare name is the builtin here");
                }
                return;
            }
            let d = Diagnostic::new(Code::B0011, format!("`blue::{n}` names no builtin"), span)
                .at_top_level(self.top_level)
                .with_help(
                    "`blue::` qualifies the interpreter's own names; drop the qualifier to name a program definition",
                );
            self.diagnostics.push(d);
            return;
        }
        // A bidama may always name itself: `heni::status` inside heni, where
        // a local `status` hides the bare name.
        let written = blue_lang_syntax::spell_level(pkg);
        let level = match self.table.level_of(pkg, n, &self.own, self.top_level) {
            LevelHit::Level(l) => l,
            LevelHit::Ambiguous(levels) => {
                let list: Vec<String> = levels
                    .iter()
                    .map(|l| format!("`{}::{n}`", blue_lang_syntax::spell_level(l)))
                    .collect();
                let d = Diagnostic::new(
                    Code::B0009,
                    format!("`{written}::{n}` could be {}", list.join(" or ")),
                    span,
                )
                .at_top_level(self.top_level)
                .with_help(format!(
                    "two imports fit `{written}`, and load order never picks; write the full path, {}",
                    list.join(" or ")
                ));
                self.diagnostics.push(d);
                return;
            }
            LevelHit::Miss => {
                let d = Diagnostic::new(
                    Code::B0010,
                    format!(
                        "`{written}::{n}` is qualified by `{written}`, which this file does not `use`"
                    ),
                    span,
                )
                .at_top_level(self.top_level);
                let levels = match self.table.level_below(pkg, n, &self.own, self.top_level) {
                    LevelHit::Level(level) => vec![level],
                    LevelHit::Ambiguous(levels) => levels,
                    LevelHit::Miss => Vec::new(),
                };
                let full: Vec<String> = levels
                    .iter()
                    .map(|l| format!("{}::{n}", blue_lang_syntax::spell_level(l)))
                    .collect();
                let line = format!("use(\"{pkg}\")");
                let add_use =
                    matches!(self.own, Namespace::File(_)) && self.table.bidama(pkg).is_some();
                let import = format!(
                    "add `{line}` to the file's imports (and `needs(\"{}\", …)` to its Bluefile, inside a bidama)",
                    blue_lang_syntax::root_of(pkg)
                );
                let spelled: Vec<String> = full.iter().map(|f| format!("`{f}`")).collect();
                let spelled = spelled.join(" or ");
                let d = d.with_help(match (full.is_empty(), add_use) {
                    (true, _) => import,
                    (false, false) => {
                        format!("a qualified name is the full path of its level: write {spelled}")
                    }
                    (false, true) => format!(
                        "{import}; or, for a level below an import, write its full path, {spelled}"
                    ),
                });
                let d = match (add_use, levels.as_slice(), full.as_slice()) {
                    (true, _, _) => {
                        let edit = self.use_insertion(self.top_level, &line);
                        d.with_fix(Fix {
                            then: crate::Then::Nothing,
                            claim: crate::Claim::Open,
                            message: format!("add `{line}`"),
                            edits: vec![edit],
                            applicability: Applicability::MachineApplicable,
                        })
                    }
                    (false, [level], [one])
                        if self.table.bidama(level).is_some_and(|s| s.get(n).is_some()) =>
                    {
                        d.with_fix(write_fix(span, format!("{written}::{n}"), one.clone()))
                    }
                    (false, _, _) => d,
                };
                self.diagnostics.push(d);
                return;
            }
        };
        if self
            .table
            .bidama(&level)
            .is_some_and(|s| s.get(n).is_some())
        {
            self.resolved += 1;
            let shadowed_by_local =
                self.locals_in_scope().contains(&n) || blue_lang_syntax::LOWERED_HEADS.contains(&n);
            if pkg != level {
                if !self.table.is_bridged_name(blue_lang_syntax::root_of(pkg)) {
                    self.non_canonical(span, pkg, &level, n);
                }
            } else if shadowed_by_local {
            } else if self.own == Namespace::Bidama(level.clone()) {
                self.redundant(span, pkg, n, "it is this bidama's own definition");
            } else if self
                .table
                .imports_of(self.top_level)
                .and_then(|i| i.names.get(n))
                .is_some_and(|ps| ps.len() == 1 && ps[0] == level)
            {
                self.redundant(span, pkg, n, "the file lists it from that bidama");
            }
            return;
        }
        let d = self.no_such_definition(span, &level, n, true);
        self.diagnostics.push(d);
    }

    /// B0076: a qualifier that is not the full path of the level it reaches.
    fn non_canonical(&mut self, span: Span, written: &str, level: &str, n: &str) {
        let written = blue_lang_syntax::spell_level(written);
        let full = format!("{}::{n}", blue_lang_syntax::spell_level(level));
        let d = Diagnostic::new(
            Code::B0076,
            format!("`{written}::{n}` is written `{full}`: a qualified name is the full path of its level"),
            span,
        )
        .at_top_level(self.top_level)
        .with_fix(write_fix(span, format!("{written}::{n}"), full));
        self.diagnostics.push(d);
    }

    /// B0018: a qualifier that changes nothing.
    fn redundant(&mut self, span: Span, pkg: &str, n: &str, why: &str) {
        let pkg = blue_lang_syntax::spell_level(pkg);
        let d = Diagnostic::new(
            Code::B0018,
            format!("`{pkg}::{n}` needs no qualifier: {why}"),
            span,
        )
        .at_top_level(self.top_level)
        .with_fix(Fix {
            then: crate::Then::Nothing,
            claim: crate::Claim::Open,
            message: format!("write `{n}`"),
            edits: vec![Edit {
                home: crate::Home::Source,
                span,
                original: format!("{pkg}::{n}"),
                replacement: n.to_string(),
            }],
            applicability: Applicability::MachineApplicable,
        });
        self.diagnostics.push(d);
    }

    fn parenthesized_nullary(&mut self, head: &Spanned, whole: &Spanned, name: &str) {
        let spelled = match blue_lang_syntax::qualified(name) {
            Some((pkg, n)) => format!("{}::{n}", blue_lang_syntax::spell_level(pkg)),
            None => name.to_string(),
        };
        let mut d = Diagnostic::new(
            Code::B0023,
            format!("`{spelled}` takes no arguments, so it is called by writing `{spelled}`"),
            whole.span,
        )
        .at_top_level(self.top_level)
        .with_help(format!(
            "write `{spelled}`; `blue fmt --write` rewrites every such call, and `() -> {spelled}` is the function itself as a value"
        ));
        if whole.span != head.span {
            d = d.with_fix(Fix {
                then: crate::Then::Nothing,
                claim: crate::Claim::Open,
                message: format!("write `{spelled}`"),
                edits: vec![Edit {
                    home: crate::Home::Source,
                    span: whole.span,
                    original: format!("{spelled}()"),
                    replacement: spelled,
                }],
                applicability: Applicability::MachineApplicable,
            });
        }
        self.diagnostics.push(d);
    }

    /// B0011: `pkg` defines no `n`. Suggests the package that does, and the
    /// nearest names `pkg` has.
    fn no_such_definition(&self, span: Span, level: &str, n: &str, qualified: bool) -> Diagnostic {
        let spelled_level = blue_lang_syntax::spell_level(level);
        let pkg = spelled_level.as_str();
        if self
            .table
            .levels()
            .contains(blue_lang_syntax::qualify(level, n).as_str())
        {
            let child = blue_lang_syntax::qualify(level, n);
            let mut d = Diagnostic::new(
                Code::B0011,
                format!("`{pkg}::{n}` is a level, not a definition"),
                span,
            )
            .at_top_level(self.top_level);
            if let Some(what) = self.table.level_contents(&child) {
                d = d.with_help(what);
            }
            return d;
        }
        let contents = self.table.level_contents(level);
        let with_contents = |help: String| match &contents {
            Some(c) => format!("{help}; {c}"),
            None => help,
        };
        let owners: Vec<&str> = self
            .table
            .scopes()
            .iter()
            .filter_map(|s| match &s.namespace {
                Namespace::Bidama(p) if p != level && s.get(n).is_some() => Some(p.as_str()),
                _ => None,
            })
            .collect();
        let mut near: Vec<(usize, String)> = self
            .table
            .bidama(level)
            .map(|s| {
                s.bindings()
                    .filter_map(|b| suggest::closeness(n, &b.name).map(|d| (d, b.name.clone())))
                    .collect()
            })
            .unwrap_or_default();
        near.sort();
        near.truncate(3);
        let mut d = Diagnostic::new(
            Code::B0011,
            format!("bidama `{pkg}` defines no `{n}`"),
            span,
        )
        .at_top_level(self.top_level);
        // A closed bridge: the ledger still says what it was renamed to.
        if let Some(a) = self.table.bidama(level).and_then(|s| s.alias_of(n)) {
            let a = a.clone();
            let d = d.with_help(match &a.append {
                Some(args) => format!(
                    "`{n}` retired at {}: `{pkg}::{n}(x)` is `{}(x, {args})`; `blue check --fix` writes it",
                    a.since,
                    a.spelled(pkg)
                ),
                None => format!(
                    "`{n}` is `{}` since {} (`legacy_names`), and the bridge has closed",
                    a.spelled(pkg),
                    a.since
                ),
            });
            let retired_here = a.append.is_some() && a.home.as_deref() == Some(pkg);
            let (original, replacement) = match (qualified, &a.home) {
                (true, _) => (format!("{pkg}::{n}"), a.spelled(pkg)),
                (false, None) => (format!(":{n}"), format!(":{}", a.canonical)),
                (false, Some(_)) if retired_here => (format!(":{n}"), format!(":{}", a.canonical)),
                // A moved name leaves the import list: its home is another `use`.
                (false, Some(_)) => return d,
            };
            let fix = if qualified {
                self.retired_edits(span, original, replacement, &a)
            } else {
                Some(Fix {
                    then: crate::Then::Nothing,
                    claim: crate::Claim::Open,
                    message: format!("write `{replacement}`"),
                    edits: vec![Edit {
                        home: crate::Home::Source,
                        span,
                        original,
                        replacement,
                    }],
                    applicability: Applicability::MachineApplicable,
                })
            };
            return match fix {
                Some(fix) => self.using_home(d.with_fix(fix), &a),
                None => d,
            };
        }
        let mut offers: Vec<String> = owners
            .iter()
            .map(|o| format!("{}::{n}", blue_lang_syntax::spell_level(o)))
            .collect();
        offers.extend(near.iter().map(|(_, c)| format!("{pkg}::{c}")));
        d = match (owners.as_slice(), offers.as_slice()) {
            ([owner, ..], _) => d.with_help(with_contents(format!(
                "`{n}` is defined in bidama `{owner}`"
            ))),
            (_, []) => d.with_help(with_contents(format!(
                "nothing in `{pkg}` is close to `{n}`"
            ))),
            (_, many) => d.with_help(with_contents(format!(
                "did you mean {}?",
                many.iter()
                    .map(|c| format!("`{c}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        };
        if qualified {
            for offer in offers {
                d = d.with_fix(Fix {
                    then: crate::Then::Nothing,
                    claim: crate::Claim::Open,
                    message: format!("replace with `{offer}`"),
                    edits: vec![Edit {
                        home: crate::Home::Source,
                        span,
                        original: format!("{pkg}::{n}"),
                        replacement: offer,
                    }],
                    applicability: Applicability::MaybeIncorrect,
                });
            }
        }
        d
    }

    /// The names a `use` lists must be the package's.
    fn check_import_list(&mut self, form: &Spanned) {
        for mut import in scope::use_targets(form).unwrap_or_default() {
            // A moved bidama's list is read where it moved (B0074).
            if let Some(b) = self.table.bridge_of(self.top_level, &import.package) {
                import.package.clone_from(&b.to);
            }
            for (n, span) in &import.names {
                if let Some(scope) = self
                    .table
                    .bidama(&import.package)
                    .filter(|s| s.get(n).is_some())
                {
                    let alias = scope.alias_of(n).filter(|a| a.bridge).cloned();
                    if let Some(a) = alias {
                        let mut d = self.legacy_diagnostic(
                            *span,
                            &import.package,
                            n,
                            &a,
                            format!(":{n}"),
                            format!(":{}", a.canonical),
                        );
                        // A moved name leaves the list: its home is another `use`.
                        if a.home.is_some() {
                            d.fixes.clear();
                        }
                        self.diagnostics.push(d);
                    }
                    continue;
                }
                let d = self.no_such_definition(*span, &import.package, n, false);
                self.diagnostics.push(d);
            }
        }
    }
}

impl Scopes for Walker<'_> {
    /// A special form is in no tier and wins. Otherwise a program definition
    /// the tier order reaches (own, or listed) beats a builtin macro of the
    /// same name, for a head as for any reference: keyed per namespace, the
    /// definition can exist beside the macro, and the runtime calls it.
    fn head_kind(&self, name: &str) -> Option<HeadKind> {
        let known = self.head_kinds.borrow().get(name).copied();
        let kind = known.unwrap_or_else(|| {
            let kind = self.table.head_kind(name);
            self.head_kinds.borrow_mut().insert(name.to_string(), kind);
            kind
        });
        if kind == Some(HeadKind::Macro)
            && matches!(
                self.table.ns_target(name, &self.own, self.top_level),
                Target::Def(..)
            )
        {
            return Some(HeadKind::Value);
        }
        kind
    }

    fn open(&mut self) {
        self.frames.push(Vec::new());
    }

    fn bind(&mut self, name: &str, span: Span, kind: BinderKind) {
        let frame = self.frames.last_mut().expect("bind with a frame open");
        // A second `define` of a name already in THIS frame (`x = x + 1`) is a
        // write to the same binding, not a new one.
        if frame.iter().any(|l| l.name == name) {
            return;
        }
        frame.push(Local {
            name: name.to_string(),
            span,
            kind,
            used: false,
        });
    }

    fn close(&mut self) {
        let frame = self.frames.pop().expect("close with a frame open");
        if !self.report_unused {
            return;
        }
        for l in frame {
            if l.used || l.name.starts_with('_') || SYNTHESIZED.contains(&l.name.as_str()) {
                continue;
            }
            let renamed = format!("_{}", l.name);
            let mut d = Diagnostic::new(
                Code::B0002,
                format!("{} `{}` is never read", noun(l.kind), l.name),
                l.span,
            )
            .at_top_level(self.top_level)
            .with_help(format!(
                "rename it `{renamed}` to say it is deliberately unused, or remove it"
            ));
            // Machine-applicable only when the new name appears nowhere in the
            // definition: then no reference can be captured by the rename.
            if !self.symbols.contains(&renamed) {
                d = d.with_fix(Fix {
                    then: crate::Then::Nothing,
                    claim: crate::Claim::Open,
                    message: format!("rename to `{renamed}`"),
                    edits: vec![Edit {
                        home: crate::Home::Source,
                        span: l.span,
                        original: l.name.clone(),
                        replacement: renamed,
                    }],
                    applicability: Applicability::MachineApplicable,
                });
            }
            self.diagnostics.push(d);
        }
    }

    fn reference(&mut self, node: &Spanned, name: &str, opaque: bool) {
        self.position = Position::Value;
        self.reference_at(node, name, opaque);
    }

    fn call(&mut self, node: &Spanned, whole: &Spanned, name: &str, opaque: bool) {
        let argc = whole.as_list().map_or(0, |items| items.len() - 1);
        self.position = Position::Call(argc);
        self.call_tail = whole
            .as_list()
            .filter(|items| items.len() > 1)
            .and_then(|items| items.last())
            .map(|a| a.span.end);
        let before = self.references.len();
        if self.is_local(name)
            && whole
                .as_list()
                .is_some_and(blue_lang_syntax::is_lowered_call)
        {
            self.resolved += 1;
            self.record_builtin(node, name, opaque);
            self.position = Position::Value;
            self.call_tail = None;
            return;
        }
        self.reference_at(node, name, opaque);
        self.position = Position::Value;
        self.call_tail = None;
        let parenthesized = argc == 0
            && !opaque
            && self.report_unused
            && self.references.len() > before
            && self.references.last().is_some_and(|r| r.canonically_bare);
        if parenthesized {
            self.parenthesized_nullary(node, whole, name);
        }
        if !opaque && self.references.len() > before {
            self.synonym_call(node, whole, name, argc);
            self.chain_call(node, whole, name, argc);
            self.text_name_call(node, whole, name);
        }
    }

    fn place(&mut self, node: &Spanned, name: &str, opaque: bool) {
        self.position = Position::Place;
        self.reference_at(node, name, opaque);
        self.position = Position::Value;
    }

    fn target(&mut self, node: &Spanned, name: &str, opaque: bool) {
        self.place(node, name, opaque);
        let what = match self.table.ns_target(name, &self.own, self.top_level) {
            Target::Builtin(_) => "a builtin",
            Target::Local => "a local",
            _ => return,
        };
        self.diagnostics.push(
            Diagnostic::new(
                Code::B0069,
                format!("a test targets a definition, and `{name}` is {what}"),
                node.span,
            )
            .at_top_level(self.top_level)
            .with_help("name a `def` of this file or of a bidama it uses"),
        );
    }

    /// A free symbol of a macro's template is qualified to the DEFINER's
    /// namespace (Clojure's syntax-quote rule), so the expansion means the
    /// same thing in every caller: a template naming its own bidama's `helper`
    /// expands to `pkg/helper` wherever it is used. Anything the definer's
    /// namespace does not bind stays as written — a builtin, or a name the
    /// expansion itself binds.
    fn template_symbol(&mut self, node: &Spanned, name: &str) {
        if self.frames.iter().any(|f| f.iter().any(|l| l.name == name)) {
            return;
        }
        let ns = self.table.ns_target(name, &self.own, self.top_level);
        if matches!(ns, Target::Def(..)) {
            self.references.push(Reference {
                top_level: self.top_level,
                span: node.span,
                written: name.to_string(),
                opaque: true,
                flat: self.flat_target(name),
                ns,
                shadowed: Vec::new(),
                locals: Vec::new(),
                position: Position::Syntax,
                nullary_flat: false,
                nullary_ns: false,
                canonically_bare: false,
                node: std::ptr::from_ref(node) as usize,
            });
        }
    }

    fn form(&mut self, whole: &Spanned, name: &str) {
        let Some(items) = whole.as_list() else {
            return;
        };
        if self.frames.iter().any(|f| f.iter().any(|l| l.name == name)) {
            return;
        }
        if name == "comment" {
            if self.report_unused {
                self.diagnostics.push(
                    Diagnostic::new(Code::B0103, "`comment(…)` is written `# …`", whole.span)
                        .at_top_level(self.top_level)
                        .with_help(
                            "write the note as a `#` line above the code it explains, and `nil` where the call stood as a value",
                        ),
                );
            }
            return;
        }
        let Some(syn) = crate::respell::synonym(name, items.len() - 1) else {
            return;
        };
        self.respellings.push((
            std::ptr::from_ref(&items[0]) as usize,
            crate::respell::Respelling {
                span: whole.span,
                respell: syn.respell,
                qualify: false,
                error_builtin: false,
            },
        ));
        if self.report_unused {
            self.diagnostics.push(
                Diagnostic::new(
                    syn.code,
                    format!("`{name}` is written `{}`", syn.written),
                    whole.span,
                )
                .at_top_level(self.top_level)
                .with_help("`blue fmt --write`, `blue run` and `blue check --fix` rewrite it"),
            );
        }
    }

    fn head(&mut self, node: &Spanned, name: &str, kind: HeadKind) {
        match kind {
            // A macro head is a reference to the macro: a program's own
            // `defmacro` is keyed like any definition.
            HeadKind::Macro => {
                self.resolved += 1;
                if !self.frames.iter().any(|f| f.iter().any(|l| l.name == name)) {
                    self.position = Position::Syntax;
                    self.record(node, name, false);
                }
            }
            HeadKind::SpecialForm
                if !matches!(
                    name,
                    "define"
                        | "define-typed"
                        | "defmacro"
                        | "use"
                        | "legacy_names"
                        | "namespace"
                        | "blueshift"
                ) =>
            {
                self.resolved += 1;
            }
            _ => {}
        }
    }
}
thread_local! {
    static TIERS_OF: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static NULLARIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static USE_CLOSURES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static FLAT_TARGETS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static HEAD_KINDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static RESOLVES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times this thread listed a name's candidates in every tier, and
/// asked whether a target is nullary.
#[must_use]
pub fn tier_and_nullary_reads() -> (usize, usize) {
    (
        TIERS_OF.with(std::cell::Cell::get),
        NULLARIES.with(std::cell::Cell::get),
    )
}

/// How many times this thread built a file's `use` closure.
#[must_use]
pub fn use_closure_builds() -> usize {
    USE_CLOSURES.with(std::cell::Cell::get)
}

static TWINS: std::sync::OnceLock<fn(&str) -> bool> = std::sync::OnceLock::new();

pub fn provide_twins(twinned: fn(&str) -> bool) {
    let _ = TWINS.set(twinned);
}

/// How many times this thread worked out a name's flat target.
#[must_use]
pub fn flat_target_reads() -> usize {
    FLAT_TARGETS.with(std::cell::Cell::get)
}

/// How many times this thread read a head's kind from every scope.
#[must_use]
pub fn head_kind_reads() -> usize {
    HEAD_KINDS.with(std::cell::Cell::get)
}

/// How many times this thread resolved a bare name through the tiers.
#[must_use]
pub fn resolves() -> usize {
    RESOLVES.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blue_lang_syntax::parse_program_tree;

    /// A table with a handful of builtins, standing in for the runtime's.
    fn table(forms: &[Spanned]) -> NameTable {
        let mut t = NameTable::new();
        t.add_program(forms, |_| Namespace::File("t.b".into()));
        let mut sf = Scope::new(Namespace::SpecialForm);
        for n in [
            "if", "lambda", "define", "begin", "let", "cond", "quote", "not", "set!", "try",
        ] {
            sf.bind(Binding {
                name: n.into(),
                kind: ScopeKind::SpecialForm,
                span: None,
                top_level: None,
                nullary: false,
            });
        }
        t.push(sf);
        let mut m = Scope::new(Namespace::Macro);
        m.bind(Binding {
            name: "while".into(),
            kind: ScopeKind::Macro,
            span: None,
            top_level: None,
            nullary: false,
        });
        t.push(m);
        let mut b = Scope::new(Namespace::Builtin);
        for n in [
            "+", "-", "*", "<", "length", "first", "map", "equal?", "list",
        ] {
            b.bind(Binding {
                name: n.into(),
                kind: ScopeKind::Value,
                span: None,
                top_level: None,
                nullary: false,
            });
        }
        t.push(b);
        t
    }

    fn check(src: &str) -> Vec<Diagnostic> {
        let forms = parse_program_tree(src).unwrap_or_else(|e| panic!("{src:?}: {e}"));
        let t = table(&forms);
        check_names(&forms, &t, &|_| Namespace::File("t.b".into()), &|_| true).0
    }

    #[test]
    fn each_bare_reference_is_resolved_through_the_tiers_once() {
        let calls: String = (0..100).map(|i| format!("  g({i})\n")).collect();
        let src = format!("def g(x)\n  x + 1\nend\n\ndef main()\n{calls}end\n");
        let forms = parse_program_tree(&src).expect("parses");
        let t = table(&forms);
        let before = resolves();
        let resolved = resolve_program(&forms, &t, &|_| Namespace::File("t.b".into()));
        let asked = resolves() - before;
        assert!(resolved.respellings.is_empty());
        assert!((101..=110).contains(&asked), "resolved {asked} bare names");
    }

    #[test]
    fn a_head_kind_is_read_from_the_scopes_once_per_walk() {
        let calls: String = (0..100).map(|i| format!("  g({i})\n")).collect();
        let src = format!("def g(x)\n  x + 1\nend\n\ndef main()\n{calls}end\n");
        let forms = parse_program_tree(&src).expect("parses");
        let t = table(&forms);
        let before = head_kind_reads();
        let resolved = resolve_program(&forms, &t, &|_| Namespace::File("t.b".into()));
        let read = head_kind_reads() - before;
        assert!(resolved.respellings.is_empty());
        assert!(read <= 8, "read {read} head kinds");
    }

    #[test]
    fn a_names_shadows_and_bare_facts_are_read_once_per_walk() {
        let calls: String = (0..100).map(|i| format!("  g({i})\n")).collect();
        let src = format!("def g(x)\n  x + 1\nend\n\ndef main()\n{calls}end\n");
        let forms = parse_program_tree(&src).expect("parses");
        let t = table(&forms);
        let (tiers, nullaries) = tier_and_nullary_reads();
        let resolved = resolve_program(&forms, &t, &|_| Namespace::File("t.b".into()));
        let (tiers_after, nullaries_after) = tier_and_nullary_reads();
        assert!(resolved.respellings.is_empty());
        assert!(
            tiers_after - tiers <= 8,
            "listed tiers {} times",
            tiers_after - tiers
        );
        assert!(
            nullaries_after - nullaries <= 16,
            "asked nullary {} times",
            nullaries_after - nullaries
        );
    }

    #[test]
    fn a_files_use_closure_is_built_once_per_form() {
        let calls: String = (0..100).map(|i| format!("  h({i})\n")).collect();
        let src = format!("def h(x)\n  x + 1\nend\n\ndef main()\n{calls}end\n");
        let forms = parse_program_tree(&src).expect("parses");
        let ns = |i: usize| {
            if i == 0 {
                Namespace::Bidama("lib".into())
            } else {
                Namespace::File("t.b".into())
            }
        };
        let mut t = table(&[]);
        t.add_program(&forms, ns);
        let mut uses = FileImports::default();
        uses.add("lib", ["h".to_string()]);
        t.attach_files(vec![0, 1], BTreeMap::from([(1, uses)]));
        let before = use_closure_builds();
        let _ = resolve_program(&forms, &t, &ns);
        let built = use_closure_builds() - before;
        assert!((1..=2).contains(&built), "built {built} use closures");
    }

    #[test]
    fn a_flat_target_is_worked_out_once_per_name_per_walk() {
        let calls: String = (0..100).map(|i| format!("  g({i})\n")).collect();
        let src = format!("def g(x)\n  x + 1\nend\n\ndef main()\n{calls}end\n");
        let forms = parse_program_tree(&src).expect("parses");
        let t = table(&forms);
        let before = flat_target_reads();
        let resolved = resolve_program(&forms, &t, &|_| Namespace::File("t.b".into()));
        let read = flat_target_reads() - before;
        assert!(resolved.respellings.is_empty());
        assert!(read <= 8, "worked out {read} flat targets");
    }

    fn codes(src: &str) -> Vec<(Code, String)> {
        check(src)
            .into_iter()
            .map(|d| (d.code, d.message))
            .collect()
    }

    fn text(src: &str, span: Span) -> &str {
        &src[span.start..span.end]
    }

    /// A moved bidama's bridge is open from `since` to the next minor, and
    /// open when the root's version cannot be read.
    ///
    /// Red run (2026-11-05), the upper bound dropped: `0.3.0` read as open.
    #[test]
    fn a_package_bridge_is_open_until_the_next_minor() {
        assert!(bridge_open("0.2.0", Some("0.2.0")));
        assert!(bridge_open("0.2.0", Some("0.2.9")));
        assert!(!bridge_open("0.2.0", Some("0.3.0")));
        assert!(!bridge_open("0.2.0", Some("0.1.9")));
        assert!(bridge_open("0.2.0", None));
    }

    /// The motivating case: a typo in a function nothing calls.
    ///
    /// Red run (2026-09-29): `reference` made to return before reporting an
    /// unbound name: `assertion left == right failed: [] left: 0 right: 1`.
    #[test]
    fn a_typo_in_an_uncalled_function_is_unbound() {
        let src = "def f(xs)\n  lenght(xs)\nend\n";
        let ds = check(src);
        assert_eq!(ds.len(), 1, "{ds:?}");
        let d = &ds[0];
        assert_eq!(d.code, Code::B0001);
        assert_eq!(text(src, d.span), "lenght");
        assert_eq!(d.help.as_deref(), Some("did you mean `length` (builtin)?"));
        assert_eq!(d.fixes.len(), 1);
        assert_eq!(d.fixes[0].edits[0].replacement, "length");
        assert_eq!(d.fixes[0].applicability, Applicability::MaybeIncorrect);
    }

    #[test]
    fn optional_and_rest_parameters_bind_their_names_in_typed_and_plain_defs() {
        for src in [
            "def f(a, b?)\n  [a, b]\nend\n",
            "def f(a, b?, c?)\n  [a, b, c]\nend\n",
            "def f(a: Int, b?: Int) -> dyn\n  [a, b]\nend\n",
            "def f(a: Int, *r) -> dyn\n  [a, r]\nend\n",
            "def f(a, *r)\n  [a, r]\nend\n",
        ] {
            assert!(codes(src).is_empty(), "{src}: {:?}", codes(src));
        }
    }

    #[test]
    fn an_optional_parameter_is_unbound_outside_its_def() {
        let c = codes("def f(a, b?)\n  [a, b]\nend\nb\n");
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].0, Code::B0001);
    }

    #[test]
    fn parameters_locals_and_globals_resolve() {
        assert!(codes("def f(a)\n  b = a + 1\n  g(b)\nend\n\ndef g(x)\n  x\nend\n").is_empty());
    }

    /// A body can read a local defined later in it: a closure over the frame
    /// can at runtime, so rejecting it would be a false positive.
    #[test]
    fn a_define_is_hoisted_through_if_to_its_frame() {
        let src = "def f(c)\n  if c\n    y = 1\n  else\n    y = 2\n  end\n  y\nend\n";
        assert!(codes(src).is_empty(), "{:?}", codes(src));
    }

    #[test]
    fn a_lambda_parameter_does_not_escape() {
        let src = "def f(xs)\n  map(xs, fn(x) x + 1 end)\n  x\nend\n";
        let c = codes(src);
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].0, Code::B0001);
    }

    #[test]
    fn case_binds_its_subject_and_else_is_not_a_name() {
        let src = "def f(n)\n  case n\n  when 1\n    :one\n  else\n    :many\n  end\nend\n";
        assert!(codes(src).is_empty(), "{:?}", codes(src));
    }

    #[test]
    fn quoted_code_is_data_and_unquoted_code_is_code() {
        let src = "defmacro twice(e)\n  quote\n    unquote(e) + unquote(e) + nope\n  end\nend\n";
        assert!(
            codes(src).is_empty(),
            "`nope` is inside the template, not code: {:?}",
            codes(src)
        );
        let src = "defmacro twice(e)\n  quote\n    unquote(ee) + 1\n  end\nend\n";
        let c = codes(src);
        assert_eq!(c.len(), 2, "unbound `ee` and unused `e`: {c:?}");
    }

    /// A macro's arguments are syntax: never reported unbound, still counted
    /// as reads.
    #[test]
    fn a_macro_call_is_opaque_but_reads_its_locals() {
        let src = "def f(x)\n  while(x < 3, whatever)\nend\n";
        assert!(codes(src).is_empty(), "{:?}", codes(src));
    }

    #[test]
    fn an_unused_local_is_a_warning_with_a_machine_fix() {
        let src = "def f(x)\n  y = x + 1\n  x\nend\n";
        let ds = check(src);
        assert_eq!(ds.len(), 1, "{ds:?}");
        let d = &ds[0];
        assert_eq!(d.code, Code::B0002);
        assert_eq!(d.severity, crate::Severity::Warning);
        assert_eq!(text(src, d.span), "y");
        assert_eq!(d.fixes[0].applicability, Applicability::MachineApplicable);
        assert_eq!(d.fixes[0].edits[0].replacement, "_y");
    }

    #[test]
    fn an_underscore_name_is_deliberately_unused() {
        assert!(codes("def f(_x)\n  1\nend\n").is_empty());
    }

    #[test]
    fn the_rename_is_not_machine_applicable_when_the_new_name_is_taken() {
        let src = "def f(x, _x)\n  _x\nend\n";
        let ds = check(src);
        assert_eq!(ds.len(), 1, "{ds:?}");
        assert!(ds[0].fixes.is_empty(), "renaming `x` to `_x` would collide");
    }

    #[test]
    fn unused_warnings_are_only_for_the_forms_asked_about() {
        let forms = parse_program_tree("def f(x)\n  1\nend\n").expect("parse");
        let t = table(&forms);
        assert!(
            check_names(&forms, &t, &|_| Namespace::File("t.b".into()), &|_| false)
                .0
                .is_empty()
        );
    }

    /// Candidates carry their namespace and rank by distance, then order.
    #[test]
    fn candidates_are_ranked_and_carry_their_namespace() {
        let forms = parse_program_tree("def lenth(x)\n  x\nend\n").expect("parse");
        let t = table(&forms);
        let c = t.candidates("lenght", &["lengt"], 3);
        let names: Vec<(&str, String)> = c
            .iter()
            .map(|c| (c.name.as_str(), c.namespace.to_string()))
            .collect();
        assert_eq!(
            names,
            vec![
                // distance 1, and locals rank first among equals
                ("lengt", "local".to_string()),
                ("length", "builtin".to_string()),
                // distance 2: `lenght` -> `lenht` -> `lenth`
                ("lenth", "this file".to_string()),
            ]
        );
    }

    // ---- the tier list, one test per boundary --------------------------

    fn bound(ns: Namespace, names: &[&str]) -> Scope {
        let mut s = Scope::new(ns);
        for n in names {
            s.bind(Binding {
                name: (*n).into(),
                kind: ScopeKind::Value,
                span: None,
                top_level: None,
                nullary: false,
            });
        }
        s
    }

    fn tiered() -> NameTable {
        let mut t = NameTable::new();
        t.push(bound(Namespace::File("main.b".into()), &["dup", "mine"]));
        t.push(bound(
            Namespace::Bidama("a".into()),
            &["dup", "first", "twice"],
        ));
        t.push(bound(Namespace::Bidama("b".into()), &["twice"]));
        t.push(bound(Namespace::Builtin, &["first", "size"]));
        // main.b (form 0) lists `first` from a and `twice` from a and b.
        let mut main = FileImports::default();
        main.add("a", ["first".to_string(), "twice".to_string()]);
        main.add("b", ["twice".to_string()]);
        t.attach_files(vec![0], BTreeMap::from([(0, main)]));
        t
    }

    fn tier_of(t: &NameTable, name: &str, own: &Namespace) -> Option<(Tier, String)> {
        match t.resolve_from(name, own, 0) {
            Resolution::Found { tier, scope, .. } => Some((tier, scope.namespace.to_string())),
            _ => None,
        }
    }

    /// The order is data, and this is it. Moving a tier is a deliberate edit
    /// here, not a side effect somewhere in the walker.
    ///
    /// Red run (2026-09-29): `Own` and `Imported` swapped in
    /// `RESOLUTION_ORDER` — this test, `own_beats_imported` (`left: Some((Imported,
    /// "bidama `a`"))`) and `two_namespaces_in_one_tier_are_ambiguous` go red.
    #[test]
    fn the_resolution_order_is_local_own_imported_builtin() {
        assert_eq!(
            RESOLUTION_ORDER,
            [Tier::Local, Tier::Own, Tier::Imported, Tier::Builtin]
        );
    }

    #[test]
    fn a_local_beats_every_definition() {
        let forms = parse_program_tree("def f(first)\n  first\nend\n").expect("parse");
        let mut t = tiered();
        t.add_program(&forms, |_| Namespace::File("main.b".into()));
        let (ds, _) = check_names(&forms, &t, &|_| Namespace::File("main.b".into()), &|_| true);
        assert!(
            ds.is_empty(),
            "the parameter is read, so it is not unused: {ds:?}"
        );
    }

    #[test]
    fn own_beats_imported() {
        let t = tiered();
        let main = Namespace::File("main.b".into());
        let a = Namespace::Bidama("a".into());
        assert_eq!(
            tier_of(&t, "dup", &main),
            Some((Tier::Own, "this file".into()))
        );
        assert_eq!(
            tier_of(&t, "dup", &a),
            Some((Tier::Own, "bidama `a`".into()))
        );
    }

    #[test]
    fn imported_beats_builtin() {
        let t = tiered();
        let main = Namespace::File("main.b".into());
        assert_eq!(
            tier_of(&t, "first", &main),
            Some((Tier::Imported, "bidama `a`".into()))
        );
        assert_eq!(
            tier_of(&t, "size", &main),
            Some((Tier::Builtin, "builtin".into()))
        );
    }

    /// Two namespaces in the first tier holding the name is an ambiguity —
    /// but not when one of them is the referencing form's own.
    #[test]
    fn two_namespaces_in_one_tier_are_ambiguous() {
        let t = tiered();
        let main = Namespace::File("main.b".into());
        match t.resolve_from("twice", &main, 0) {
            Resolution::Ambiguous { tier, namespaces } => {
                assert_eq!(tier, Tier::Imported);
                assert_eq!(namespaces.len(), 2);
            }
            other => panic!("{other:?}"),
        }
        // From bidama `a`, its own `twice` is Own, and nothing is ambiguous.
        assert_eq!(
            tier_of(&t, "twice", &Namespace::Bidama("a".into())),
            Some((Tier::Own, "bidama `a`".into()))
        );
    }

    #[test]
    fn unbound_is_no_tier_at_all() {
        let t = tiered();
        assert!(matches!(
            t.resolve_from("nowhere", &Namespace::File("main.b".into()), 0),
            Resolution::Unbound
        ));
    }

    #[test]
    fn head_kind_follows_the_evaluators_order() {
        let mut t = NameTable::new();
        let mut v = Scope::new(Namespace::File("f".into()));
        v.bind(Binding {
            name: "while".into(),
            kind: ScopeKind::Value,
            span: None,
            top_level: None,
            nullary: false,
        });
        t.push(v);
        let mut m = Scope::new(Namespace::Macro);
        m.bind(Binding {
            name: "while".into(),
            kind: ScopeKind::Macro,
            span: None,
            top_level: None,
            nullary: false,
        });
        t.push(m);
        assert_eq!(
            t.head_kind("while"),
            Some(ScopeKind::Macro),
            "a macro beats a binding"
        );
    }
}
