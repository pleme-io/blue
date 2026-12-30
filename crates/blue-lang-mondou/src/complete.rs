//! `completions(file, pos)`: every name a reference at the cursor could
//! resolve to, ranked by the locked resolution order (`RESOLUTION_ORDER`):
//! locals innermost first, the file's own definitions, the names its `use`
//! forms list, builtins — then names it could reach with one more `use`,
//! each carrying the edit that adds it.

use std::collections::BTreeSet;

use blue_lang_check::{NameTable, Namespace, ScopeKind};
use blue_lang_syntax::scope::DefinitionKind;
use blue_lang_syntax::Span;

use crate::{Analysis, Engine, ItemKind};

/// A completion's rank: the tier that would resolve it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Local,
    Own,
    Imported,
    Builtin,
    /// Not reachable yet: one `use` away.
    Reachable,
}

impl Tier {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Tier::Local => "local",
            Tier::Own => "own",
            Tier::Imported => "imported",
            Tier::Builtin => "builtin",
            Tier::Reachable => "needs a use",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionKind {
    Function,
    Value,
    Keyword,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    /// What to insert, when it is not the label (`kueri::join`).
    pub insert: Option<String>,
    pub tier: Tier,
    /// Where it lives: `this file`, `bidama \`retsu\``, `builtin`.
    pub namespace: String,
    pub kind: CompletionKind,
    pub signature: Option<String>,
    pub doc: Option<String>,
    /// A second edit the completion needs, applied with it: the `use` that
    /// makes a reachable name resolve.
    pub edit: Option<(Span, String)>,
}

/// The identifier being typed before `offset`, and any `pkg::` before it.
fn prefix_at(text: &str, offset: usize) -> (Option<String>, String) {
    let offset = offset.min(text.len());
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '?' || c == '!';
    let before = &text[..offset];
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| word(*c))
        .last()
        .map_or(offset, |(i, _)| i);
    let prefix = before[start..].to_string();
    let qualifier = before[..start].strip_suffix("::").map(|q| {
        let qs = q
            .char_indices()
            .rev()
            .take_while(|(_, c)| word(*c) || *c == ':')
            .last()
            .map_or(q.len(), |(i, _)| i);
        q[qs..].replace("::", "/")
    });
    (qualifier.filter(|q| !q.is_empty()), prefix)
}

fn records_in(text: &str) -> Vec<(String, Vec<String>)> {
    let starts = text.match_indices("record ");
    starts
        .filter(|(at, _)| *at == 0 || text[..*at].ends_with('\n'))
        .filter_map(|(at, word)| {
            let rest = &text[at + word.len()..];
            let name = rest.split('(').next()?.trim();
            spellable(name).then(|| (name.to_string(), crate::parameters_of(rest)))
        })
        .collect()
}

fn spellable(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && !name.contains('-')
        && !name.contains('/')
}

impl Engine {
    /// The completions at byte `offset` of document `id`.
    #[must_use]
    pub fn completions(&self, id: &str, offset: usize) -> Vec<Completion> {
        let Some(current) = self.analysis(id) else {
            return Vec::new();
        };
        let (qualifier, prefix) = prefix_at(&current.text, offset);
        let good = self.last_good(id);
        let mut out = Vec::new();
        if let Some(q) = qualifier {
            let base = edit_base(&current, good.as_deref());
            self.qualified(&current, good.as_deref(), base, &q, &mut |c| {
                if c.label.starts_with(&prefix) {
                    out.push(c);
                }
            });
            return finish(out);
        }
        let mut taken = BTreeSet::new();
        if current.parsed.is_ok() {
            for b in current.locals(self).in_scope(offset) {
                if b.name.starts_with(&prefix) && taken.insert(b.name.clone()) {
                    out.push(Completion {
                        label: b.name.clone(),
                        insert: None,
                        tier: Tier::Local,
                        namespace: "local".to_string(),
                        kind: CompletionKind::Value,
                        signature: None,
                        doc: None,
                        edit: None,
                    });
                }
            }
        }
        let source = good.as_deref().unwrap_or(&current);
        let mut shadowing = taken.clone();
        for c in self.resolvable(source, &prefix) {
            if c.tier == Tier::Own {
                shadowing.insert(c.label.clone());
            }
            if taken.insert(c.label.clone()) {
                out.push(c);
            }
        }
        let base = edit_base(&current, good.as_deref()).filter(|_| !prefix.is_empty());
        if let Some(base) = base {
            for c in self.reachable(base, &prefix) {
                if !shadowing.contains(&c.label) {
                    out.push(c);
                }
            }
        }
        finish(out)
    }

