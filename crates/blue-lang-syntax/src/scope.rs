//! The binder grammar: which forms open a scope, which names they bind, and
//! which symbols are references. **One walker, and every pass that needs
//! scopes drives it** — the check stage's name table
//! (`blue_lang_check::names`) and the capability frame's reach walk
//! (`blue_lang_waku::check_reach_program`). Two hand-written walkers used to
//! answer this question, and they disagreed: waku bound a `define` only at the
//! level of a `begin`, so a name assigned inside an `if` branch and read after
//! it was reported as an escape, and it knew no `let*`, `letrec` or `catch`.
//!
//! The walker knows the SHAPES of tatara-lisp's binding forms, as blue lowers
//! them: `lambda` and a function `define` introduce parameters; `let`, `let*`
//! and `letrec` their bindings (a named `let` its name); `try`'s `catch` clause
//! its variable; a `define` inside a body binds in that body's frame,
//! including through `if`, `cond` and `begin`, which open no frame of their
//! own. `quote` is data; inside a quasiquote only the `unquote`d parts are
//! code, and the rest is handed to [`Scopes::template_symbol`].
//!
//! What a pass DOES with a binding or a reference is the [`Scopes`]
//! implementation's business — the checker tracks reads for its unused
//! warning, the reach walk tests each free name against a frame — and which
//! head is a special form or a macro is the implementation's oracle
//! ([`Scopes::head_kind`]), since only the pass knows which interpreter it
//! answers to.

use tatara_lisp::{Atom, Span, Spanned, SpannedForm};

/// Which of the evaluator's three arbiters claims a name in head position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadKind {
    SpecialForm,
    Macro,
    Value,
}

/// What introduced a local binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinderKind {
    Parameter,
    /// `x = e` inside a body.
    Assignment,
    /// `def f(…)` inside a body, or a named `let`.
    Function,
    Let,
    Catch,
}

/// One import of a `use` form, as the file that wrote it declared it.
///
/// `use("moji")` makes `moji::split` reachable; `use("retsu", [:first,
/// :size])` also makes `first` and `size` reachable bare. The form stays in
/// the program (after the package's spliced forms) so the check stage can
/// point at it, and evaluates to nothing (`blue_lang_runtime::uses::ResolvedProgram::sexps`).
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    /// The level's path, one spelling whatever the form wrote: `thing/sub`.
    pub package: String,
    /// The names listed for bare use, each with its `:name` span. Empty for
    /// `use("moji")`.
    pub names: Vec<(String, Span)>,
    /// Whether a list was written at all: `use("x", [])` lists nothing.
    pub listed: bool,
    /// The second name a `use({s: "thing/sub"})` gives the level.
    pub alias: Option<String>,
    /// Whether the form is the one import of a string path, so a fix may
    /// render it back. Every other spelling is kept as the author wrote it.
    pub plain: bool,
    /// The whole `use(...)` form.
    pub span: Span,
    /// The span of the path as written.
    pub package_span: Span,
}

/// Is this form a `use` declaration? If so, its first import: enough for a
/// caller asking whether it declares anything. [`use_targets`] is every one.
#[must_use]
pub fn use_target(form: &Spanned) -> Option<Import> {
    use_targets(form).and_then(|mut all| (!all.is_empty()).then(|| all.remove(0)))
}

/// Is this form a `use` call of any kind, a declaration or a computed one?
/// `use(*xs)` lowers to `(apply use xs)`, and it is a `use` all the same.
#[must_use]
pub fn is_use_call(form: &Spanned) -> bool {
    use_args(form).is_some()
}

fn use_args(form: &Spanned) -> Option<(&[Spanned], Span)> {
    let items = form.as_list()?;
    match items {
        [head, rest @ ..] if head.as_symbol() == Some("use") => Some((rest, head.span)),
        [apply, head, rest @ ..]
            if apply.as_symbol() == Some("apply") && head.as_symbol() == Some("use") =>
        {
            Some((rest, head.span))
        }
        _ => None,
    }
}

