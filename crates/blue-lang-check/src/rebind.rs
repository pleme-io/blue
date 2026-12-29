use std::collections::HashMap;

use tatara_lisp::{Atom, Span, Spanned, SpannedForm};

use crate::{Applicability, Code, Diagnostic, Edit, Fix};

#[must_use]
pub fn captured(
    forms: &[Spanned],
    is_entry: &dyn Fn(usize) -> bool,
    text: &str,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, form) in forms.iter().enumerate().filter(|(i, _)| is_entry(*i)) {
        let mut found = Vec::new();
        frames(form, &mut found);
        if found.is_empty() {
            continue;
        }
        let tree = Tree::of(form);
        for frame in found {
            out.extend(
                frame
                    .diagnostics(&tree, text)
                    .into_iter()
                    .map(|d| d.at_top_level(i)),
            );
        }
    }
    out
}

struct Tree(HashMap<*const Spanned, (usize, usize)>);

impl Tree {
    fn of(form: &Spanned) -> Self {
        let mut tree = Self(HashMap::new());
        tree.visit(form, &mut 0);
        tree
    }

    fn visit(&mut self, form: &Spanned, next: &mut usize) {
        let start = *next;
        *next += 1;
        match &form.form {
            SpannedForm::List(items) => {
                for item in items {
                    self.visit(item, next);
                }
            }
            SpannedForm::Quote(inner)
            | SpannedForm::Quasiquote(inner)
            | SpannedForm::Unquote(inner)
            | SpannedForm::UnquoteSplice(inner) => self.visit(inner, next),
            _ => {}
        }
        self.0.insert(std::ptr::from_ref(form), (start, *next - 1));
    }

    fn at(&self, form: &Spanned) -> (usize, usize) {
        self.0
            .get(&std::ptr::from_ref(form))
            .copied()
            .unwrap_or((0, usize::MAX))
    }

    fn arm(&self, arms: &Arms, at: &Spanned, which: usize) -> Arms {
        let mut inner = arms.clone();
        inner.push((self.at(at).0, which));
        inner
    }
}

type Arms = Vec<(usize, usize)>;

fn exclusive(a: &[(usize, usize)], b: &[(usize, usize)]) -> bool {
    a.iter()
        .zip(b)
        .find(|(x, y)| x != y)
        .is_some_and(|(x, y)| x.0 == y.0)
}

struct Frame<'a> {
    params: Vec<&'a str>,
    body: &'a [Spanned],
}

#[derive(Clone)]
struct Def<'a> {
    name: &'a str,
    name_span: Span,
    form: &'a Spanned,
    at: (usize, usize),
    value: Option<&'a Spanned>,
    direct: bool,
    lead: bool,
    set: bool,
    arms: Arms,
    loops: Vec<(usize, usize)>,
}

impl<'a> Def<'a> {
    fn assigned<'t>(&self, text: &'t str) -> Option<(&'a Spanned, Span, &'t str)> {
        let value = self.value?;
        let lead = Span::new(self.form.span.start, value.span.start);
        let written = text.get(lead.start..lead.end)?;
        (value.span.end == self.form.span.end && written.strip_prefix(self.name)?.trim() == "=")
            .then_some((value, lead, written))
    }

    fn before(&self, at: usize, arms: &[(usize, usize)]) -> bool {
        self.at.1 < at && !exclusive(&self.arms, arms)
    }

    fn after(&self, made: &Made) -> bool {
        (made.at <= self.at.1 && !exclusive(&made.arms, &self.arms))
            || self
                .loops
                .iter()
                .any(|(start, end)| (*start..=*end).contains(&made.at))
    }

    fn dominates(&self, at: usize, arms: &[(usize, usize)]) -> bool {
        self.lead && self.at.1 < at && arms.starts_with(&self.arms)
    }

    fn holds(&self, closure: &Spanned) -> bool {
        std::ptr::eq(self.form, closure) || self.value.is_some_and(|v| std::ptr::eq(v, closure))
    }
}

