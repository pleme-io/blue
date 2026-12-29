//! The namespace rules that look at a whole file or a whole namespace, run
//! after the name walk: how a file declares its imports (B0015, B0016,
//! B0019) and how a bidama names its definitions (B0013, B0014, B0017). The
//! per-reference rules (B0009–B0012, B0018, B0020) are the walker's, in
//! [`crate::names`].
//!
//! Every one is a row in [`crate::RULES`]; which of them is enforced is the
//! row's `ratchet`, never a switch here.

use std::collections::{BTreeMap, BTreeSet};

use blue_lang_syntax::scope::{self, Import};
use tatara_lisp::{Span, Spanned};

use crate::names::{NameTable, Namespace, Reference, Target};
use crate::rules::Code;
use crate::{Applicability, Diagnostic, Edit, Fix};

/// A file's `use` declarations, each with its top-level index.
struct FileUses {
    uses: Vec<(usize, Import)>,
    /// Indices of the file's other top-level forms, in order.
    others: Vec<usize>,
}

/// Run the file and namespace rules over `forms`.
#[must_use]
pub fn check(
    forms: &[Spanned],
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
    references: &[Reference],
    whole_file: &dyn Fn(usize) -> bool,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut files: BTreeMap<usize, FileUses> = BTreeMap::new();
    for (i, form) in forms.iter().enumerate() {
        let file = table.file_of(i);
        let entry = files.entry(file).or_insert_with(|| FileUses {
            uses: Vec::new(),
            others: Vec::new(),
        });
        match scope::use_targets(form) {
            Some(all)
                if !scope::is_canonical_use(form)
                    && !all.iter().any(|u| table.bridge_of(i, &u.package).is_some()) =>
            {
                out.push(non_canonical_use(i, form, &all));
                entry.uses.extend(all.into_iter().map(|u| (i, u)));
            }
            // An import that crossed a moved bidama's bridge means the level
            // it loaded: B0074 rewrites its spelling, so no other rule
            // renders it back.
            Some(all) => entry.uses.extend(all.into_iter().map(|mut u| {
                if let Some(b) = table.bridge_of(i, &u.package) {
                    u.package.clone_from(&b.to);
                    u.plain = false;
                }
                (i, u)
            })),
            None if scope::is_level_marker(form) => {}
            None => entry.others.push(i),
        }
    }
    for (file, fu) in &files {
        canonical_imports(fu, &mut out);
        redundant_uses(fu, forms, &mut out);
        // Only a file checked whole — its test blocks included, which an
        // imported bidama's are not — can say a listed name is never read.
        let whole = fu
            .uses
            .first()
            .map(|(i, _)| *i)
            .or(fu.others.first().copied())
            .is_some_and(whole_file);
        if whole {
            unused_imports(*file, fu, forms, table, references, &mut out);
        }
    }
    crate::package_moves::check(forms, table, references, &mut out);
    crate::package_moves::needs_row(forms, table, namespace_of, &mut out);
    needs_agree(&files, table, namespace_of, &mut out);
    definitions(forms, table, namespace_of, &mut out);
    out
}

/// B0078: a `use` of a level that lists nothing, in a file that already uses
/// an ancestor of it: the ancestor's `use` brings it, so this one adds nothing.
fn redundant_uses(fu: &FileUses, forms: &[Spanned], out: &mut Vec<Diagnostic>) {
    for (i, u) in &fu.uses {
        if u.listed {
            continue;
        }
        let Some(ancestor) = fu.uses.iter().map(|(_, a)| a.package.as_str()).find(|a| {
            u.package
                .strip_prefix(a)
                .is_some_and(|rest| rest.starts_with(blue_lang_syntax::parse::QUALIFIER))
        }) else {
            continue;
        };
        let Some(form) = forms.get(*i) else {
            continue;
        };
        out.push(
            Diagnostic::new(
                Code::B0078,
                format!(
                    "`use(\"{}\")` adds nothing: `use(\"{ancestor}\")` already brings every level below it",
                    u.package
                ),
                form.span,
            )
            .at_top_level(*i)
            .with_fix(Fix { then: crate::Then::Nothing, claim: crate::Claim::Open,
                message: format!("remove `use(\"{}\")`", u.package),
                edits: vec![Edit { home: crate::Home::Source,
                    span: form.span,
                    original: String::new(),
                    replacement: String::new(),
                }],
                applicability: Applicability::MachineApplicable,
            }),
        );
    }
}