    /// The records document `id` can name, each with its fields as written:
    /// its own, then those of the bidamas it uses. Read from the text, so a
    /// page that does not parse yet has them.
    #[must_use]
    pub fn records(&self, id: &str) -> Vec<(String, Vec<String>)> {
        let Some(current) = self.analysis(id) else {
            return Vec::new();
        };
        let mut out = records_in(&current.text);
        let good = self.last_good(id).unwrap_or(current);
        for import in good.imports() {
            if let Ok(package) = self.package(&good.scope, &import.package) {
                out.extend(package.files.iter().flat_map(|(_, text)| records_in(text)));
            }
        }
        out
    }

    /// Read bidama `name` of `scope` and its items, so that no menu waits for
    /// them.
    pub fn warm(&self, scope: &[std::path::PathBuf], name: &str) {
        if let Ok(package) = self.package(scope, name) {
            for (_, text) in &package.files {
                self.memo.items(text);
            }
        }
    }

    /// Own definitions, listed imports and builtins, in that order.
    fn resolvable(&self, a: &Analysis, prefix: &str) -> Vec<Completion> {
        let own = a.own_namespace();
        let table: &NameTable = a.checked().map_or(self.builtins(), |c| &c.names);
        let mut out = Vec::new();
        let doc_of = |ns: &Namespace, name: &str| -> Described {
            match ns {
                Namespace::Builtin | Namespace::Macro | Namespace::SpecialForm => {
                    match blue_lang_runtime::docs::doc_of(name) {
                        Some(d) => (Some(d.signature.to_string()), Some(d.doc.to_string()), None),
                        None => (None, None, None),
                    }
                }
                _ => match a.definition_of(self, ns, name) {
                    Some(l) => self.item_at(a, &l).map_or((None, None, None), |i| {
                        (Some(i.signature), i.doc, defined_kind(i.kind))
                    }),
                    None => (None, None, None),
                },
            }
        };
        let own_scope = table.scopes().iter().find(|s| s.namespace == own);
        if let Some(scope) = own_scope {
            for b in scope.bindings() {
                if !spellable(&b.name) || !b.name.starts_with(prefix) {
                    continue;
                }
                let (signature, doc, defined) = doc_of(&own, &b.name);
                out.push(Completion {
                    label: b.name.clone(),
                    insert: None,
                    tier: Tier::Own,
                    namespace: own.to_string(),
                    kind: kind_of(b.kind, defined),
                    signature,
                    doc,
                    edit: None,
                });
            }
        }
        for import in a.imports() {
            let ns = Namespace::Bidama(import.package.clone());
            for (name, _) in &import.names {
                let defined = table
                    .bidama(&import.package)
                    .is_some_and(|s| s.get(name).is_some());
                if !defined || !name.starts_with(prefix) {
                    continue;
                }
                let (signature, doc, defined) = doc_of(&ns, name);
                out.push(Completion {
                    label: name.clone(),
                    insert: None,
                    tier: Tier::Imported,
                    namespace: ns.to_string(),
                    kind: kind_of(ScopeKind::Value, defined),
                    signature,
                    doc,
                    edit: None,
                });
            }
        }
        for scope in table.scopes() {
            if !matches!(
                scope.namespace,
                Namespace::Harness | Namespace::SpecialForm | Namespace::Macro | Namespace::Builtin
            ) {
                continue;
            }
            for b in scope.bindings() {
                if !spellable(&b.name) || !b.name.starts_with(prefix) {
                    continue;
                }
                let (signature, doc, _) = doc_of(&scope.namespace, &b.name);
                out.push(Completion {
                    label: b.name.clone(),
                    insert: None,
                    tier: Tier::Builtin,
                    namespace: scope.namespace.to_string(),
                    kind: match (scope.namespace.clone(), b.kind) {
                        (_, ScopeKind::SpecialForm | ScopeKind::Macro) => CompletionKind::Keyword,
                        _ => CompletionKind::Function,
                    },
                    signature,
                    doc,
                    edit: None,
                });
            }
        }
        out
    }

