use std::collections::BTreeSet;

use tatara_lisp::{Atom, Spanned, SpannedForm};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Construct {
    Word(&'static str),
    FunctionEquality,
    CallThroughValue,
    FunctionAsValue,
    HostEffect,
}

impl Construct {
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Construct::Word(w) => format!("`{w}`"),
            Construct::FunctionEquality => "a comparison of function values".into(),
            Construct::CallThroughValue => {
                "a call through a value (a local function, a macro, a renamed word)".into()
            }
            Construct::FunctionAsValue => {
                "a function passed as a value (a lambda, or a definition's name as an argument)"
                    .into()
            }
            Construct::HostEffect => "a host effect (a word a capability grants)".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Disagrees {
        gap: &'static str,
        row: &'static str,
    },
    Slower {
        measured: &'static str,
    },
    Unreplayable {
        why: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub construct: Construct,
    pub reason: Reason,
}

const fn disagrees(construct: Construct, gap: &'static str, row: &'static str) -> Rule {
    Rule {
        construct,
        reason: Reason::Disagrees { gap, row },
    }
}

pub const TABLE: &[Rule] = &[
    disagrees(Construct::Word("dolist"), "G19", "lisp.dolist"),
    disagrees(Construct::Word("doseq"), "G19", "lisp.doseq"),
    disagrees(Construct::Word("dotimes"), "G19", "lisp.dotimes"),
    disagrees(Construct::Word("provide"), "G19", "lisp.provide"),
    disagrees(Construct::Word("require"), "G19", "lisp.require"),
    disagrees(Construct::Word("defcommand"), "G19", "lisp.defcommand"),
    disagrees(Construct::Word("defquery"), "G19", "lisp.defquery"),
    disagrees(Construct::CallThroughValue, "G19", "fn.arity"),
    disagrees(Construct::CallThroughValue, "G19", "fn.rest.too_few"),
    disagrees(Construct::CallThroughValue, "G19", "check.waiver.runs"),
    Rule {
        construct: Construct::HostEffect,
        reason: Reason::Unreplayable {
            why: "an error on the vm carries no place or stack, and a run that reached the host cannot run again on the walker to place it",
        },
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    Vm,
    Walker,
}

impl Ran {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Ran::Vm => "vm",
            Ran::Walker => "walker",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Door {
    pub ran: Ran,
    pub why: String,
    pub constructs: Vec<String>,
}

impl Door {
    #[must_use]
    pub fn chosen(ran: Ran, why: impl Into<String>) -> Self {
        Door {
            ran,
            why: why.into(),
            constructs: Vec::new(),
        }
    }

    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "format": "blue-door",
            "version": 1,
            "door": self.ran.name(),
            "why": self.why,
            "constructs": self.constructs,
        })
    }
}

#[must_use]
pub fn choose(forms: &[Spanned], bound: &dyn Fn(&str) -> bool) -> Door {
    let used = constructs(forms, bound);
    let hit = |disagreeing: bool| {
        TABLE.iter().find(|r| {
            matches!(r.reason, Reason::Disagrees { .. }) == disagreeing
                && used.contains(&r.construct)
        })
    };
    let names = used.iter().map(|c| c.label()).collect();
    match hit(true).or_else(|| hit(false)) {
        None => Door {
            ran: Ran::Vm,
            why: "every construct the program uses is agreed by the conformance columns".into(),
            constructs: names,
        },
        Some(rule) => Door {
            ran: Ran::Walker,
            why: match rule.reason {
                Reason::Disagrees { gap, row } => format!(
                    "it uses {}, where the vm column disagrees ({gap}, row {row})",
                    rule.construct.label()
                ),
                Reason::Slower { measured } => format!(
                    "it uses {}, which the vm runs slower ({measured})",
                    rule.construct.label()
                ),
                Reason::Unreplayable { why } => {
                    format!("it uses {}: {why}", rule.construct.label())
                }
            },
            constructs: names,
        },
    }
}

thread_local! {
    static WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many programs [`constructs`] has walked on this thread.
#[must_use]
pub fn walks() -> usize {
    WALKS.with(std::cell::Cell::get)
}

/// [`choose`], kept with the program `identity` names: the door, and every
/// name the walk asked `bound` about with its answer. A recall asks those
/// names again and takes the kept door only when every answer is the same.
#[must_use]
pub fn choose_kept(
    forms: &[Spanned],
    bound: &dyn Fn(&str) -> bool,
    identity: Option<&[u8; 32]>,
) -> Door {
    let Some(identity) = identity else {
        return choose(forms, bound);
    };
    let fresh = std::cell::Cell::new(None);
    let kept = crate::program_cache::derived(identity, "door", || {
        let asked = std::cell::RefCell::new(std::collections::BTreeMap::new());
        let door = choose(forms, &|n| {
            let answer = bound(n);
            asked.borrow_mut().insert(n.to_string(), answer);
            answer
        });
        let bytes = encode(&door, &asked.into_inner());
        fresh.set(Some(door));
        bytes
    });
    if let Some(door) = fresh.take() {
        return door;
    }
    decode(&kept)
        .filter(|(_, asked)| asked.iter().all(|(n, answer)| bound(n) == *answer))
        .map_or_else(|| choose(forms, bound), |(door, _)| door)
}

fn encode(door: &Door, asked: &std::collections::BTreeMap<String, bool>) -> Vec<u8> {
    serde_json::json!({
        "ran": matches!(door.ran, Ran::Vm),
        "why": door.why,
        "constructs": door.constructs,
        "asked": asked,
    })
    .to_string()
    .into_bytes()
}

fn decode(bytes: &[u8]) -> Option<(Door, std::collections::BTreeMap<String, bool>)> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let door = Door {
        ran: if v.get("ran")?.as_bool()? {
            Ran::Vm
        } else {
            Ran::Walker
        },
        why: v.get("why")?.as_str()?.to_string(),
        constructs: serde_json::from_value(v.get("constructs")?.clone()).ok()?,
    };
    let asked = serde_json::from_value(v.get("asked")?.clone()).ok()?;
    Some((door, asked))
}

#[must_use]
pub fn constructs(forms: &[Spanned], bound: &dyn Fn(&str) -> bool) -> BTreeSet<Construct> {
    WALKS.with(|w| w.set(w.get() + 1));
    let functions: BTreeSet<String> = forms.iter().filter_map(defined_function).collect();
    let globals: BTreeSet<String> = forms.iter().filter_map(defined_name).collect();
    let mut walk = Walk {
        functions: &functions,
        globals: &globals,
        bound,
        found: BTreeSet::new(),
    };
    for form in forms {
        walk.top(form);
    }
    walk.found
}

fn symbol(s: &Spanned) -> Option<&str> {
    match &s.form {
        SpannedForm::Atom(Atom::Symbol(n)) => Some(n),
        _ => None,
    }
}

fn list(s: &Spanned) -> Option<&[Spanned]> {
    match &s.form {
        SpannedForm::List(items) => Some(items),
        _ => None,
    }
}

fn is_lambda(s: &Spanned) -> bool {
    list(s)
        .and_then(|l| l.first())
        .and_then(symbol)
        .is_some_and(|h| h == "lambda")
}

fn defined_function(form: &Spanned) -> Option<String> {
    let items = list(form)?;
    if items.first().and_then(symbol)? != "define" {
        return None;
    }
    match items.get(1).map(|s| &s.form) {
        Some(SpannedForm::List(sig)) => sig.first().and_then(symbol).map(str::to_string),
        Some(SpannedForm::Atom(Atom::Symbol(n))) if items.get(2).is_some_and(is_lambda) => {
            Some(n.clone())
        }
        _ => None,
    }
}

/// The top-level definitions whose body calls the definition itself at two
/// or more places: the shape of overlapping subproblems, where one call's
/// result answers another call's, so the call memo turns repeated work into
/// lookups. Each entry is the form's index and the defined name.
///
/// ```
/// use blue_lang_runtime::door::overlapping;
/// let forms = tatara_lisp::read_spanned(
///     "(define (fib n) (if (< n 2) n (+ (fib (- n 1)) (fib (- n 2))))) \
///      (define (count n) (if (= n 0) 0 (count (- n 1))))",
/// )
/// .unwrap();
/// assert_eq!(overlapping(&forms), vec![(0, "fib".to_string())]);
/// ```
#[must_use]
pub fn overlapping(forms: &[Spanned]) -> Vec<(usize, String)> {
    forms
        .iter()
        .enumerate()
        .filter_map(|(i, form)| {
            let name = defined_function(form)?;
            let items = list(form)?;
            let body = match items.get(1).map(|s| &s.form) {
                Some(SpannedForm::List(_)) => items.get(2..)?,
                _ => list(items.get(2)?)?.get(2..)?,
            };
            let calls: usize = body.iter().map(|f| self_calls(f, &name)).sum();
            (calls >= 2).then_some((i, name))
        })
        .collect()
}

fn self_calls(form: &Spanned, name: &str) -> usize {
    let Some(items) = list(form) else {
        return 0;
    };
    let here = usize::from(items.first().and_then(symbol) == Some(name));
    here + items.iter().map(|f| self_calls(f, name)).sum::<usize>()
}

fn defined_name(form: &Spanned) -> Option<String> {
    let items = list(form)?;
    if items.first().and_then(symbol)? != "define" {
        return None;
    }
    match items.get(1).map(|s| &s.form) {
        Some(SpannedForm::List(sig)) => sig.first().and_then(symbol).map(str::to_string),
        Some(SpannedForm::Atom(Atom::Symbol(n))) => Some(n.clone()),
        _ => None,
    }
}

struct Walk<'a> {
    functions: &'a BTreeSet<String>,
    globals: &'a BTreeSet<String>,
    bound: &'a dyn Fn(&str) -> bool,
    found: BTreeSet<Construct>,
}