/// The imports of a `use` form, or `None` when it declares nothing a reader
/// can know without running it: a computed path, a mixed list, a third
/// argument. The check stage refuses those (B0073), by name.
///
/// One path has one meaning, and these spell it: `"thing/sub"`,
/// `"thing::sub"`, `%i[thing sub]`, `[:thing, :sub]`, `%w[thing sub]`,
/// `*%i[thing sub]`, `**%i[thing sub]`. After the path:
///
/// - `[:a, :b]`: names listed for bare use;
/// - `%w[sub other/deep]`: several children, each its own import;
/// - `{sub: [:a], other: []}`: several children, with their lists.
///
/// `use({s: "thing/sub"})` gives each level a second name.
///
/// `use "kazu"` without parentheses parses as two unrelated top-level atoms
/// (blue has no paren-less call syntax), which would silently do nothing —
/// so it is not treated as an import, and the bare symbol `use` then fails
/// as an unbound name rather than being quietly ignored.
#[must_use]
pub fn use_targets(form: &Spanned) -> Option<Vec<Import>> {
    let (args, _) = use_args(form)?;
    let one = |package: String, names, listed, plain, at: Span| Import {
        package,
        names,
        listed,
        alias: None,
        plain,
        span: form.span,
        package_span: at,
    };
    match args {
        [only] if map_entries(only).is_some() => {
            let entries = map_entries(only)?;
            if entries.is_empty() {
                return None;
            }
            entries
                .iter()
                .map(|(key, value)| {
                    let (path, _) = path_of(value)?;
                    let mut i = one(path, Vec::new(), false, false, value.span);
                    i.alias = Some(word_of(key)?);
                    Some(i)
                })
                .collect()
        }
        [path] => {
            let (package, plain) = path_of(path)?;
            Some(vec![one(package, Vec::new(), false, plain, path.span)])
        }
        [path, second] => {
            let (package, plain) = path_of(path)?;
            if let Some(entries) = map_entries(second) {
                if entries.is_empty() {
                    return None;
                }
                return entries
                    .iter()
                    .map(|(key, value)| {
                        let child = word_of(key)?;
                        let names = keywords_of(value)?;
                        let listed = !names.is_empty();
                        Some(one(
                            format!("{package}{QUALIFIER}{child}"),
                            names,
                            listed,
                            false,
                            key.span,
                        ))
                    })
                    .collect();
            }
            let items = list_items(second)?;
            if !items.is_empty() && items.iter().all(|i| str_of(i).is_some()) {
                return items
                    .iter()
                    .map(|i| {
                        let child = str_of(i)?;
                        Some(one(
                            format!("{package}{QUALIFIER}{child}"),
                            Vec::new(),
                            false,
                            false,
                            i.span,
                        ))
                    })
                    .collect();
            }
            let names = keywords_of(second)?;
            Some(vec![one(package, names, true, plain, path.span)])
        }
        _ => None,
    }
}

/// Is this `use` written the one way: `use("a/b")` or `use("a/b", [:x])`, a
/// slash path as a string literal, one level, no second name, no spread?
#[must_use]
pub fn is_canonical_use(form: &Spanned) -> bool {
    let direct = form
        .as_list()
        .and_then(|items| items.first())
        .is_some_and(|head| head.as_symbol() == Some("use"));
    direct
        && use_targets(form).is_some_and(|imports| {
            imports.len() == 1 && imports.iter().all(|i| i.plain && i.alias.is_none())
        })
}