#[derive(Clone)]
struct Made {
    at: usize,
    span: Span,
    arms: Arms,
}

fn head(form: &Spanned) -> Option<&str> {
    form.as_list()?.first()?.as_symbol()
}

fn params(ps: &[Spanned]) -> Vec<&str> {
    ps.iter()
        .filter_map(|p| {
            let p = p.as_list().and_then(|l| l.first()).unwrap_or(p);
            let n = p.as_symbol()?;
            (!n.starts_with('&') && n != ".").then_some(n)
        })
        .collect()
}

fn closure(form: &Spanned) -> Option<(Vec<&str>, &[Spanned])> {
    let items = form.as_list()?;
    match head(form)? {
        "lambda" => {
            let ps = items.get(1).map_or_else(Vec::new, |p| {
                p.as_list()
                    .map_or_else(|| p.as_symbol().into_iter().collect(), params)
            });
            Some((ps, items.get(2..).unwrap_or(&[])))
        }
        h @ ("define" | "define-typed") => {
            let sig = items.get(1)?.as_list()?;
            let from = if h == "define-typed" { 3 } else { 2 };
            Some((
                params(&sig[1.min(sig.len())..]),
                items.get(from..).unwrap_or(&[]),
            ))
        }
        _ => None,
    }
}

fn function_name(form: &Spanned) -> Option<&Spanned> {
    match head(form)? {
        "define" | "define-typed" => form
            .as_list()?
            .get(1)?
            .as_list()?
            .first()
            .filter(|n| n.as_symbol().is_some()),
        _ => None,
    }
}

fn scope(form: &Spanned) -> Option<(Vec<&str>, &[Spanned])> {
    let items = form.as_list()?;
    let h = head(form)?;
    if !matches!(h, "let" | "let*" | "letrec") {
        return None;
    }
    let (label, rest) = match items.get(1) {
        Some(n) if n.as_symbol().is_some() && h == "let" => (n.as_symbol(), &items[2..]),
        _ => (None, &items[1..]),
    };
    let pairs = rest.first()?.as_list()?;
    let mut bound: Vec<&str> = pairs
        .iter()
        .filter_map(|b| {
            b.as_list()
                .map_or_else(|| b.as_symbol(), |p| p.first()?.as_symbol())
        })
        .collect();
    bound.extend(label);
    Some((bound, rest.get(1..).unwrap_or(&[])))
}

fn frames<'a>(form: &'a Spanned, out: &mut Vec<Frame<'a>>) {
    let Some(items) = form.as_list() else {
        return;
    };
    match head(form) {
        Some("quote" | "quasiquote") => return,
        Some("deftest") => {
            if let Some(parts) = blue_lang_syntax::test_form::test_parts(form) {
                out.push(Frame {
                    params: Vec::new(),
                    body: std::slice::from_ref(parts.body),
                });
            }
        }
        _ => {
            if let Some((params, body)) = closure(form).or_else(|| scope(form)) {
                out.push(Frame { params, body });
            }
        }
    }
    for item in items {
        frames(item, out);
    }
}

fn sequence(body: &[Spanned]) -> &[Spanned] {
    match body {
        [only] if head(only) == Some("begin") => only.as_list().map_or(body, |items| &items[1..]),
        _ => body,
    }
}

struct Place {
    direct: bool,
    lead: bool,
}

const INSIDE: Place = Place {
    direct: false,
    lead: false,
};

const FIRST: Place = Place {
    direct: false,
    lead: true,
};