type Text = fn(
    &[tatara_lisp_eval::Value],
    tatara_lisp::Span,
) -> Result<String, tatara_lisp_eval::EvalError>;

pub struct Word {
    pub name: &'static str,
    pub arity: tatara_lisp_eval::ffi::Arity,
    pub stream: Stream,
    pub flush: bool,
    pub text: Text,
}

fn exactly(
    a: &[tatara_lisp_eval::Value],
    span: tatara_lisp::Span,
) -> Result<String, tatara_lisp_eval::EvalError> {
    crate::stdlib::as_str(&a[0], span)
}

fn shown(
    a: &[tatara_lisp_eval::Value],
    _: tatara_lisp::Span,
) -> Result<String, tatara_lisp_eval::EvalError> {
    Ok(a[0].to_string())
}

fn line(
    a: &[tatara_lisp_eval::Value],
    _: tatara_lisp::Span,
) -> Result<String, tatara_lisp_eval::EvalError> {
    Ok(format!("{}\n", a[0]))
}

fn spaced(
    a: &[tatara_lisp_eval::Value],
    _: tatara_lisp::Span,
) -> Result<String, tatara_lisp_eval::EvalError> {
    let words: Vec<String> = a.iter().map(ToString::to_string).collect();
    Ok(format!("{}\n", words.join(" ")))
}