/// B0077: a `use` written any way but `use("a/b")` or `use("a/b", [:x])`.
/// The fix writes one canonical `use` per level the form imports; the text it
/// replaces is the form's own, filled in by the pipeline that holds it.
fn non_canonical_use(top_level: usize, form: &Spanned, imports: &[Import]) -> Diagnostic {
    let canonical: Vec<String> = imports
        .iter()
        .map(|u| {
            let names: Vec<String> = u.names.iter().map(|(n, _)| n.clone()).collect();
            render_use(u, &names)
        })
        .collect();
    Diagnostic::new(
        Code::B0077,
        format!("a `use` is written `{}`", canonical.join("` and `")),
        form.span,
    )
    .at_top_level(top_level)
    .with_fix(Fix {
        then: crate::Then::Nothing,
        claim: crate::Claim::Open,
        message: format!("write `{}`", canonical.join("` and `")),
        edits: vec![Edit {
            home: crate::Home::Source,
            span: form.span,
            original: String::new(),
            replacement: canonical.join("\n"),
        }],
        applicability: Applicability::MachineApplicable,
    })
}

/// How `use("pkg", [:a, :b])` is written, canonically.
fn render_use(import: &Import, names: &[String]) -> String {
    if names.is_empty() {
        format!("use(\"{}\")", import.package)
    } else {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        format!(
            "use(\"{}\", {})",
            import.package,
            blue_lang_syntax::words::render_keywords(&names)
        )
    }
}

/// B0015: one `use` per package, every `use` before the file's other forms,
/// sorted by package, each list sorted and without duplicates.
fn sorted_block_fix(fu: &FileUses) -> Option<Fix> {
    let first_other = fu.others.first().copied();
    let block: Vec<&Import> = fu
        .uses
        .iter()
        .filter(|(i, _)| first_other.is_none_or(|o| *i < o))
        .map(|(_, u)| u)
        .collect();
    let distinct: BTreeSet<&str> = block.iter().map(|u| u.package.as_str()).collect();
    if distinct.len() != block.len() || block.iter().any(|u| !u.plain) {
        return None;
    }
    let mut order = block.clone();
    order.sort_by(|a, b| a.package.cmp(&b.package));
    let names = |u: &Import| -> Vec<String> { u.names.iter().map(|(n, _)| n.clone()).collect() };
    let canonical = |u: &Import| -> Vec<String> {
        let mut n = names(u);
        n.sort();
        n.dedup();
        n
    };
    let edits: Vec<Edit> = block
        .iter()
        .zip(&order)
        .filter(|(slot, target)| slot.package != target.package)
        .map(|(slot, target)| Edit {
            home: crate::Home::Source,
            span: slot.span,
            original: render_use(slot, &names(slot)),
            replacement: render_use(target, &canonical(target)),
        })
        .collect();
    (!edits.is_empty()).then(|| Fix {
        then: crate::Then::Nothing,
        claim: crate::Claim::Open,
        message: "sort the `use` forms by package".to_string(),
        edits,
        applicability: Applicability::MachineApplicable,
    })
}

fn canonical_imports(fu: &FileUses, out: &mut Vec<Diagnostic>) {
    let sorted_fix = sorted_block_fix(fu);
    let first_other = fu.others.first().copied();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut previous: Option<&str> = None;
    let mut aliases: BTreeMap<&str, &str> = BTreeMap::new();
    for (i, u) in &fu.uses {
        let at = |msg: String| Diagnostic::new(Code::B0015, msg, u.span).at_top_level(*i);
        if !seen.insert(u.package.as_str()) {
            out.push(
                at(format!("`{}` is used twice in this file", u.package))
                    .with_help("merge the two into one `use`, with one list"),
            );
            continue;
        }
        if first_other.is_some_and(|o| o < *i) {
            out.push(
                at(format!(
                    "`use(\"{}\")` comes after the file's definitions",
                    u.package
                ))
                .with_help("move every `use` to the top of the file, before any other form"),
            );
        } else if u.plain && previous.is_some_and(|p| p > u.package.as_str()) {
            let mut d = at(format!("`use(\"{}\")` is out of order", u.package))
                .with_help("sort the file's `use` forms by package name");
            if let Some(fix) = &sorted_fix {
                d = d.with_fix(fix.clone());
            }
            out.push(d);
        }
        if u.plain {
            previous = Some(u.package.as_str());
        }
        if let Some(alias) = &u.alias {
            if let Some(other) = aliases.insert(alias.as_str(), u.package.as_str()) {
                out.push(at(format!(
                    "`{alias}` names both `{other}` and `{}` in this file",
                    u.package
                )));
            }
        }
        let written: Vec<String> = u.names.iter().map(|(n, _)| n.clone()).collect();
        let mut canonical = written.clone();
        canonical.sort();
        canonical.dedup();
        if u.listed && written.is_empty() {
            let d = at(format!("`use(\"{}\", [])` lists nothing", u.package));
            out.push(if u.plain {
                d.with_fix(Fix {
                    then: crate::Then::Nothing,
                    claim: crate::Claim::Open,
                    message: format!("write `use(\"{}\")`", u.package),
                    edits: vec![Edit {
                        home: crate::Home::Source,
                        span: u.span,
                        original: format!("use(\"{}\", [])", u.package),
                        replacement: render_use(u, &[]),
                    }],
                    applicability: Applicability::MachineApplicable,
                })
            } else {
                d
            });
        } else if written != canonical {
            // Sorting a list changes nothing a program means, so the fix is
            // machine-applicable. Only a plain path is rendered back here:
            // B0077 writes every other spelling as a plain path first.
            let d = at(format!(
                "the names `use(\"{}\")` lists are not sorted, or repeat",
                u.package
            ));
            out.push(if u.plain {
                d.with_fix(Fix {
                    then: crate::Then::Nothing,
                    claim: crate::Claim::Open,
                    message: "sort the list and drop repeats".to_string(),
                    edits: vec![Edit {
                        home: crate::Home::Source,
                        span: u.span,
                        original: render_use(u, &written),
                        replacement: render_use(u, &canonical),
                    }],
                    applicability: Applicability::MachineApplicable,
                })
            } else {
                d
            });
        }
    }
}