impl Tree {
    fn defs<'a>(&self, form: &'a Spanned, place: &Place, arms: &Arms, out: &mut Vec<Def<'a>>) {
        let Some(items) = form.as_list() else {
            return;
        };
        if let Some(name) = function_name(form) {
            out.push(Def {
                name: name.as_symbol().unwrap_or_default(),
                name_span: name.span,
                form,
                at: self.at(form),
                value: None,
                direct: place.direct,
                lead: place.lead,
                set: false,
                arms: arms.clone(),
                loops: Vec::new(),
            });
            return;
        }
        if closure(form).is_some() || scope(form).is_some() {
            return;
        }
        match head(form) {
            Some("quote" | "quasiquote" | "deftest") => {}
            Some(h @ ("define" | "define-typed" | "set!")) => {
                if let Some(name) = items.get(1).filter(|n| n.as_symbol().is_some()) {
                    out.push(Def {
                        name: name.as_symbol().unwrap_or_default(),
                        name_span: name.span,
                        form,
                        at: self.at(form),
                        value: items.get(2),
                        direct: place.direct && h != "set!",
                        lead: place.lead,
                        set: h == "set!",
                        arms: arms.clone(),
                        loops: Vec::new(),
                    });
                }
                for item in items.get(2..).unwrap_or(&[]) {
                    self.defs(item, &INSIDE, arms, out);
                }
            }
            Some("while") => {
                let from = out.len();
                for item in &items[1..] {
                    self.defs(item, &INSIDE, arms, out);
                }
                let range = self.at(form);
                for d in &mut out[from..] {
                    d.loops.push(range);
                }
            }
            Some("begin") => {
                let within = Place {
                    direct: false,
                    lead: place.lead,
                };
                for item in &items[1..] {
                    self.defs(item, &within, arms, out);
                }
            }
            Some("if") => {
                for (k, item) in items.iter().enumerate().skip(1) {
                    if k == 1 {
                        self.defs(item, &INSIDE, arms, out);
                    } else {
                        self.defs(item, &FIRST, &self.arm(arms, form, k), out);
                    }
                }
            }
            Some("cond") => {
                for (k, clause) in items.iter().enumerate().skip(1) {
                    let at = self.arm(arms, form, k);
                    match clause.as_list() {
                        Some([test, body @ ..]) => {
                            self.defs(test, &INSIDE, &at, out);
                            for item in body {
                                self.defs(item, &FIRST, &at, out);
                            }
                        }
                        _ => self.defs(clause, &INSIDE, &at, out),
                    }
                }
            }
            Some("try") => {
                for item in &items[1..] {
                    if !matches!(head(item), Some("catch" | "finally")) {
                        self.defs(item, &INSIDE, arms, out);
                    }
                }
            }
            _ => {
                for item in items {
                    self.defs(item, &INSIDE, arms, out);
                }
            }
        }
    }

    fn sequence_defs<'a>(&self, body: &'a [Spanned]) -> Vec<Def<'a>> {
        let top = Place {
            direct: true,
            lead: true,
        };
        let mut found = Vec::new();
        for form in sequence(body) {
            self.defs(form, &top, &Vec::new(), &mut found);
        }
        found
    }
}

#[derive(Clone)]
struct Local<'a> {
    defs: Vec<Def<'a>>,
    depth: usize,
    made: Option<(&'a Spanned, usize, Arms)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Inner,
    Unsure,
    Outer,
}

impl<'a> Local<'a> {
    fn of(tree: &Tree, body: &'a [Spanned], name: &str, depth: usize) -> Option<Self> {
        let mut defs = tree.sequence_defs(body);
        defs.retain(|d| d.name == name && !d.set);
        (!defs.is_empty()).then_some(Self {
            defs,
            depth,
            made: None,
        })
    }

    fn through(&self, closure: &'a Spanned, at: usize, arms: &Arms) -> Self {
        Self {
            made: self
                .made
                .clone()
                .or_else(|| Some((closure, at, arms.clone()))),
            ..self.clone()
        }
    }