fn blank(
    _: &[tatara_lisp_eval::Value],
    _: tatara_lisp::Span,
) -> Result<String, tatara_lisp_eval::EvalError> {
    Ok("\n".to_string())
}

pub const OUTPUT: &[Word] = &[
    Word {
        name: "write_stdout",
        arity: tatara_lisp_eval::ffi::Arity::Exact(1),
        stream: Stream::Stdout,
        flush: true,
        text: exactly,
    },
    Word {
        name: "write_stderr",
        arity: tatara_lisp_eval::ffi::Arity::Exact(1),
        stream: Stream::Stderr,
        flush: true,
        text: exactly,
    },
    Word {
        name: "println",
        arity: tatara_lisp_eval::ffi::Arity::Any,
        stream: Stream::Stdout,
        flush: false,
        text: spaced,
    },
    Word {
        name: "print",
        arity: tatara_lisp_eval::ffi::Arity::Exact(1),
        stream: Stream::Stdout,
        flush: false,
        text: line,
    },
    Word {
        name: "display",
        arity: tatara_lisp_eval::ffi::Arity::Exact(1),
        stream: Stream::Stdout,
        flush: false,
        text: shown,
    },
    Word {
        name: "newline",
        arity: tatara_lisp_eval::ffi::Arity::Exact(0),
        stream: Stream::Stdout,
        flush: false,
        text: blank,
    },
];

const EQUALITY: &[&str] = &["equal?", "not=", "eq?", "eqv?", "=", "=="];