/// B0016: a `use` nothing in the file reaches, or a listed name nothing
/// reads. Reached means: under per-bidama namespaces, some reference of the
/// file binds to one of the package's definitions.
fn unused_imports(
    file: usize,
    fu: &FileUses,
    forms: &[Spanned],
    table: &NameTable,
    references: &[Reference],
    out: &mut Vec<Diagnostic>,
) {
    // (package, name) pairs the file's references bind to: under the
    // namespaced rule, every candidate of an ambiguous one, and — while the
    // flat rule still holds — what a bare name reaches through the one
    // global environment (B0012 reports those). A qualified reference
    // reaches its qualifier's package whatever it names.
    let mut reached: BTreeSet<(String, String)> = BTreeSet::new();
    // A moved name's bridge reaches its new home: the `use` that loads the
    // home is what keeps the old name resolving.
    for i in &fu.others {
        if let Some(scope::Legacy {
            kind: scope::LegacyKind::Moved(moves),
            ..
        }) = forms.get(*i).and_then(scope::legacy_target)
        {
            reached.extend(moves.into_iter().map(|m| (m.home, m.new)));
        }
    }
    for r in references
        .iter()
        .filter(|r| table.file_of(r.top_level) == file)
    {
        let mut add = |t: &Target| match t {
            Target::Def(Namespace::Bidama(p), n) => {
                reached.insert((p.clone(), n.clone()));
            }
            Target::Ambiguous(nss) => {
                for ns in nss {
                    if let Namespace::Bidama(p) = ns {
                        reached.insert((p.clone(), r.written.clone()));
                    }
                }
            }
            _ => {}
        };
        add(&r.ns);
        add(&r.flat);
        if let Some((p, n)) = blue_lang_syntax::qualified(&r.written) {
            reached.insert((p.to_string(), n.to_string()));
        }
    }
    // A listed name the producer's ledger still names (a closed bridge, a
    // retired word) is reached by a reference to it: its own fix rewrites
    // both, and removing the `use` would race that fix.
    for (_, u) in &fu.uses {
        let ledger = table.bidama(&u.package);
        for (n, _) in &u.names {
            let named = ledger.is_some_and(|s| s.alias_of(n).is_some());
            let read = references
                .iter()
                .any(|r| table.file_of(r.top_level) == file && r.written == *n);
            if named && read {
                reached.insert((u.package.clone(), n.clone()));
            }
        }
    }
    for (i, u) in &fu.uses {
        let via = table.imports_of(*i).map(|fi| &fi.via);
        let below = format!("{}{}", u.package, blue_lang_syntax::QUALIFIER);
        let any = reached.iter().any(|(p, _)| {
            *p == u.package
                || p.starts_with(&below)
                || via.is_some_and(|v| v.get(p) == Some(&u.package))
        });
        if !any {
            let d = Diagnostic::new(
                Code::B0016,
                format!("nothing in this file reaches `{}`", u.package),
                u.span,
            )
            .at_top_level(*i)
            .with_help(format!(
                "list the names it uses (`use(\"{0}\", [:name])`) or qualify them (`{1}::name`); remove the `use` if it is not needed",
                u.package,
                blue_lang_syntax::spell_level(&u.package)
            ));
            out.push(if u.plain {
                d.with_fix(Fix {
                    then: crate::Then::Nothing,
                    claim: crate::Claim::Open,
                    message: format!("remove `use(\"{}\")`", u.package),
                    edits: vec![Edit {
                        home: crate::Home::Source,
                        span: u.span,
                        original: render_use(
                            u,
                            &u.names.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
                        ),
                        replacement: String::new(),
                    }],
                    applicability: Applicability::MachineApplicable,
                })
            } else {
                d
            });
            continue;
        }
        for (n, span) in &u.names {
            if !reached.contains(&(u.package.clone(), n.clone())) {
                out.push(
                    Diagnostic::new(
                        Code::B0016,
                        format!("`{n}` is listed from `{}` and never read", u.package),
                        *span,
                    )
                    .at_top_level(*i)
                    .with_help("remove it from the list"),
                );
            }
        }
    }
}