    fn sees(&self, at: usize, arms: &Arms) -> Seen {
        match &self.made {
            None => {
                let here = arms.get(self.depth..).unwrap_or(&[]);
                if self.defs.iter().any(|d| d.dominates(at, here)) {
                    Seen::Inner
                } else if self.defs.iter().any(|d| d.before(at, here)) {
                    Seen::Unsure
                } else {
                    Seen::Outer
                }
            }
            Some((closure, made, arms)) => {
                let here = arms.get(self.depth..).unwrap_or(&[]);
                if self
                    .defs
                    .iter()
                    .any(|d| d.holds(closure) || d.dominates(*made, here))
                {
                    Seen::Inner
                } else if self.defs.iter().any(|d| !exclusive(&d.arms, here)) {
                    Seen::Unsure
                } else {
                    Seen::Outer
                }
            }
        }
    }
}

fn standing(locals: &[Local], at: usize, arms: &Arms) -> Seen {
    let mut seen = Seen::Outer;
    for local in locals {
        match local.sees(at, arms) {
            Seen::Inner => return Seen::Inner,
            Seen::Unsure => seen = Seen::Unsure,
            Seen::Outer => {}
        }
    }
    seen
}

struct Reads<'t> {
    tree: &'t Tree,
    spans: Vec<(Span, usize)>,
    closed: Vec<Made>,
    opaque: bool,
}

impl<'t> Reads<'t> {
    fn new(tree: &'t Tree) -> Self {
        Self {
            tree,
            spans: Vec::new(),
            closed: Vec::new(),
            opaque: false,
        }
    }

