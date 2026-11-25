use tatara_lisp::{Atom, Span, Spanned, SpannedForm};

use crate::{Applicability, Code, Diagnostic, Edit, Fix};

#[must_use]
pub fn captured(forms: &[Spanned], is_entry: &dyn Fn(usize) -> bool, text: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, form) in forms.iter().enumerate().filter(|(i, _)| is_entry(*i)) {
        let mut found = Vec::new();
        frames(form, &mut found);
        for frame in found {
            out.extend(frame.diagnostics(text).into_iter().map(|d| d.at_top_level(i)));
        }
    }
    out
}

type Arms = Vec<(usize, usize)>;

fn exclusive(a: &Arms, b: &Arms) -> bool {
    a.iter()
        .zip(b)
        .find(|(x, y)| x != y)
        .is_some_and(|(x, y)| x.0 == y.0)
}

fn arm(arms: &Arms, at: &Spanned, which: usize) -> Arms {
    let mut inner = arms.clone();
    inner.push((at.span.start, which));
    inner
}

struct Frame<'a> {
    params: Vec<&'a str>,
    body: &'a [Spanned],
}

struct Def<'a> {
    name: &'a str,
    name_span: Span,
    form: &'a Spanned,
    value: Option<&'a Spanned>,
    direct: bool,
    set: bool,
    arms: Arms,
}

struct Made {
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
        .filter_map(|b| b.as_list().map_or_else(|| b.as_symbol(), |p| p.first()?.as_symbol()))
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

fn defs<'a>(form: &'a Spanned, direct: bool, arms: &Arms, out: &mut Vec<Def<'a>>) {
    let Some(items) = form.as_list() else {
        return;
    };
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
                    value: items.get(2),
                    direct: direct && h != "set!",
                    set: h == "set!",
                    arms: arms.clone(),
                });
            }
            for item in items.get(2..).unwrap_or(&[]) {
                defs(item, false, arms, out);
            }
        }
        Some("if") => {
            for (k, item) in items.iter().enumerate().skip(1) {
                let at = if k == 1 { arms.clone() } else { arm(arms, form, k) };
                defs(item, false, &at, out);
            }
        }
        Some("cond") => {
            for (k, item) in items.iter().enumerate().skip(1) {
                defs(item, false, &arm(arms, form, k), out);
            }
        }
        Some("try") => {
            for item in &items[1..] {
                if !matches!(head(item), Some("catch" | "finally")) {
                    defs(item, false, arms, out);
                }
            }
        }
        _ => {
            for item in items {
                defs(item, false, arms, out);
            }
        }
    }
}

fn binds(params: &[&str], body: &[Spanned], name: &str) -> bool {
    if params.contains(&name) {
        return true;
    }
    let mut inner = Vec::new();
    for f in sequence(body) {
        defs(f, true, &Vec::new(), &mut inner);
    }
    inner.iter().any(|d| d.name == name && !d.set)
}

#[derive(Default)]
struct Reads {
    spans: Vec<Span>,
    closed: Vec<Made>,
    opaque: bool,
}

impl Reads {
    fn of(&mut self, form: &Spanned, name: &str, made: Option<&Made>, arms: &Arms) {
        match &form.form {
            SpannedForm::Atom(Atom::Symbol(n)) if n.as_str() == name => {
                self.spans.push(form.span);
                if let Some(m) = made {
                    self.closed.push(Made {
                        span: m.span,
                        arms: m.arms.clone(),
                    });
                }
            }
            SpannedForm::Quote(_) => {}
            SpannedForm::Quasiquote(_) | SpannedForm::Unquote(_) | SpannedForm::UnquoteSplice(_) => {
                self.opaque |= mentions(form, name);
            }
            SpannedForm::List(items) if !items.is_empty() => {
                self.list(form, items, name, made, arms);
            }
            _ => {}
        }
    }

    fn all(&mut self, forms: &[Spanned], name: &str, made: Option<&Made>, arms: &Arms) {
        for f in forms {
            self.of(f, name, made, arms);
        }
    }