/// B0019: inside a bidama, the packages its source `use`s are exactly the
/// `needs` its Bluefile.lock records.
fn needs_agree(
    files: &BTreeMap<usize, FileUses>,
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
    out: &mut Vec<Diagnostic>,
) {
    // Per bidama: every use of every one of its files, and a form to report
    // a `needs` with no `use` at.
    let mut per: BTreeMap<String, (Vec<(usize, &Import)>, usize)> = BTreeMap::new();
    for fu in files.values() {
        let any = fu
            .uses
            .first()
            .map(|(i, _)| *i)
            .or(fu.others.first().copied());
        let Some(any) = any else { continue };
        let Namespace::Bidama(pkg) = namespace_of(any) else {
            continue;
        };
        let e = per.entry(pkg).or_insert((Vec::new(), any));
        e.0.extend(fu.uses.iter().map(|(i, u)| (*i, u)));
    }
    let mut tree_uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (pkg, (uses, _)) in &per {
        tree_uses
            .entry(blue_lang_syntax::root_of(pkg).to_string())
            .or_default()
            .extend(uses.iter().map(|(_, u)| u.package.clone()));
    }
    // A row that names a moved bidama by its old name is B0074's, and needs
    // its root here.
    let old_names = crate::package_moves::needed_by_old_name(table, namespace_of);
    for (pkg, (uses, anchor)) in per {
        let Some(needs) = table.needs_of(&pkg) else {
            continue;
        };
        let root = blue_lang_syntax::root_of(&pkg);
        let needs: BTreeSet<String> = match old_names.get(root) {
            Some(moved) => needs
                .iter()
                .map(|n| moved.get(n).unwrap_or(n).clone())
                .collect(),
            None => needs.clone(),
        };
        let needs = &needs;
        let used: BTreeSet<&str> = tree_uses
            .get(root)
            .into_iter()
            .flatten()
            .map(|p| blue_lang_syntax::root_of(p))
            .collect();
        for (i, u) in &uses {
            let target = blue_lang_syntax::root_of(&u.package);
            if target != root && !needs.contains(target) {
                out.push(
                    Diagnostic::new(
                        Code::B0019,
                        format!(
                            "bidama `{pkg}` uses `{target}`, and its Bluefile.lock does not record it"
                        ),
                        u.span,
                    )
                    .at_top_level(*i)
                    .with_help(format!(
                        "run `blue check --fix` on the file, or `blue lock` in {root}'s directory: the lock derives `{target}` from the `use`"
                    )),
                );
            }
        }
        if blue_lang_syntax::is_nested(&pkg) {
            continue;
        }
        for n in needs.iter().filter(|n| !used.contains(n.as_str())) {
            out.push(
                Diagnostic::new(
                    Code::B0019,
                    format!("bidama `{pkg}`'s Bluefile.lock needs `{n}`, and no file of it uses `{n}`"),
                    Span::synthetic(),
                )
                .at_top_level(anchor)
                .with_help(format!(
                    "run `blue check --fix` on a file of {pkg}: it removes any `needs(\"{n}\", …)` row from {pkg}/Bluefile and relocks, or `use` it"
                )),
            );
        }
    }
}