impl Walk<'_> {
    fn top(&mut self, form: &Spanned) {
        if let Some(items) = list(form) {
            if items.first().and_then(symbol) == Some("define") {
                match items.get(1).map(|s| &s.form) {
                    Some(SpannedForm::List(sig)) => {
                        let locals = params(&sig[1.min(sig.len())..]);
                        self.body(&items[2..], locals);
                        return;
                    }
                    Some(SpannedForm::Atom(Atom::Symbol(_))) => {
                        if let Some(value) = items.get(2) {
                            if is_lambda(value) {
                                self.lambda(value, &BTreeSet::new());
                            } else {
                                self.expr(value, &BTreeSet::new());
                            }
                        }
                        return;
                    }
                    _ => {}
                }
            }
        }
        self.expr(form, &BTreeSet::new());
    }

    fn lambda(&mut self, form: &Spanned, outer: &BTreeSet<String>) {
        let Some(items) = list(form) else { return };
        let mut locals = outer.clone();
        if let Some(ps) = items.get(1).and_then(list) {
            locals.extend(params(ps));
        } else if let Some(p) = items.get(1).and_then(symbol) {
            locals.insert(p.to_string());
        }
        self.body(items.get(2..).unwrap_or(&[]), locals);
    }

    fn body(&mut self, forms: &[Spanned], mut locals: BTreeSet<String>) {
        for f in forms {
            collect_local_defines(f, &mut locals);
        }
        for f in forms {
            self.expr(f, &locals);
        }
    }

    fn value_position(&mut self, arg: &Spanned, locals: &BTreeSet<String>) {
        if is_lambda(arg) {
            self.found.insert(Construct::FunctionAsValue);
        }
        self.expr(arg, locals);
    }

    fn is_function_value(&self, arg: &Spanned, locals: &BTreeSet<String>) -> bool {
        is_lambda(arg)
            || symbol(arg).is_some_and(|n| !locals.contains(n) && self.functions.contains(n))
    }

    fn expr(&mut self, form: &Spanned, locals: &BTreeSet<String>) {
        match &form.form {
            SpannedForm::Atom(Atom::Symbol(n)) => {
                if !locals.contains(n) && self.functions.contains(n) {
                    self.found.insert(Construct::FunctionAsValue);
                }
            }
            SpannedForm::List(items) => self.call(items, locals),
            SpannedForm::Quasiquote(inner) => self.quasi(inner, locals),
            _ => {}
        }
    }

    fn quasi(&mut self, form: &Spanned, locals: &BTreeSet<String>) {
        match &form.form {
            SpannedForm::Unquote(inner) | SpannedForm::UnquoteSplice(inner) => {
                self.expr(inner, locals);
            }
            SpannedForm::List(items) => {
                for i in items {
                    self.quasi(i, locals);
                }
            }
            _ => {}
        }
    }

    fn call(&mut self, items: &[Spanned], locals: &BTreeSet<String>) {
        let Some(head) = items.first() else { return };
        let Some(name) = symbol(head) else {
            self.found.insert(Construct::CallThroughValue);
            for i in items {
                self.expr(i, locals);
            }
            return;
        };
        let args = &items[1..];
        let word = name_of(name);
        if !locals.contains(name)
            && !self.functions.contains(name)
            && blue_lang_waku::Capability::host_effects()
                .into_iter()
                .any(|c| c.grants(word))
        {
            self.found.insert(Construct::HostEffect);
        }
        if let Some(rule) = TABLE
            .iter()
            .find(|r| matches!(r.construct, Construct::Word(w) if w == word))
        {
            self.found.insert(rule.construct);
        }
        if locals.contains(name) {
            self.found.insert(Construct::CallThroughValue);
        }
        match name {
            "quote" => {}
            "lambda" => {
                self.lambda(
                    &Spanned::new(head.span, SpannedForm::List(items.to_vec())),
                    locals,
                );
            }
            "define" => match args.first().map(|s| &s.form) {
                Some(SpannedForm::List(sig)) => {
                    let mut inner = locals.clone();
                    inner.extend(params(&sig[1.min(sig.len())..]));
                    self.body(&args[1..], inner);
                }
                _ => {
                    for a in args.iter().skip(1) {
                        if is_lambda(a) {
                            self.lambda(a, locals);
                        } else {
                            self.expr(a, locals);
                        }
                    }
                }
            },
            "let" | "let*" | "letrec" => self.binding_form(args, locals),
            "set!" => {
                for a in args.iter().skip(1) {
                    self.expr(a, locals);
                }
            }
            "try" => {
                for a in args {
                    let clause = list(a).filter(|c| {
                        matches!(c.first().and_then(symbol), Some("catch" | "finally"))
                    });
                    match clause {
                        Some(c) if c.first().and_then(symbol) == Some("catch") => {
                            let mut inner = locals.clone();
                            if let Some(binding) = c.get(1) {
                                inner.extend(
                                    list(binding).map_or_else(
                                        || params(std::slice::from_ref(binding)),
                                        params,
                                    ),
                                );
                            }
                            self.body(c.get(2..).unwrap_or(&[]), inner);
                        }
                        Some(c) => self.body(&c[1..], locals.clone()),
                        None => {
                            if is_lambda(a) {
                                self.found.insert(Construct::FunctionAsValue);
                            }
                            self.expr(a, locals);
                        }
                    }
                }
            }
            "if" | "cond" | "when" | "unless" | "begin" | "and" | "or" | "not" => {
                for a in args {
                    if is_lambda(a) {
                        self.found.insert(Construct::FunctionAsValue);
                    }
                    self.expr(a, locals);
                }
            }
            _ => {
                if !locals.contains(name)
                    && !self.functions.contains(name)
                    && !self.globals.contains(name)
                    && tatara_lisp_eval::special::SpecialForm::from_symbol(name).is_none()
                    && !(self.bound)(name)
                {
                    self.found.insert(Construct::CallThroughValue);
                }
                if !locals.contains(name)
                    && self.globals.contains(name)
                    && !self.functions.contains(name)
                {
                    self.found.insert(Construct::CallThroughValue);
                }
                if EQUALITY.contains(&name)
                    && args.iter().any(|a| self.is_function_value(a, locals))
                {
                    self.found.insert(Construct::FunctionEquality);
                }
                for a in args {
                    self.value_position(a, locals);
                }
            }
        }
    }

    fn binding_form(&mut self, args: &[Spanned], locals: &BTreeSet<String>) {
        let mut inner = locals.clone();
        if let Some(bindings) = args.first().and_then(list) {
            for b in bindings {
                if let Some(pair) = list(b) {
                    if let Some(n) = pair.first().and_then(symbol) {
                        inner.insert(n.to_string());
                    }
                    for v in pair.iter().skip(1) {
                        self.value_position(v, &inner);
                    }
                }
            }
        }
        self.body(args.get(1..).unwrap_or(&[]), inner);
    }
}