    fn within<'a>(
        &self,
        locals: &[Local<'a>],
        body: &'a [Spanned],
        name: &str,
        depth: usize,
    ) -> Vec<Local<'a>> {
        let mut inner = locals.to_vec();
        inner.extend(Local::of(self.tree, body, name, depth));
        inner
    }

    fn of<'a>(
        &mut self,
        form: &'a Spanned,
        name: &str,
        made: Option<&Made>,
        arms: &Arms,
        locals: &[Local<'a>],
    ) {
        match &form.form {
            SpannedForm::Atom(Atom::Symbol(n)) if n.as_str() == name => {
                let at = self.tree.at(form).0;
                let seen = standing(locals, at, arms);
                if seen == Seen::Inner {
                    return;
                }
                if seen == Seen::Outer {
                    self.spans.push((form.span, at));
                } else {
                    self.opaque = true;
                }
                if let Some(m) = made {
                    self.closed.push(m.clone());
                }
            }
            SpannedForm::Quote(_) => {}
            SpannedForm::Quasiquote(_)
            | SpannedForm::Unquote(_)
            | SpannedForm::UnquoteSplice(_) => {
                self.opaque |= mentions(form, name);
            }
            SpannedForm::List(items) if !items.is_empty() => {
                self.list(form, items, name, made, arms, locals);
            }
            _ => {}
        }
    }

    fn all<'a>(
        &mut self,
        forms: &'a [Spanned],
        name: &str,
        made: Option<&Made>,
        arms: &Arms,
        locals: &[Local<'a>],
    ) {
        for f in forms {
            self.of(f, name, made, arms, locals);
        }
    }

    fn list<'a>(
        &mut self,
        form: &'a Spanned,
        items: &'a [Spanned],
        name: &str,
        made: Option<&Made>,
        arms: &Arms,
        locals: &[Local<'a>],
    ) {
        if let Some((params, body)) = closure(form) {
            if !params.contains(&name) {
                let at = self.tree.at(form).0;
                let here = Made {
                    at,
                    span: form.span,
                    arms: arms.clone(),
                };
                let through: Vec<Local<'a>> =
                    locals.iter().map(|l| l.through(form, at, arms)).collect();
                let inner = self.within(&through, body, name, arms.len());
                self.all(body, name, Some(made.unwrap_or(&here)), arms, &inner);
            }
            return;
        }
        match head(form) {
            Some("quote") => {}
            Some("quasiquote") => self.opaque |= mentions(form, name),
            Some(h @ ("define" | "define-typed" | "set!")) => {
                if let Some(t) = items
                    .get(1)
                    .filter(|t| h == "set!" && t.as_symbol() == Some(name))
                {
                    self.opaque |= standing(locals, self.tree.at(t).0, arms) != Seen::Inner;
                }
                self.all(&items[2.min(items.len())..], name, made, arms, locals);
            }
            Some(h @ ("let" | "let*" | "letrec")) => {
                self.binding(h, &items[1..], name, made, arms, locals);
            }
            Some("if") => {
                for (k, item) in items.iter().enumerate().skip(1) {
                    let at = if k == 1 {
                        arms.clone()
                    } else {
                        self.tree.arm(arms, form, k)
                    };
                    self.of(item, name, made, &at, locals);
                }
            }
            Some("cond") => {
                for (k, item) in items.iter().enumerate().skip(1) {
                    let at = self.tree.arm(arms, form, k);
                    self.of(item, name, made, &at, locals);
                }
            }
            Some("try") => {
                for item in &items[1..] {
                    match (head(item), item.as_list()) {
                        (Some("catch"), Some(clause)) => {
                            let binder = clause.get(1).is_some_and(|b| {
                                b.as_symbol() == Some(name)
                                    || b.as_list()
                                        .and_then(|l| l.first())
                                        .is_some_and(|s| s.as_symbol() == Some(name))
                            });
                            if !binder {
                                let handler = clause.get(2..).unwrap_or(&[]);
                                let inner = self.within(locals, handler, name, arms.len());
                                self.all(handler, name, made, arms, &inner);
                            }
                        }
                        (Some("finally"), Some(clause)) => {
                            self.all(&clause[1..], name, made, arms, locals);
                        }
                        _ => self.of(item, name, made, arms, locals),
                    }
                }
            }
            _ => self.all(items, name, made, arms, locals),
        }
    }

    fn binding<'a>(
        &mut self,
        head: &str,
        args: &'a [Spanned],
        name: &str,
        made: Option<&Made>,
        arms: &Arms,
        locals: &[Local<'a>],
    ) {
        let (label, rest) = match args.first() {
            Some(n) if n.as_symbol().is_some() && head == "let" => (n.as_symbol(), &args[1..]),
            _ => (None, args),
        };
        let Some(pairs) = rest.first().and_then(Spanned::as_list) else {
            self.opaque |= args.iter().any(|a| mentions(a, name));
            return;
        };
        let bound: Vec<(&str, Option<&Spanned>)> = pairs
            .iter()
            .filter_map(|b| match b.as_list() {
                Some(pair) => Some((pair.first()?.as_symbol()?, pair.get(1))),
                None => b.as_symbol().map(|n| (n, None)),
            })
            .collect();
        let body = rest.get(1..).unwrap_or(&[]);
        let shadows = label == Some(name) || bound.iter().any(|(n, _)| *n == name);
        match head {
            "let" => {
                for (_, init) in &bound {
                    if let Some(e) = init {
                        self.of(e, name, made, arms, locals);
                    }
                }
            }
            "let*" => {
                for (n, init) in &bound {
                    if let Some(e) = init {
                        self.of(e, name, made, arms, locals);
                    }
                    if *n == name {
                        return;
                    }
                }
            }
            _ => {
                if !shadows {
                    for (_, init) in &bound {
                        if let Some(e) = init {
                            self.of(e, name, made, arms, locals);
                        }
                    }
                }
            }
        }
        if !shadows {
            let inner = self.within(locals, body, name, arms.len());
            self.all(body, name, made, arms, &inner);
        }
    }
}

fn mentions(form: &Spanned, name: &str) -> bool {
    match &form.form {
        SpannedForm::Atom(Atom::Symbol(n)) => n.as_str() == name,
        SpannedForm::List(items) => items.iter().any(|i| mentions(i, name)),
        SpannedForm::Quote(inner)
        | SpannedForm::Quasiquote(inner)
        | SpannedForm::Unquote(inner)
        | SpannedForm::UnquoteSplice(inner) => mentions(inner, name),
        _ => false,
    }
}