    /// Definitions of every bidama on the load path the file does not list,
    /// each with the edit that reaches it.
    fn reachable(&self, a: &Analysis, prefix: &str) -> Vec<Completion> {
        let imports = a.imports();
        let own = a.own_namespace();
        let mut out = Vec::new();
        for pkg in self.available(&a.scope) {
            if own == Namespace::Bidama(pkg.clone()) {
                continue;
            }
            let import = imports.iter().find(|i| i.package == pkg);
            let Ok(package) = self.package(&a.scope, &pkg) else {
                continue;
            };
            for (_, text) in &package.files {
                for (item, kind, name) in bound(&self.memo.items(text)) {
                    if !spellable(&name) || !name.starts_with(prefix) {
                        continue;
                    }
                    if import.is_some_and(|i| i.names.iter().any(|(n, _)| *n == name)) {
                        continue;
                    }
                    let (insert, edit) = match import {
                        Some(i) if i.listed => (None, list_edit(a, i, &name)),
                        Some(_) => (Some(format!("{pkg}::{name}")), None),
                        None => (None, Some(use_edit(a, &imports, &pkg, &name))),
                    };
                    out.push(Completion {
                        label: name,
                        insert,
                        tier: Tier::Reachable,
                        namespace: Namespace::Bidama(pkg.clone()).to_string(),
                        kind: completion_kind(kind),
                        signature: Some(item.signature),
                        doc: item.doc,
                        edit,
                    });
                }
            }
        }
        out
    }

    /// After `pkg::`: that bidama's definitions.
    fn qualified(
        &self,
        current: &Analysis,
        good: Option<&Analysis>,
        base: Option<&Analysis>,
        pkg: &str,
        push: &mut dyn FnMut(Completion),
    ) {
        if pkg == blue_lang_syntax::BUILTIN_QUALIFIER {
            let a = good.unwrap_or(current);
            for c in self
                .resolvable(a, "")
                .into_iter()
                .filter(|c| c.tier == Tier::Builtin)
            {
                push(c);
            }
            return;
        }
        let a = base.or(good).unwrap_or(current);
        let imports = a.imports();
        let tail = format!("/{pkg}");
        let level = imports
            .iter()
            .find_map(|i| {
                let path = if i.alias.as_deref() == Some(pkg) {
                    Some(i.package.clone())
                } else if i.package == pkg || i.package.ends_with(&tail) {
                    Some(i.package.clone())
                } else {
                    let below = format!("{}/{pkg}", i.package);
                    self.package(&current.scope, &below)
                        .is_ok()
                        .then_some(below)
                };
                path
            })
            .unwrap_or_else(|| pkg.to_string());
        let pkg = level.as_str();
        let Ok(package) = self.package(&current.scope, pkg) else {
            return;
        };
        let used = imports
            .iter()
            .any(|i| i.package == pkg || pkg.starts_with(&format!("{}/", i.package)))
            || a.own_namespace() == Namespace::Bidama(pkg.to_string());
        if !used && base.is_none() {
            return;
        }
        for (_, text) in &package.files {
            for (item, kind, name) in bound(&self.memo.items(text)) {
                if !spellable(&name) {
                    continue;
                }
                push(Completion {
                    label: name,
                    insert: None,
                    tier: if used {
                        Tier::Imported
                    } else {
                        Tier::Reachable
                    },
                    namespace: Namespace::Bidama(pkg.to_string()).to_string(),
                    kind: completion_kind(kind),
                    signature: Some(item.signature),
                    doc: item.doc,
                    edit: (!used).then(|| {
                        let (span, text) = use_edit(a, &imports, pkg, "");
                        (span, text)
                    }),
                });
            }
        }
    }

    /// The item a definition location names, in whichever file holds it.
    #[must_use]
    pub fn item_at(&self, a: &Analysis, l: &crate::Located) -> Option<crate::Item> {
        let named = |items: &[crate::Item]| {
            items
                .iter()
                .find(|i| i.name_span == l.span)
                .or_else(|| {
                    items
                        .iter()
                        .filter(|i| i.span.start <= l.span.start && l.span.end <= i.span.end)
                        .min_by_key(|i| i.span.end - i.span.start)
                })
                .cloned()
        };
        if matches!(&l.file, crate::FileRef::Document(id) if a.id.as_deref() == Some(id.as_str())) {
            return named(a.items());
        }
        let text = match &l.file {
            crate::FileRef::Document(id) => self.document_text(id)?.to_string(),
            crate::FileRef::Path(_) => a.file_text(&l.file)?.to_string(),
        };
        named(&self.memo.items(&text))
    }
}