    fn list(
        &mut self,
        form: &Spanned,
        items: &[Spanned],
        name: &str,
        made: Option<&Made>,
        arms: &Arms,
    ) {
        if let Some((params, body)) = closure(form) {
            if !binds(&params, body, name) {
                let here = Made {
                    span: form.span,
                    arms: arms.clone(),
                };
                self.all(body, name, Some(made.unwrap_or(&here)), arms);
            }
            return;
        }
        match head(form) {
            Some("quote") => {}
            Some("quasiquote") => self.opaque |= mentions(form, name),
            Some("define" | "define-typed" | "set!") => {
                self.all(&items[2.min(items.len())..], name, made, arms);
            }
            Some(h @ ("let" | "let*" | "letrec")) => {
                self.binding(h, &items[1..], name, made, arms);
            }
            Some("if") => {
                for (k, item) in items.iter().enumerate().skip(1) {
                    let at = if k == 1 { arms.clone() } else { arm(arms, form, k) };
                    self.of(item, name, made, &at);
                }
            }
            Some("cond") => {
                for (k, item) in items.iter().enumerate().skip(1) {
                    self.of(item, name, made, &arm(arms, form, k));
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
                                self.all(clause.get(2..).unwrap_or(&[]), name, made, arms);
                            }
                        }
                        (Some("finally"), Some(clause)) => {
                            self.all(&clause[1..], name, made, arms);
                        }
                        _ => self.of(item, name, made, arms),
                    }
                }
            }
            _ => self.all(items, name, made, arms),
        }
    }

    fn binding(
        &mut self,
        head: &str,
        args: &[Spanned],
        name: &str,
        made: Option<&Made>,
        arms: &Arms,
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
        let shadows = label == Some(name)
            || bound.iter().any(|(n, _)| *n == name)
            || binds(&[], body, name);
        match head {
            "let" => {
                for (_, init) in &bound {
                    if let Some(e) = init {
                        self.of(e, name, made, arms);
                    }
                }
            }
            "let*" => {
                for (n, init) in &bound {
                    if let Some(e) = init {
                        self.of(e, name, made, arms);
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
                            self.of(e, name, made, arms);
                        }
                    }
                }
            }
        }
        if !shadows {
            self.all(body, name, made, arms);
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
    fn diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        let seq = sequence(self.body);
        let mut all = Vec::new();
        for f in seq {
            defs(f, true, &Vec::new(), &mut all);
        }
        let mut names: Vec<&str> = all.iter().map(|d| d.name).collect();
        names.sort_unstable();
        names.dedup();
        let mut out = Vec::new();
        for name in names {
            let param = self.params.contains(&name);
            let own: Vec<&Def> = all.iter().filter(|d| d.name == name).collect();
            let skip = usize::from(!param && !own.first().is_some_and(|d| d.set));
            let rebinds = &own[skip.min(own.len())..];
            let mut reads = Reads::default();
            reads.all(seq, name, None, &Vec::new());
            let hit = rebinds.iter().find_map(|d| {
                reads
                    .closed
                    .iter()
                    .find(|c| c.span.start < d.form.span.end && !exclusive(&c.arms, &d.arms))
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
    let first_value = first.value?;
    if first_value.span.end != first.form.span.end
        || reads.spans.iter().any(|s| s.start < first.form.span.end)
        || seq
            .last()
            .is_some_and(|last| own.iter().any(|d| std::ptr::eq(d.form, last)))
    {
        return None;
    }
    let slice = |s: Span| text.get(s.start..s.end);
    let held = slice(first_value.span)?;
    let mut edits = vec![Edit {
        span: first_value.span,
        original: held.to_string(),
        replacement: format!("cell({held})"),
    }];
    for d in rebinds {
        let value = d.value?;
        let lead = Span::new(d.form.span.start, value.span.start);
        let written = slice(lead)?;
        if value.span.end != d.form.span.end || written.strip_prefix(name)?.trim() != "=" {
            return None;
        }
        edits.push(Edit {
            span: lead,
            original: written.to_string(),
            replacement: format!("cell_put({name}, "),
        });
        edits.push(Edit {
            span: Span::new(value.span.end, value.span.end),
            original: String::new(),
            replacement: ")".to_string(),
        });
    }
    for s in &reads.spans {
        if slice(*s)? != name {
            return None;
        }
        edits.push(Edit {
            span: *s,
            original: name.to_string(),
            replacement: format!("cell_get({name})"),
        });
    }
    Some(Fix {
        message: format!("hold `{name}` in a cell"),
        edits,
        applicability: Applicability::MachineApplicable,
    })
}