fn str_of(form: &Spanned) -> Option<String> {
    match &form.form {
        SpannedForm::Atom(Atom::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

fn word_of(form: &Spanned) -> Option<String> {
    match &form.form {
        SpannedForm::Atom(Atom::Keyword(k) | Atom::Str(k)) => Some(k.clone()),
        _ => None,
    }
}

fn keywords_of(form: &Spanned) -> Option<Vec<(String, Span)>> {
    list_items(form)?
        .iter()
        .map(|p| match &p.form {
            SpannedForm::Atom(Atom::Keyword(k)) => Some((k.clone(), p.span)),
            _ => None,
        })
        .collect()
}

fn map_entries(form: &Spanned) -> Option<Vec<(&Spanned, &Spanned)>> {
    let items = form.as_list()?;
    if items.first()?.as_symbol() != Some(crate::parse::LOWERED_MAP) {
        return None;
    }
    let rest = &items[1..];
    (rest.len() % 2 == 0).then(|| rest.chunks(2).map(|c| (&c[0], &c[1])).collect())
}

/// `(blue-kwargs (blue-splice x))`, what `**x` reads as in an argument.
fn destructured(form: &Spanned) -> &Spanned {
    let inner = form.as_list().and_then(|items| match items {
        [k, x] if k.as_symbol() == Some("blue-kwargs") => x.as_list(),
        _ => None,
    });
    match inner {
        Some([s, x]) if s.as_symbol() == Some("blue-splice") => x,
        _ => form,
    }
}

/// A path, and whether it is the plain string a fix may render back.
fn path_of(form: &Spanned) -> Option<(String, bool)> {
    let form = destructured(form);
    if let Some(s) = str_of(form) {
        let path = s.replace("::", QUALIFIER_STR);
        let plain = path == s;
        return (!path.is_empty()).then_some((path, plain));
    }
    let segments: Vec<String> = list_items(form)?
        .iter()
        .map(word_of)
        .collect::<Option<Vec<_>>>()?;
    (!segments.is_empty()).then(|| (segments.join(QUALIFIER_STR), false))
}

const QUALIFIER_STR: &str = "/";
const QUALIFIER: char = crate::parse::QUALIFIER;

/// The head of the declaration that makes a file its own level:
/// `namespace()` as the first code of `caixa/extra.b` keeps it out of `caixa`
/// and makes it `caixa::extra`. It takes no name, so it cannot disagree with
/// the path.
pub const LEVEL_MARKER: &str = "namespace";

/// Is this form the `namespace()` declaration?
#[must_use]
pub fn is_level_marker(form: &Spanned) -> bool {
    matches!(form.as_list(), Some([head]) if head.as_symbol() == Some(LEVEL_MARKER))
}

pub const BLUESHIFT: &str = "blueshift";

pub const STRICT: &str = "strict";

#[must_use]
pub fn is_strict_marker(form: &Spanned) -> bool {
    matches!(
        form.as_list(),
        Some([head, position])
            if head.as_symbol() == Some(BLUESHIFT)
                && matches!(&position.form, SpannedForm::Atom(Atom::Keyword(k)) if &**k == STRICT)
    )
}

#[must_use]
pub fn is_file_declaration(form: &Spanned) -> bool {
    use_target(form).is_some()
        || legacy_target(form).is_some()
        || is_level_marker(form)
        || is_strict_marker(form)
}

/// The head of the rename-ledger declaration: `legacy_names("0.1.1", "lc")`.
pub const LEGACY_NAMES: &str = "legacy_names";

/// A bidama's rename ledger, declared at its top level. Two forms:
///
/// - `legacy_names(since, prefix)`: the bidama's definitions were once all
///   named `prefix_x`. From version `since`, every definition `x` is also
///   reachable as `prefix_x` — a BRIDGE for callers still on the old
///   spelling, open while the bidama's version is at least `since` and below
///   the next minor — and a definition that must keep its prefix (the
///   stripped name is a reserved word or a builtin the bidama uses bare) is
///   also reachable by its stripped name, for good.
/// - `legacy_names(since, [["old", "home::new"], …])`: definitions the
///   bidama MOVED to another bidama. `old` stays a bridge to `home::new`
///   over the same window, so a twin is moved, not copied.
/// - `legacy_names(since, [:first, …])`: definitions that share a builtin's
///   name and were reached bare under the flat runtime. Over the same window
///   an importer's bare call of one is B0012; outside it, and for every
///   definition not listed, the importer's bare name is the builtin.
///
/// Like `use`, it is consumed by the resolver and evaluates to nothing; an
/// expired ledger stays in the source, and powers the fix for a late caller.
#[derive(Clone, Debug, PartialEq)]
pub struct Legacy {
    pub since: String,
    pub kind: LegacyKind,
    pub span: Span,
}

/// What a `legacy_names` declaration records.
#[derive(Clone, Debug, PartialEq)]
pub enum LegacyKind {
    /// The prefix every definition once carried.
    Prefix(String),
    /// Definitions moved out of the bidama, in source order.
    Moved(Vec<Moved>),
    Flat(Vec<(String, Span)>),
}

/// One moved definition: `old` in the declaring bidama is `home::new` now.
/// `home` is empty when the target was not written `home::new`.
///
/// A third string retires a word whose replacement takes more arguments:
/// `["refuse", "kyohi::enforce", "[(fs) -> fs], {kind: :first}"]` says
/// `refuse(x)` is written `kyohi::enforce(x, [(fs) -> fs], {kind: :first})`.
/// A retired word never resolves; its callers' fix is read from this row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub old: String,
    pub home: String,
    pub new: String,
    pub append: Option<String>,
}

/// Is this form a `legacy_names` declaration? A version string, then a
/// prefix string, a list of `[old, "home::new"]` string pairs (or
/// `[old, "home::new", "args"]` retirements), or a list of flat-era
/// `:name` keywords, or it is not
/// one (and `legacy_names` is then an unbound call).
#[must_use]
pub fn legacy_target(form: &Spanned) -> Option<Legacy> {
    let items = form.as_list()?;
    let [head, since, what] = items else {
        return None;
    };
    if head.as_symbol() != Some(LEGACY_NAMES) {
        return None;
    }
    let SpannedForm::Atom(Atom::Str(since)) = &since.form else {
        return None;
    };
    let str_of = |s: &Spanned| match &s.form {
        SpannedForm::Atom(Atom::Str(x)) => Some(x.clone()),
        _ => None,
    };
    let keyword_of = |s: &Spanned| match &s.form {
        SpannedForm::Atom(Atom::Keyword(k)) => Some((k.clone(), s.span)),
        _ => None,
    };
    let kind = if let Some(prefix) = str_of(what) {
        LegacyKind::Prefix(prefix)
    } else if let Some(flat) = list_items(what)
        .filter(|items| !items.is_empty())
        .and_then(|items| items.iter().map(keyword_of).collect::<Option<Vec<_>>>())
    {
        LegacyKind::Flat(flat)
    } else {
        let moves = list_items(what)?
            .iter()
            .map(|pair| {
                let (old, target, append) = match list_items(pair)? {
                    [old, target] => (old, target, None),
                    [old, target, append] => (old, target, Some(str_of(append)?)),
                    _ => return None,
                };
                let (old, target) = (str_of(old)?, str_of(target)?);
                let (home, new) = target
                    .rsplit_once("::")
                    .map_or((String::new(), target.clone()), |(h, n)| {
                        (h.replace("::", "/"), n.to_string())
                    });
                Some(Moved {
                    old,
                    home,
                    new,
                    append,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        LegacyKind::Moved(moves)
    };
    Some(Legacy {
        since: since.clone(),
        kind,
        span: form.span,
    })
}

/// The elements of a list literal `[a, b]`, which parses to `(list a b)`.
fn list_items(form: &Spanned) -> Option<&[Spanned]> {
    let items = form.as_list()?;
    (items.first()?.as_symbol() == Some("list")).then(|| &items[1..])
}

/// The special forms whose SHAPE the walker knows — the heads a pass without
/// an interpreter to ask (the reach walk) answers [`HeadKind::SpecialForm`]
/// for, so their binders bind. Every other special form is walked as an
/// ordinary application, which is what it is for scoping purposes.
pub const SHAPED_FORMS: &[&str] = &[
    "lambda",
    "let",
    "let*",
    "letrec",
    "try",
    "cond",
    "quote",
    "quasiquote",
    "provide",
    "require",
];

/// A pass over the binder grammar. The walker calls these in source order.
pub trait Scopes {
    /// Which arbiter claims `name` as a head, if any. `None` walks the call
    /// as an ordinary application.
    fn head_kind(&self, name: &str) -> Option<HeadKind>;
    /// A frame opens: a function body, a `let`, a `catch`, a test body.
    fn open(&mut self);
    /// `name` is bound in the innermost open frame.
    fn bind(&mut self, name: &str, span: Span, kind: BinderKind);
    /// The innermost frame closes.
    fn close(&mut self);
    /// A symbol in code position. `opaque`: inside a macro call's arguments,
    /// which are syntax the macro may never evaluate.
    fn reference(&mut self, node: &Spanned, name: &str, opaque: bool);
    fn call(&mut self, node: &Spanned, _whole: &Spanned, name: &str, opaque: bool) {
        self.reference(node, name, opaque);
    }
    fn place(&mut self, node: &Spanned, name: &str, opaque: bool) {
        self.reference(node, name, opaque);
    }
    /// The definition a test's declaration targets: resolved as a place,
    /// named and never called.
    fn target(&mut self, node: &Spanned, name: &str, opaque: bool) {
        self.place(node, name, opaque);
    }
    /// The head of a special form or a macro call — not a reference to a
    /// binding, but still a name the program writes.
    fn head(&mut self, _node: &Spanned, _name: &str, _kind: HeadKind) {}
    /// A whole special form or macro call, after its head.
    fn form(&mut self, _whole: &Spanned, _name: &str) {}
    /// A call whose head is not a name: the function it calls is the value
    /// of an expression.
    fn value_head(&mut self, _whole: &Spanned) {}
    /// A symbol inside a quasiquoted template, outside any `unquote`: data at
    /// expansion, code once the expansion runs.
    fn template_symbol(&mut self, _node: &Spanned, _name: &str) {}
}

/// Walk a whole program. Top-level definitions are the pass's to know (they
/// are globals, see [`definitions_of`]); the walker opens frames only below
/// them.
pub fn walk_program(forms: &[Spanned], pass: &mut dyn Scopes) {
    for form in forms {
        walk_top(form, pass);
    }
}

/// Walk one top-level form.
pub fn walk_top(form: &Spanned, pass: &mut dyn Scopes) {
    Walker { pass, depth: 0 }.walk(form, false);
}

/// The names `form` defines into the frame it is evaluated in, with the
/// span of each name and whether it is a value or a macro.
///
/// A `define` binds in the environment it is EVALUATED in, and every part of
/// a form is evaluated in the enclosing environment except the parts of a
/// frame-opening form (`lambda`, a function `define`, `let`, a `catch`
/// clause, a test body) and quoted data. So this descends into every
/// sub-form but those: `x = if c … else y = 1 … end` binds `y` in the
/// function's frame, which is where a later `fn(s) … y … end` reads it.
#[must_use]
pub fn definitions_of(form: &Spanned) -> Vec<(String, Span, HeadKind)> {
    let mut out = Vec::new();
    definition_nodes(form, &mut |node, kind| {
        if let Some(n) = node.as_symbol() {
            out.push((n.to_string(), node.span, kind));
        }
    });
    out
}

/// [`definitions_of`], handing over the NAME NODE of each definition, so a
/// pass that rewrites definitions can find the symbol it renames.
pub fn definition_nodes<'a>(form: &'a Spanned, out: &mut dyn FnMut(&'a Spanned, HeadKind)) {
    let Some(items) = form.as_list() else { return };
    for b in bindings_of(form) {
        let kind = if b.kind == DefinitionKind::Macro {
            HeadKind::Macro
        } else {
            HeadKind::Value
        };
        out(b.node, kind);
    }
    let head = items.first().and_then(Spanned::as_symbol);
    match head {
        Some("defmacro" | crate::record::LOWERED_RECORD | crate::union::LOWERED_UNION) => {}
        Some("define" | "define-typed") => {
            // `(define x e)`: `e` is evaluated right here, so its defines are
            // this frame's too. A function define opens a frame; stop.
            if items.get(1).is_some_and(|t| t.as_symbol().is_some()) {
                for item in &items[2..] {
                    definition_nodes(item, out);
                }
            }
        }
        Some("lambda" | "let" | "let*" | "letrec" | "deftest" | "quote" | "quasiquote") => {}
        Some("try") => {
            // The body shares the frame; a `catch` clause opens its own.
            for item in &items[1..] {
                let is_clause = item
                    .as_list()
                    .and_then(|c| c.first())
                    .and_then(Spanned::as_symbol)
                    .is_some_and(|h| h == "catch" || h == "finally");
                if !is_clause {
                    definition_nodes(item, out);
                }
            }
        }
        _ => {
            for item in items {
                definition_nodes(item, out);
            }
        }
    }
}

macro_rules! definition_kinds {
    ($($kind:ident => $word:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum DefinitionKind {
            $($kind),+
        }

        impl DefinitionKind {
            pub const ALL: [DefinitionKind; [$($word),+].len()] = [$(DefinitionKind::$kind),+];

            #[must_use]
            pub fn word(self) -> &'static str {
                match self {
                    $(DefinitionKind::$kind => $word),+
                }
            }
        }
    };
}

definition_kinds! {
    Function => "function",
    Macro => "macro",
    Value => "value",
    Record => "record",
    Union => "union",
}

impl DefinitionKind {
    #[must_use]
    pub fn of_word(word: &str) -> Option<DefinitionKind> {
        DefinitionKind::ALL.into_iter().find(|k| k.word() == word)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Declared {
    Def,
    Typed,
    Binding,
    Macro,
    Record,
    Union,
}

impl Declared {
    #[must_use]
    pub fn rebindable(self) -> bool {
        self == Declared::Binding
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Name,
    Predicate,
}

#[derive(Clone, Copy, Debug)]
pub struct Binding<'a> {
    pub node: &'a Spanned,
    pub role: Role,
    pub kind: DefinitionKind,
}

impl<'a> Binding<'a> {
    #[must_use]
    pub fn name(&self) -> &'a str {
        self.node.as_symbol().unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
pub struct Definition<'a> {
    pub form: &'a Spanned,
    pub name: &'a Spanned,
    pub kind: DefinitionKind,
    pub declared: Declared,
    pub binds: Vec<Binding<'a>>,
}

impl<'a> Definition<'a> {
    #[must_use]
    pub fn name(&self) -> &'a str {
        self.name.as_symbol().unwrap_or_default()
    }

    #[must_use]
    pub fn key(&self) -> &'a str {
        self.binds
            .first()
            .map_or_else(|| self.name(), Binding::name)
    }

    fn of(
        form: &'a Spanned,
        name: &'a Spanned,
        kind: DefinitionKind,
        declared: Declared,
        binds: &[(&'a Spanned, Role)],
    ) -> Definition<'a> {
        Definition {
            form,
            name,
            kind,
            declared,
            binds: binds
                .iter()
                .map(|&(node, role)| Binding { node, role, kind })
                .collect(),
        }
    }
}

#[must_use]
pub fn definitions_in(form: &Spanned) -> Vec<Definition<'_>> {
    let Some(items) = form.as_list() else {
        return Vec::new();
    };
    match items.first().and_then(Spanned::as_symbol) {
        Some(head @ ("define" | "define-typed")) => {
            let Some(name) = defined_name_node(items) else {
                return Vec::new();
            };
            let declared = match (items[1].as_symbol().is_some(), head) {
                (true, _) => Declared::Binding,
                (false, "define-typed") => Declared::Typed,
                (false, _) => Declared::Def,
            };
            let lambda = items
                .get(2)
                .and_then(Spanned::as_list)
                .and_then(|v| v.first())
                .and_then(Spanned::as_symbol)
                == Some("lambda");
            let kind = if declared == Declared::Binding && !lambda {
                DefinitionKind::Value
            } else {
                DefinitionKind::Function
            };
            vec![Definition::of(
                form,
                name,
                kind,
                declared,
                &[(name, Role::Name)],
            )]
        }
        Some("defmacro") => items
            .get(1)
            .filter(|n| n.as_symbol().is_some())
            .map(|name| {
                Definition::of(
                    form,
                    name,
                    DefinitionKind::Macro,
                    Declared::Macro,
                    &[(name, Role::Name)],
                )
            })
            .into_iter()
            .collect(),
        Some(crate::record::LOWERED_RECORD) => record_definition(form).into_iter().collect(),
        Some(crate::union::LOWERED_UNION) => {
            let whole = crate::union::union_parts(form).map(|u| (u.name, u.predicate));
            let declared = crate::union::declared(form).map(|u| (u.name, u.predicate));
            let Some((name, predicate)) = declared.or(whole) else {
                return Vec::new();
            };
            let mut out = vec![Definition::of(
                form,
                name,
                DefinitionKind::Union,
                Declared::Union,
                &[(predicate, Role::Predicate)],
            )];
            if whole.is_some() {
                out.extend(items[3..].iter().filter_map(record_definition));
            }
            out
        }
        _ => Vec::new(),
    }
}

fn record_definition(form: &Spanned) -> Option<Definition<'_>> {
    let r = crate::record::record_parts(form)?;
    Some(Definition::of(
        form,
        r.name,
        DefinitionKind::Record,
        Declared::Record,
        &[(r.name, Role::Name), (r.predicate, Role::Predicate)],
    ))
}

#[must_use]
pub fn definition(form: &Spanned) -> Option<Definition<'_>> {
    definitions_in(form).into_iter().next()
}

#[must_use]
pub fn bindings_of(form: &Spanned) -> Vec<Binding<'_>> {
    definitions_in(form)
        .into_iter()
        .flat_map(|d| d.binds)
        .collect()
}

#[must_use]
pub fn nullary_definition(form: &Spanned) -> Option<&str> {
    let items = form.as_list()?;
    let head = items.first()?.as_symbol()?;
    if head != "define" && head != "define-typed" {
        return None;
    }
    match items.get(1)?.as_list()? {
        [name] => name.as_symbol(),
        _ => None,
    }
}

/// The name node a `define`/`define-typed` form binds.
#[must_use]
pub fn defined_name_node(items: &[Spanned]) -> Option<&Spanned> {
    let head = items.first()?.as_symbol()?;
    if head != "define" && head != "define-typed" {
        return None;
    }
    let target = items.get(1)?;
    if target.as_symbol().is_some() {
        return Some(target);
    }
    let name = target.as_list()?.first()?;
    name.as_symbol().map(|_| name)
}

/// A lambda parameter list: symbols, skipping `&rest`/`&optional`/`.`
/// markers; a bare symbol is a variadic parameter.
#[must_use]
pub fn params_of(list: &Spanned) -> Vec<(String, Span)> {
    if let Some(n) = list.as_symbol() {
        return vec![(n.to_string(), list.span)];
    }
    list.as_list()
        .map(|ps| ps.iter().filter_map(param).collect())
        .unwrap_or_default()
}

fn param(p: &Spanned) -> Option<(String, Span)> {
    let n = p.as_symbol()?;
    if n.starts_with('&') || n == "." {
        return None;
    }
    Some((n.to_string(), p.span))
}

struct Walker<'p> {
    pass: &'p mut dyn Scopes,
    /// Open frames. Zero at the top level of a form.
    depth: usize,
}

impl Walker<'_> {
    fn open(&mut self) {
        self.depth += 1;
        self.pass.open();
    }

    fn close(&mut self) {
        self.depth -= 1;
        self.pass.close();
    }

    /// Bind, in the current frame, every `define` a body reaches without
    /// crossing a frame boundary — so a body can read a local defined later in
    /// it, as a closure over the frame can at runtime.
    fn hoist(&mut self, body: &[Spanned]) {
        for f in body {
            let function = f.as_list().is_some_and(|items| {
                items.first().and_then(Spanned::as_symbol) == Some("define")
                    && items.get(1).is_some_and(|t| t.as_list().is_some())
            });
            let pass = &mut *self.pass;
            definition_nodes(f, &mut |node, kind| {
                let Some(name) = node.as_symbol() else { return };
                let bk = match kind {
                    HeadKind::Value if !function => BinderKind::Assignment,
                    _ => BinderKind::Function,
                };
                pass.bind(name, node.span, bk);
            });
        }
    }

    /// Walk a body: a new frame, its parameters bound, its defines hoisted,
    /// each form walked.
    fn body(&mut self, params: &[(String, Span)], forms: &[Spanned], opaque: bool) {
        self.open();
        for (p, s) in params {
            self.pass.bind(p, *s, BinderKind::Parameter);
        }
        self.hoist(forms);
        for f in forms {
            self.walk(f, opaque);
        }
        self.close();
    }

    fn walk(&mut self, form: &Spanned, opaque: bool) {
        match &form.form {
            SpannedForm::Atom(Atom::Symbol(n)) => self.pass.reference(form, n, opaque),
            SpannedForm::Quote(_) => {}
            SpannedForm::Quasiquote(inner) => self.walk_template(inner, opaque),
            SpannedForm::Unquote(inner) | SpannedForm::UnquoteSplice(inner) => {
                self.walk(inner, opaque);
            }
            SpannedForm::List(items) if !items.is_empty() => self.walk_list(form, items, opaque),
            _ => {}
        }
    }

    /// Inside a quasiquote only the unquoted parts are code.
    fn walk_template(&mut self, form: &Spanned, opaque: bool) {
        match &form.form {
            SpannedForm::Atom(Atom::Symbol(n)) => self.pass.template_symbol(form, n),
            SpannedForm::Unquote(inner) | SpannedForm::UnquoteSplice(inner) => {
                self.walk(inner, opaque);
            }
            SpannedForm::List(items) => {
                for i in items {
                    self.walk_template(i, opaque);
                }
            }
            SpannedForm::Quasiquote(inner) => self.walk_template(inner, opaque),
            _ => {}
        }
    }

    /// A test's declaration is not code: its head is the harness's, its
    /// controls are data, and its target is a reference resolved as a place,
    /// so a zero-parameter definition it names is named, never called.
    fn walk_test_meta(&mut self, meta: &Spanned, opaque: bool) {
        if let Some(head) = meta.as_list().and_then(|items| items.first()) {
            self.pass
                .head(head, crate::parse::LOWERED_TEST_META, HeadKind::SpecialForm);
        }
        let target = crate::test_form::test_meta(meta).and_then(|m| m.target);
        if let Some(t) = target {
            if let Some(name) = t.as_symbol() {
                self.pass.target(t, name, opaque);
            }
        }
    }

    fn walk_all(&mut self, items: &[Spanned], opaque: bool) {
        for i in items {
            self.walk(i, opaque);
        }
    }

    fn walk_list(&mut self, form: &Spanned, items: &[Spanned], opaque: bool) {
        let Some(head) = items[0].as_symbol() else {
            self.pass.value_head(form);
            self.walk_all(items, opaque);
            return;
        };
        // `deftest` is the test harness's declaration, not a special form: a
        // body, run in a frame of its own.
        if head == "deftest" && self.depth == 0 {
            match crate::test_form::test_parts(form) {
                Some(parts) => {
                    if let Some(meta) = parts.meta {
                        self.walk_test_meta(meta, opaque);
                    }
                    self.body(&[], std::slice::from_ref(parts.body), opaque);
                }
                None => {
                    if let Some(body) = items.get(2) {
                        self.body(&[], std::slice::from_ref(body), opaque);
                    }
                }
            }
            return;
        }
        // `use("x", [:a])` at the top level is a declaration the resolver
        // consumed, not a call: nothing in it is a reference.
        if self.depth == 0
            && (use_targets(form).is_some()
                || head == LEGACY_NAMES
                || is_level_marker(form)
                || is_strict_marker(form))
        {
            self.pass.head(&items[0], head, HeadKind::SpecialForm);
            return;
        }
        if head == crate::record::LOWERED_RECORD {
            if let Some(r) = crate::record::record_parts(form) {
                for ty in r.fields.iter().filter_map(|f| f.ty) {
                    crate::record::type_references(ty, &mut |t| {
                        self.pass.place(t, t.as_symbol().unwrap_or("_"), opaque);
                    });
                }
            }
            return;
        }
        if head == crate::union::LOWERED_UNION {
            if let Some(u) = crate::union::declared(form) {
                for arm in u.arms {
                    self.pass.place(arm, arm.as_symbol().unwrap_or("_"), opaque);
                }
            }
            return;
        }
        // `define-typed` is erased before evaluation; its shape is `define`'s
        // with each parameter written `(name Type)`.
        if head == "define" || head == "define-typed" {
            self.pass.head(&items[0], head, HeadKind::SpecialForm);
            self.walk_define(head, items, opaque);
            return;
        }
        // `defmacro` is registered by the expander before evaluation, not
        // dispatched as a special form, so no arbiter claims it as a head.
        // `(defmacro name (params) body…)`.
        if head == "defmacro" && self.depth == 0 {
            self.pass.head(&items[0], head, HeadKind::SpecialForm);
            let params = items.get(2).map(params_of).unwrap_or_default();
            self.body(&params, items.get(3..).unwrap_or(&[]), opaque);
            return;
        }
        match self.pass.head_kind(head) {
            Some(HeadKind::SpecialForm) => {
                self.pass.head(&items[0], head, HeadKind::SpecialForm);
                self.pass.form(form, head);
                self.walk_special(head, items, opaque);
            }
            Some(HeadKind::Macro) => {
                // Opaque: a macro's arguments are syntax.
                self.pass.head(&items[0], head, HeadKind::Macro);
                self.pass.form(form, head);
                for i in &items[1..] {
                    self.walk(i, true);
                }
            }
            Some(HeadKind::Value) | None => {
                self.pass.call(&items[0], form, head, opaque);
                self.walk_all(&items[1..], opaque);
            }
        }
    }

    fn walk_define(&mut self, head: &str, items: &[Spanned], opaque: bool) {
        let Some(target) = items.get(1) else { return };
        if target.as_symbol().is_some() {
            // `(define x e)`: `x` is already bound (hoisted, or a global).
            self.walk_all(&items[2..], opaque);
            return;
        }
        let Some(sig) = target.as_list() else {
            self.walk_all(&items[1..], opaque);
            return;
        };
        let params: Vec<(String, Span)> = sig
            .iter()
            .skip(1)
            .filter_map(|p| {
                if head == "define-typed" && p.as_list().is_some() {
                    let n = p.as_list()?.first()?;
                    Some((n.as_symbol()?.to_string(), n.span))
                } else {
                    param(p)
                }
            })
            .collect();
        // `(define-typed sig R body)`: the return type is not code.
        let body_from = if head == "define-typed" { 3 } else { 2 };
        self.body(&params, items.get(body_from..).unwrap_or(&[]), opaque);
    }

    fn walk_special(&mut self, head: &str, items: &[Spanned], opaque: bool) {
        let args = &items[1..];
        match head {
            "quote" | "provide" | "require" => {}
            "quasiquote" => {
                for a in args {
                    self.walk_template(a, opaque);
                }
            }
            "lambda" => {
                let params = args.first().map(params_of).unwrap_or_default();
                self.body(&params, args.get(1..).unwrap_or(&[]), opaque);
            }
            "cond" => {
                for clause in args {
                    match clause.as_list() {
                        Some(parts) => {
                            let rest = match parts.first().and_then(Spanned::as_symbol) {
                                Some("else") => &parts[1..],
                                _ => parts,
                            };
                            for p in rest {
                                if p.as_symbol() != Some("=>") {
                                    self.walk(p, opaque);
                                }
                            }
                        }
                        None => self.walk(clause, opaque),
                    }
                }
            }
            "let" | "let*" | "letrec" => self.walk_let(head, args, opaque),
            "set!" => match args.split_first() {
                Some((target, rest)) if target.as_symbol().is_some() => {
                    self.pass
                        .place(target, target.as_symbol().expect("matched"), opaque);
                    self.walk_all(rest, opaque);
                }
                _ => self.walk_all(args, opaque),
            },
            "try" => {
                for a in args {
                    let clause = a.as_list();
                    match clause.and_then(|c| c.first()).and_then(Spanned::as_symbol) {
                        Some("catch") => {
                            let c = clause.expect("matched");
                            let var = c.get(1).and_then(|v| {
                                v.as_list()
                                    .and_then(|l| l.first())
                                    .and_then(|s| s.as_symbol().map(|n| (n.to_string(), s.span)))
                                    .or_else(|| v.as_symbol().map(|n| (n.to_string(), v.span)))
                            });
                            self.open();
                            if let Some((n, s)) = var {
                                self.pass.bind(&n, s, BinderKind::Catch);
                            }
                            let handler = c.get(2..).unwrap_or(&[]);
                            self.hoist(handler);
                            self.walk_all(handler, opaque);
                            self.close();
                        }
                        Some("finally") => {
                            let c = clause.expect("matched");
                            self.walk_all(&c[1..], opaque);
                        }
                        _ => self.walk(a, opaque),
                    }
                }
            }
            // if, when, unless, and, or, not, begin, set!, delay, eval,
            // macroexpand, macroexpand-1: every part is an expression.
            _ => self.walk_all(args, opaque),
        }
    }

    fn walk_let(&mut self, head: &str, args: &[Spanned], opaque: bool) {
        // Named let: `(let name ((a e) …) body…)`.
        let (name, rest) = match args.first() {
            Some(n) if n.as_symbol().is_some() && head == "let" => (Some(n), &args[1..]),
            _ => (None, args),
        };
        let Some(bindings) = rest.first().and_then(Spanned::as_list) else {
            self.walk_all(rest, opaque);
            return;
        };
        let pairs: Vec<(String, Span, Option<&Spanned>)> = bindings
            .iter()
            .filter_map(|b| match b.as_list() {
                Some(pair) => {
                    let n = pair.first()?;
                    Some((n.as_symbol()?.to_string(), n.span, pair.get(1)))
                }
                None => b.as_symbol().map(|n| (n.to_string(), b.span, None)),
            })
            .collect();
        let body = rest.get(1..).unwrap_or(&[]);
        if head == "let" {
            // Inits see the OUTER scope: walk them before the frame opens.
            for (_, _, init) in &pairs {
                if let Some(e) = init {
                    self.walk(e, opaque);
                }
            }
        }
        self.open();
        match head {
            "let" => {
                if let Some(n) = name {
                    self.pass.bind(
                        n.as_symbol().expect("matched"),
                        n.span,
                        BinderKind::Function,
                    );
                }
                for (n, s, _) in &pairs {
                    self.pass.bind(n, *s, BinderKind::Let);
                }
            }
            "let*" => {
                for (n, s, init) in &pairs {
                    if let Some(e) = init {
                        self.walk(e, opaque);
                    }
                    self.pass.bind(n, *s, BinderKind::Let);
                }
            }
            _ => {
                for (n, s, _) in &pairs {
                    self.pass.bind(n, *s, BinderKind::Let);
                }
                for (_, _, init) in &pairs {
                    if let Some(e) = init {
                        self.walk(e, opaque);
                    }
                }
            }
        }
        self.hoist(body);
        self.walk_all(body, opaque);
        self.close();
    }
}