/// The analysis whose text a completion's extra edit may be computed
/// against: the current one when it parses, else the newest one that did,
/// as long as everything up to its last `use` is unchanged since.
fn edit_base<'a>(current: &'a Analysis, good: Option<&'a Analysis>) -> Option<&'a Analysis> {
    if current.parsed.is_ok() {
        return Some(current);
    }
    let good = good?;
    let header = good.imports().last().map_or(0, |i| i.span.end);
    (current.text.get(..header) == good.text.get(..header)).then_some(good)
}

type Described = (Option<String>, Option<String>, Option<DefinitionKind>);

fn defined_kind(kind: ItemKind) -> Option<DefinitionKind> {
    match kind {
        ItemKind::Definition(k) => Some(k),
        ItemKind::Test | ItemKind::Use => None,
    }
}

fn bound(items: &[crate::Item]) -> Vec<(crate::Item, DefinitionKind, String)> {
    items
        .iter()
        .filter_map(|i| Some((i, defined_kind(i.kind)?)))
        .flat_map(|(i, kind)| {
            i.binds
                .iter()
                .map(move |(n, _)| (i.clone(), kind, n.clone()))
        })
        .collect()
}

fn completion_kind(kind: DefinitionKind) -> CompletionKind {
    match kind {
        DefinitionKind::Function | DefinitionKind::Record | DefinitionKind::Union => {
            CompletionKind::Function
        }
        DefinitionKind::Value | DefinitionKind::Macro => CompletionKind::Value,
    }
}

fn kind_of(kind: ScopeKind, defined: Option<DefinitionKind>) -> CompletionKind {
    match kind {
        ScopeKind::SpecialForm | ScopeKind::Macro => CompletionKind::Keyword,
        ScopeKind::Value => defined.map_or(CompletionKind::Value, completion_kind),
    }
}

fn finish(mut out: Vec<Completion>) -> Vec<Completion> {
    out.sort_by(|a, b| (a.tier, &a.label).cmp(&(b.tier, &b.label)));
    out
}

fn list_edit(
    a: &Analysis,
    import: &blue_lang_syntax::scope::Import,
    name: &str,
) -> Option<(Span, String)> {
    let form = &a.text[import.span.start..import.span.end];
    let after_package = import.package_span.end - import.span.start;
    let open = after_package + form[after_package..].find(['[', '%'])?;
    let close = form.rfind(']')? + 1;
    let mut names: Vec<&str> = import.names.iter().map(|(n, _)| n.as_str()).collect();
    names.push(name);
    names.sort_unstable();
    names.dedup();
    Some((
        Span::new(import.span.start + open, import.span.start + close),
        blue_lang_syntax::words::render_keywords(&names),
    ))
}

/// A new `use("pkg", [:name])` line, among the file's `use` forms in sorted
/// order, or at the top with a blank line after it when it has none.
fn use_edit(
    a: &Analysis,
    imports: &[blue_lang_syntax::scope::Import],
    pkg: &str,
    name: &str,
) -> (Span, String) {
    let line = if name.is_empty() {
        format!("use(\"{pkg}\")\n")
    } else {
        format!("use(\"{pkg}\", [:{name}])\n")
    };
    if let Some(after) = imports.iter().find(|i| i.package.as_str() > pkg) {
        let at = a.text[..after.span.start].rfind('\n').map_or(0, |n| n + 1);
        return (Span::new(at, at), line);
    }
    match imports.last() {
        Some(last) => {
            let at = a.text[last.span.end..]
                .find('\n')
                .map_or(a.text.len(), |n| last.span.end + n + 1);
            let line = if at == a.text.len() && !a.text.ends_with('\n') {
                format!("\n{}", line.trim_end())
            } else {
                line
            };
            (Span::new(at, at), line)
        }
        None => (Span::new(0, 0), format!("{line}\n")),
    }
}