fn name_of(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

fn params(ps: &[Spanned]) -> BTreeSet<String> {
    ps.iter()
        .filter_map(symbol)
        .filter(|p| !p.starts_with('&'))
        .map(str::to_string)
        .collect()
}

fn collect_local_defines(form: &Spanned, locals: &mut BTreeSet<String>) {
    let Some(items) = list(form) else { return };
    match items.first().and_then(symbol) {
        Some("define") => {
            if let Some(n) = defined_name(form) {
                locals.insert(n);
            }
        }
        Some("begin") => {
            for i in &items[1..] {
                collect_local_defines(i, locals);
            }
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

impl Stream {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Stream::Stdout => "stdout",
            Stream::Stderr => "stderr",
        }
    }

    fn at(self) -> usize {
        match self {
            Stream::Stdout => 0,
            Stream::Stderr => 1,
        }
    }
}

type Target = Box<dyn Fn(Stream, &[u8], bool) -> std::io::Result<()> + Send + Sync>;

pub struct Sink {
    mode: std::sync::Mutex<Mode>,
    target: Target,
}

#[derive(Default)]
enum Mode {
    #[default]
    Pass,
    Record([Tally; 2]),
    Replay([Replay; 2]),
}

#[derive(Default)]
struct Tally {
    bytes: u64,
    hash: blake3::Hasher,
}

struct Replay {
    want: u64,
    hash: blake3::Hash,
    seen: u64,
    running: blake3::Hasher,
    state: Replayed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Replayed {
    Matching,
    Past,
    Differs,
}

impl Replay {
    fn of(tally: &Tally) -> Self {
        Self {
            want: tally.bytes,
            hash: tally.hash.finalize(),
            seen: 0,
            running: blake3::Hasher::new(),
            state: if tally.bytes == 0 {
                Replayed::Past
            } else {
                Replayed::Matching
            },
        }
    }

    fn take<'b>(&mut self, bytes: &'b [u8]) -> &'b [u8] {
        match self.state {
            Replayed::Past => bytes,
            Replayed::Differs => &[],
            Replayed::Matching => {
                let room = usize::try_from(self.want - self.seen).unwrap_or(usize::MAX);
                let (head, rest) = bytes.split_at(room.min(bytes.len()));
                self.running.update(head);
                self.seen += head.len() as u64;
                if self.seen < self.want {
                    return &[];
                }
                if self.running.finalize() == self.hash {
                    self.state = Replayed::Past;
                    rest
                } else {
                    self.state = Replayed::Differs;
                    &[]
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divergence {
    pub stream: Stream,
    pub wrote: u64,
    pub reached: u64,
}

impl std::fmt::Display for Divergence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.reached < self.wrote {
            write!(
                f,
                "the walker wrote {} bytes to {} where the vm wrote {}",
                self.reached,
                self.stream.name(),
                self.wrote
            )
        } else {
            write!(
                f,
                "the walker's first {} bytes of {} are not the {} the vm wrote",
                self.wrote,
                self.stream.name(),
                self.wrote
            )
        }
    }
}

fn to_os(stream: Stream, bytes: &[u8], flush: bool) -> std::io::Result<()> {
    use std::io::Write;
    match stream {
        Stream::Stdout => {
            let mut out = std::io::stdout().lock();
            out.write_all(bytes)?;
            if flush {
                out.flush()?;
            }
            Ok(())
        }
        Stream::Stderr => {
            let mut err = std::io::stderr().lock();
            err.write_all(bytes)?;
            if flush {
                err.flush()?;
            }
            Ok(())
        }
    }
}

impl std::fmt::Debug for Sink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sink")
            .field("witnessing", &self.witnessing())
            .finish_non_exhaustive()
    }
}

impl Default for Sink {
    fn default() -> Self {
        Self::to(to_os)
    }
}

impl Sink {
    #[must_use]
    pub fn to(
        target: impl Fn(Stream, &[u8], bool) -> std::io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            mode: std::sync::Mutex::new(Mode::Pass),
            target: Box::new(target),
        }
    }

    fn mode(&self) -> std::sync::MutexGuard<'_, Mode> {
        self.mode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn pass(&self) {
        *self.mode() = Mode::Pass;
    }

    pub fn record(&self) {
        *self.mode() = Mode::Record([Tally::default(), Tally::default()]);
    }

    pub fn replay(&self) {
        let mut mode = self.mode();
        let tallies = match &*mode {
            Mode::Record(t) => [Replay::of(&t[0]), Replay::of(&t[1])],
            _ => [Replay::of(&Tally::default()), Replay::of(&Tally::default())],
        };
        *mode = Mode::Replay(tallies);
    }

    #[must_use]
    pub fn witnessing(&self) -> bool {
        !matches!(*self.mode(), Mode::Pass)
    }

    pub fn write(&self, stream: Stream, bytes: &[u8], flush: bool) -> std::io::Result<()> {
        let mut mode = self.mode();
        let out = match &mut *mode {
            Mode::Pass => bytes,
            Mode::Record(tallies) => {
                let t = &mut tallies[stream.at()];
                t.bytes += bytes.len() as u64;
                t.hash.update(bytes);
                bytes
            }
            Mode::Replay(replays) => replays[stream.at()].take(bytes),
        };
        if out.is_empty() && !flush {
            return Ok(());
        }
        (self.target)(stream, out, flush)
    }

    pub fn verdict(&self) -> Result<(), Divergence> {
        let mode = self.mode();
        let Mode::Replay(replays) = &*mode else {
            return Ok(());
        };
        for stream in [Stream::Stdout, Stream::Stderr] {
            let r = &replays[stream.at()];
            if r.state != Replayed::Past {
                return Err(Divergence {
                    stream,
                    wrote: r.want,
                    reached: r.seen,
                });
            }
        }
        Ok(())
    }
}

pub fn gate<H: 'static>(
    sink: &std::sync::Arc<Sink>,
    interp: &mut tatara_lisp_eval::Interpreter<H>,
) {
    use tatara_lisp_eval::Value;
    for word in OUTPUT {
        let s = std::sync::Arc::clone(sink);
        interp.register_fn(word.name, word.arity, move |a: &[Value], _h: &mut H, sp| {
            let text = (word.text)(a, sp)?;
            s.write(word.stream, text.as_bytes(), word.flush)
                .map_err(|e| {
                    tatara_lisp_eval::EvalError::native_fn(word.name, e.to_string(), sp)
                })?;
            Ok(Value::Nil)
        });
    }
}