/// B0013, B0014, B0017: how a bidama names its definitions.
fn definitions(
    forms: &[Spanned],
    table: &NameTable,
    namespace_of: &dyn Fn(usize) -> Namespace,
    out: &mut Vec<Diagnostic>,
) {
    // (namespace) -> [(name, span, top_level, is_function)]
    let mut defs: BTreeMap<Namespace, Vec<(String, Span, usize, bool)>> = BTreeMap::new();
    for (i, form) in forms.iter().enumerate() {
        let function = is_function_def(form);
        let mut here: BTreeSet<String> = BTreeSet::new();
        for (name, span, _) in scope::definitions_of(form) {
            if here.insert(name.clone()) {
                defs.entry(namespace_of(i))
                    .or_default()
                    .push((name, span, i, function));
            }
        }
    }
    for (ns, list) in &defs {
        // B0017: `def f` twice in one namespace. A value may be rebound at
        // the top level (`total = total + 1` in a script); a function is
        // defined once.
        let mut first: BTreeMap<&str, usize> = BTreeMap::new();
        for (name, span, i, function) in list {
            if !function {
                continue;
            }
            if first.contains_key(name.as_str()) {
                out.push(
                    Diagnostic::new(
                        Code::B0017,
                        format!("`{name}` is defined twice in {ns}"),
                        *span,
                    )
                    .at_top_level(*i)
                    .with_help(
                        "rename one; the one evaluated last would silently replace the other",
                    ),
                );
            } else {
                first.insert(name, *i);
            }
        }
        let Namespace::Bidama(pkg) = ns else { continue };
        // B0013: a definition that spells its own package.
        let own_prefix = format!("{pkg}_");
        for (name, span, i, _) in list {
            if name.starts_with(&own_prefix) && name.len() > own_prefix.len() {
                out.push(
                    Diagnostic::new(
                        Code::B0013,
                        format!(
                            "`{name}` spells its own bidama's name; the namespace already says it"
                        ),
                        *span,
                    )
                    .at_top_level(*i)
                    .with_help(format!(
                        "name it `{}`: callers write `{pkg}::{}`",
                        &name[own_prefix.len()..],
                        &name[own_prefix.len()..]
                    )),
                );
            }
        }
        // B0013, the other spelling: a definition that still carries the
        // legacy prefix its bidama declared stripped. Waivable, for a name
        // whose stripped form is a reserved word or a builtin the bidama
        // uses bare — it keeps both spellings (`legacy_names`).
        if let Some(legacy) = table.legacy_prefix(pkg) {
            let prefix = format!("{legacy}_");
            for (name, span, i, _) in list {
                if let Some(stripped) = name.strip_prefix(&prefix).filter(|s| !s.is_empty()) {
                    out.push(
                        Diagnostic::new(
                            Code::B0013,
                            format!("`{name}` still carries `{pkg}`'s legacy prefix `{prefix}`"),
                            *span,
                        )
                        .at_top_level(*i)
                        .with_help(format!(
                            "name it `{stripped}` (callers write `{pkg}::{stripped}`); if `{stripped}` is a reserved word or a builtin `{pkg}` uses bare, keep the prefix and waive B0013 saying so — `{pkg}::{stripped}` still reaches it"
                        )),
                    );
                }
            }
        }
        // B0014: a hand-mangled namespace.
        if let Some(prefix) = mangling_prefix(list.iter().map(|(n, ..)| n.as_str())) {
            if let Some((name, span, i, _)) = list.iter().find(|(n, ..)| n.starts_with(&prefix)) {
                out.push(
                    Diagnostic::new(
                        Code::B0014,
                        format!(
                            "bidama `{pkg}` prefixes its definitions with `{prefix}` (`{name}`, …): a hand-made namespace"
                        ),
                        *span,
                    )
                    .at_top_level(*i)
                    .with_help(format!(
                        "the bidama is the namespace: strip `{prefix}` (callers write `{pkg}::name`), with `blue migrate`"
                    )),
                );
            }
        }
    }
}

/// `(define (f …) …)` or a macro.
fn is_function_def(form: &Spanned) -> bool {
    scope::definition(form).is_some_and(|d| !d.declared.rebindable())
}

/// The one `x_` prefix (one to four letters) that at least 90% of eight or
/// more names share, if there is one. Calibrated on the distribution: it
/// finds exactly the 13 hand-prefixed bidamas, and the next highest share is
/// 60%.
#[must_use]
pub fn mangling_prefix<'a>(names: impl Iterator<Item = &'a str>) -> Option<String> {
    let names: Vec<&str> = names.collect();
    if names.len() < 8 {
        return None;
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for n in &names {
        if let Some((p, rest)) = n.split_once('_') {
            if (1..=4).contains(&p.len())
                && p.chars().all(|c| c.is_ascii_lowercase())
                && !rest.is_empty()
            {
                *counts.entry(format!("{p}_")).or_default() += 1;
            }
        }
    }
    let (prefix, n) = counts.into_iter().max_by_key(|(_, n)| *n)?;
    (n * 10 >= names.len() * 9).then_some(prefix)
}