impl Frame<'_> {
    fn diagnostics(&self, tree: &Tree, text: &str) -> Vec<Diagnostic> {
        let seq = sequence(self.body);
        let all = tree.sequence_defs(self.body);
        let mut names: Vec<&str> = all.iter().map(|d| d.name).collect();
        names.sort_unstable();
        names.dedup();
        let mut out = Vec::new();
        for name in names {
            let param = self.params.contains(&name);
            let own: Vec<&Def> = all.iter().filter(|d| d.name == name).collect();
            let skip = usize::from(!param && !own.first().is_some_and(|d| d.set));
            let rebinds = &own[skip.min(own.len())..];
            let mut reads = Reads::new(tree);
            reads.all(seq, name, None, &Vec::new(), &[]);
            let hit = rebinds.iter().find_map(|d| {
                reads
                    .closed
                    .iter()
                    .find(|c| d.after(c))
                    .map(|c| (*d, c.span))
            });
            let Some((rebind, made)) = hit else {
                continue;
            };
            let d = Diagnostic::new(
                Code::B0102,
                format!(
                    "`{name}` is defined again after a closure reads it, so the closure's `{name}` changes under it"
                ),
                rebind.name_span,
            )
            .with_related(made, format!("this closure reads `{name}`"));
            out.push(match cell_fix(name, param, &own, &reads, seq, text) {
                Some(fix) => d
                    .with_help(format!(
                        "hold it in a cell: `{name} = cell(…)`, `cell_get({name})` where it is read, `cell_put({name}, …)` where it changes; `blue check --fix` writes it"
                    ))
                    .with_fix(fix),
                None => d.with_help(format!(
                    "hold it in a cell by hand: `{name} = cell(…)` once, `cell_get({name})` where it is read, `cell_put({name}, …)` where it changes"
                )),
            });
        }
        out
    }
}

fn cell_fix(
    name: &str,
    param: bool,
    own: &[&Def],
    reads: &Reads,
    seq: &[Spanned],
    text: &str,
) -> Option<Fix> {
    if param || reads.opaque || own.iter().any(|d| d.set || !d.direct) {
        return None;
    }
    let (first, rebinds) = own.split_first()?;
    let (first_value, _, _) = first.assigned(text)?;
    if reads.spans.iter().any(|(_, at)| *at <= first.at.1)
        || seq
            .last()
            .is_some_and(|last| own.iter().any(|d| std::ptr::eq(d.form, last)))
    {
        return None;
    }
    let slice = |s: Span| text.get(s.start..s.end);
    let held = slice(first_value.span)?;
    let mut edits = vec![Edit {
        home: crate::Home::Source,
        span: first_value.span,
        original: held.to_string(),
        replacement: format!("cell({held})"),
    }];
    for d in rebinds {
        let (value, lead, written) = d.assigned(text)?;
        edits.push(Edit {
            home: crate::Home::Source,
            span: lead,
            original: written.to_string(),
            replacement: format!("cell_put({name}, "),
        });
        edits.push(Edit {
            home: crate::Home::Source,
            span: Span::new(value.span.end, value.span.end),
            original: String::new(),
            replacement: ")".to_string(),
        });
    }
    for (s, _) in &reads.spans {
        if slice(*s)? != name {
            return None;
        }
        edits.push(Edit {
            home: crate::Home::Source,
            span: *s,
            original: name.to_string(),
            replacement: format!("cell_get({name})"),
        });
    }
    Some(Fix {
        then: crate::Then::Nothing,
        claim: crate::Claim::Open,
        message: format!("hold `{name}` in a cell"),
        edits,
        applicability: Applicability::MachineApplicable,
    })
}