pub fn witnessed<T>(
    vm: &str,
    walker: Result<T, crate::pipeline::RunError>,
    sink: &Sink,
) -> (Result<T, crate::pipeline::RunError>, String) {
    use crate::pipeline::RunError;
    const AGAIN: &str =
        "the vm raised, and the run, which reached no host effect, ran again on the walker";
    let ended = match &walker {
        Ok(_) => "ended clean".to_string(),
        Err(RunError::Eval(fault)) => format!("raised ({})", fault.message),
        Err(other) => format!("stopped ({other})"),
    };
    match sink.verdict() {
        Err(d) => (
            Err(RunError::Eval(Box::new(crate::observe::Fault::from(format!(
                "door_divergence: the vm raised ({vm}) and the walker {ended}; {d}; `--door walker` runs it on the reference"
            ))))),
            format!("{AGAIN}, which {ended} after writing other bytes than the vm ({d}), so the run ends with door_divergence"),
        ),
        Ok(()) => {
            let why = match &walker {
                Err(RunError::Eval(fault)) if fault.message == vm => format!(
                    "{AGAIN}, which wrote the bytes the vm wrote and raised the same error, so the error carries its place and stack"
                ),
                _ => format!(
                    "{AGAIN}, which wrote the bytes the vm wrote and {ended} where the vm raised ({vm}); the walker is the reference, so its outcome stands"
                ),
            };
            (walker, why)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::RunError;
    use std::sync::{Arc, Mutex};

    fn captured() -> (Sink, Arc<Mutex<Vec<u8>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&seen);
        let sink = Sink::to(move |stream, bytes, _flush| {
            let mut s = into.lock().unwrap();
            if stream == Stream::Stderr {
                s.extend_from_slice(b"!");
            }
            s.extend_from_slice(bytes);
            Ok(())
        });
        (sink, seen)
    }

    fn raised(message: &str) -> RunError {
        RunError::Eval(Box::new(crate::observe::Fault::from(message.to_string())))
    }

    fn text(seen: &Arc<Mutex<Vec<u8>>>) -> String {
        String::from_utf8(seen.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn a_walker_that_writes_the_vm_bytes_and_raises_the_same_keeps_its_error_and_writes_once() {
        let (sink, seen) = captured();
        sink.record();
        sink.write(Stream::Stdout, b"before\n", true).unwrap();
        sink.replay();
        sink.write(Stream::Stdout, b"before\n", true).unwrap();
        let (outcome, why) = witnessed::<()>(
            "boom: at the bottom",
            Err(raised("boom: at the bottom")),
            &sink,
        );
        assert!(matches!(outcome, Err(RunError::Eval(f)) if f.message == "boom: at the bottom"));
        assert!(why.contains("the same error"), "{why}");
        assert_eq!(text(&seen), "before\n");
    }

    #[test]
    fn a_walker_that_ends_clean_past_the_vm_bytes_stands_and_writes_only_the_rest() {
        let (sink, seen) = captured();
        sink.record();
        sink.write(Stream::Stdout, b"A ", true).unwrap();
        sink.replay();
        for chunk in [&b"A "[..], b"eval=3 ", b"B\n"] {
            sink.write(Stream::Stdout, chunk, true).unwrap();
        }
        let (outcome, why) = witnessed("unbound symbol `q`", Ok(3), &sink);
        assert_eq!(outcome.ok(), Some(3));
        assert!(why.contains("ended clean"), "{why}");
        assert_eq!(text(&seen), "A eval=3 B\n");
    }

    #[test]
    fn a_walker_that_raises_another_error_after_the_vm_bytes_stands() {
        let (sink, _) = captured();
        sink.record();
        sink.write(Stream::Stdout, b"x", true).unwrap();
        sink.replay();
        sink.write(Stream::Stdout, b"xy", true).unwrap();
        let (outcome, why) = witnessed::<()>("vm: early", Err(raised("late: later")), &sink);
        assert!(matches!(outcome, Err(RunError::Eval(f)) if f.message == "late: later"));
        assert!(why.contains("raised (late: later)"), "{why}");
    }

    #[test]
    fn a_write_across_the_vm_bytes_writes_only_its_tail() {
        let (sink, seen) = captured();
        sink.record();
        sink.write(Stream::Stdout, b"abcdef", true).unwrap();
        sink.replay();
        sink.write(Stream::Stdout, b"ab", true).unwrap();
        sink.write(Stream::Stdout, b"cdefgh", true).unwrap();
        assert_eq!(sink.verdict(), Ok(()));
        assert_eq!(text(&seen), "abcdefgh");
    }

    #[test]
    fn a_walker_that_writes_other_bytes_ends_with_door_divergence_and_writes_nothing_more() {
        let (sink, seen) = captured();
        sink.record();
        sink.write(Stream::Stdout, b"first line, same is false\n", true)
            .unwrap();
        sink.replay();
        sink.write(Stream::Stdout, b"first line, same is true\n", true)
            .unwrap();
        sink.write(Stream::Stdout, b"after the check\n", true)
            .unwrap();
        let (outcome, why) = witnessed("diverged: no", Ok(()), &sink);
        let Err(e) = outcome else {
            panic!("a divergence ends the run")
        };
        assert_eq!(e.exit_status(), 1);
        assert!(e.to_string().contains("door_divergence"), "{e}");
        assert!(e.to_string().contains("--door walker"), "{e}");
        assert!(why.contains("door_divergence"), "{why}");
        assert_eq!(text(&seen), "first line, same is false\n");
    }

    #[test]
    fn a_walker_that_stops_short_of_the_vm_bytes_diverges() {
        let (sink, _) = captured();
        sink.record();
        sink.write(Stream::Stdout, b"vm\n", true).unwrap();
        sink.replay();
        sink.write(Stream::Stdout, b"3\n", true).unwrap();
        let verdict = sink.verdict();
        assert_eq!(
            verdict,
            Err(Divergence {
                stream: Stream::Stdout,
                wrote: 3,
                reached: 2,
            })
        );
        assert_eq!(
            verdict.unwrap_err().to_string(),
            "the walker wrote 2 bytes to stdout where the vm wrote 3"
        );
    }

    #[test]
    fn each_stream_is_held_apart_and_one_the_vm_left_empty_passes_at_once() {
        let (sink, seen) = captured();
        sink.record();
        sink.write(Stream::Stdout, b"out", true).unwrap();
        sink.replay();
        sink.write(Stream::Stderr, b"err", true).unwrap();
        sink.write(Stream::Stdout, b"out", true).unwrap();
        assert_eq!(sink.verdict(), Ok(()));
        assert_eq!(text(&seen), "out!err");
    }

    #[test]
    fn a_sink_that_never_recorded_passes_everything_through() {
        let (sink, seen) = captured();
        assert!(!sink.witnessing());
        sink.write(Stream::Stdout, b"x", true).unwrap();
        assert_eq!(sink.verdict(), Ok(()));
        assert_eq!(text(&seen), "x");
    }

    #[test]
    fn the_gate_holds_every_word_the_reference_files_under_output() {
        let mut documented: Vec<&str> = crate::docs::NAMES
            .iter()
            .filter(|d| d.topic == crate::docs::Topic::Output)
            .map(|d| d.name)
            .collect();
        documented.sort_unstable();
        let mut gated: Vec<&str> = OUTPUT.iter().map(|w| w.name).collect();
        gated.sort_unstable();
        assert_eq!(documented, gated);
    }

    #[test]
    fn only_the_words_that_flushed_before_the_gate_flush_through_it() {
        let flushed = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&flushed);
        let sink = Arc::new(Sink::to(move |_stream, bytes, flush| {
            into.lock()
                .unwrap()
                .push((String::from_utf8_lossy(bytes).into_owned(), flush));
            Ok(())
        }));
        let mut interp = crate::interpreter_hostless();
        gate(&sink, &mut interp);
        let forms = tatara_lisp::read_spanned(
            "(write_stdout \"a\") (write_stderr \"b\") (println \"c\" 1) (print 2) (display \"d\") (write_stdout \"\") (write_stderr \"\") (newline)",
        )
        .unwrap();
        interp.eval_program(&forms, &mut ()).unwrap();
        let seen: Vec<(String, bool)> = flushed.lock().unwrap().clone();
        let want: Vec<(String, bool)> = [
            ("a", true),
            ("b", true),
            ("\"c\" 1\n", false),
            ("2\n", false),
            ("\"d\"", false),
            ("", true),
            ("", true),
            ("\n", false),
        ]
        .into_iter()
        .map(|(t, f)| (t.to_string(), f))
        .collect();
        assert_eq!(seen, want);
    }

    #[test]
    fn every_output_word_writes_through_the_gate() {
        let program = "(write_stdout \"a\") (write_stderr \"b\") (println \"c\" 1) (print 2) (display \"d\") (newline)";
        for word in OUTPUT {
            assert!(
                program.contains(&format!("({}", word.name)),
                "{} is not called",
                word.name
            );
        }
        let (sink, seen) = captured();
        let sink = Arc::new(sink);
        sink.record();
        let mut interp = crate::interpreter_hostless();
        gate(&sink, &mut interp);
        let forms = tatara_lisp::read_spanned(program).unwrap();
        interp.eval_program(&forms, &mut ()).unwrap();
        assert_eq!(text(&seen), "a!b\"c\" 1\n2\n\"d\"\n");
    }
}
