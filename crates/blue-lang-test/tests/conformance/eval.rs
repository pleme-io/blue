//! The evaluators, each turned into one [`Obs`] per row.
//!
//! Every evaluator blue has today, and every door a row's behaviour is
//! observable through:
//!
//! | evaluator | what it runs | what it can observe |
//! |---|---|---|
//! | `walker` | `pipeline::run_framed_accounted`, the `blue run` path, with a loader and the account `blue run` gives, which names each definition's `def_hash` | value, failure |
//! | `vm` | the same check, erasure and identities, then `eval_program_vm`: batched expansion and the bytecode VM | value, failure |
//! | `wasm` | `blue_lang_wasm::eval_tagged`, the module's ABI, with no loader | integer / non-integer / error |
//! | `cli` | the shipped `blue` binary as a subprocess | output, failure, `fmt`, `check`, `shift` |
//! | `static` | the shared front end in-process: check, format, blueshift | diagnostics, formatting, rung |
//! | `component` | `blue-lang-component` under wasmtime, the second placement | output, failure |
//!
//! An evaluator that cannot observe what a row expects reports [`Obs::Blind`]
//! with the reason. Blind is never a pass: the report counts it apart.

use std::path::{Path, PathBuf};
use std::process::Command;

use blue_lang_runtime::pipeline::{check_entry, render, run_framed_accounted, Checking, RunError};
use blue_lang_runtime::uses::{Entry, Loader};
use blue_lang_runtime::Inputs;
use tatara_lisp_eval::Value;

use crate::rows::{Ev, Expect, Row, Stage};

/// What one evaluator saw.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Obs {
    /// The final value, as its blue literal.
    Value(String),
    /// The program stopped. `message` has its `file:line:col: ` prefix removed,
    /// because the path is the runner's temp file and differs per door.
    Failed { stage: Stage, message: String },
    /// The WASM ABI's reading.
    Abi(Abi),
    /// What the binary wrote to stdout, and whether it exited cleanly.
    Printed { stdout: String, ok: bool },
    /// Check-stage codes, in order.
    Codes(Vec<String>),
    /// The one formatting.
    Text(String),
    /// A blueshift reading: the rung (or `none`) and what holds it back.
    Shift { rung: String, holding: Vec<String> },
    /// Ownership facts, one line each.
    Facts(Vec<String>),
    /// The evaluator itself died: a Rust panic, an abort (a stack overflow is
    /// one, and nothing in-process can catch it), or a run past its time.
    /// Never a pass, whatever the row expects: a crash is not a refusal.
    Crashed(String),
    /// This evaluator cannot observe what the row expects.
    Blind(String),
}

/// The three things `blue_eval` can return.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Abi {
    Int(i64),
    NonInt,
    Error,
}

impl std::fmt::Display for Obs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Obs::Value(v) => write!(f, "value {v}"),
            Obs::Failed { stage, message } => write!(f, "fails :{} {message:?}", stage.name()),
            Obs::Abi(Abi::Int(n)) => write!(f, "abi int {n}"),
            Obs::Abi(Abi::NonInt) => write!(f, "abi non-int"),
            Obs::Abi(Abi::Error) => write!(f, "abi error"),
            Obs::Printed { stdout, ok } => write!(f, "prints {stdout:?} (exit ok: {ok})"),
            Obs::Codes(c) => write!(f, "diagnoses {c:?}"),
            Obs::Text(t) => write!(f, "formats {t:?}"),
            Obs::Shift { rung, holding } => write!(f, "shifts {rung} holding {holding:?}"),
            Obs::Facts(facts) => write!(f, "facts {facts:?}"),
            Obs::Crashed(why) => write!(f, "CRASHED: {why}"),
            Obs::Blind(why) => write!(f, "blind: {why}"),
        }
    }
}

/// Everything the evaluators share: the loader roots, the binary, a renderer.
pub struct Env {
    pub roots: Vec<PathBuf>,
    pub cli: Option<PathBuf>,
    pub scratch: PathBuf,
    /// Calls the `memo` column's warm runs answered from disk, over the
    /// whole suite: zero means the column compared nothing.
    pub memo_disk_hits: u64,
    pub component: Option<Placement>,
    pub native: Option<PathBuf>,
    pub ir: Option<PathBuf>,
    pub heapless: Option<PathBuf>,
    pub linked: Option<PathBuf>,
    pub libllvm: Option<PathBuf>,
    renderer: tatara_lisp_eval::Interpreter<()>,
    to_s: Value,
}

impl Env {
    pub fn new(roots: Vec<PathBuf>, cli: Option<PathBuf>, scratch: PathBuf) -> Self {
        std::fs::create_dir_all(&scratch).expect("scratch directory");
        let renderer = blue_lang_runtime::interpreter_hostless();
        let to_s = renderer
            .lookup_global("to_s")
            .expect("blue binds to_s: it is the literal renderer (okite D0006)");
        Self {
            roots,
            cli,
            scratch,
            memo_disk_hits: 0,
            component: None,
            native: None,
            ir: None,
            heapless: None,
            linked: None,
            libllvm: None,
            renderer,
            to_s,
        }
    }

    fn loader(&self) -> blue_lang_pkg::load_path::LoadPath {
        blue_lang_pkg::load_path::LoadPath::new(self.roots.clone())
    }

    /// A value as its blue literal, through blue's own renderer.
    ///
    /// Not a second renderer: `to_s` of a one-element list is `[<literal>]`
    /// (okite D0006), so the literal of any value is that text minus its
    /// brackets. A top-level string would otherwise come back unquoted (D0005:
    /// `to_s("a")` is `a`), and `"1"` and `1` must not read the same.
    pub fn literal(&mut self, v: &Value) -> String {
        let wrapped = Value::list([v.clone()]);
        match self.renderer.apply_external_value(
            &self.to_s,
            vec![wrapped],
            &mut (),
            tatara_lisp::Span::synthetic(),
        ) {
            Ok(Value::Str(s)) => s
                .strip_prefix('[')
                .and_then(|s| s.strip_suffix(']'))
                .map_or_else(|| s.to_string(), str::to_owned),
            Ok(other) => format!("<to_s returned {}>", other.type_name()),
            Err(e) => format!("<to_s failed: {e}>"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Placement {
    pub wasm: PathBuf,
    pub wasmtime: PathBuf,
}

impl Placement {
    pub fn from_env() -> Result<Self, String> {
        match (
            std::env::var_os("BLUE_COMPONENT"),
            std::env::var_os("BLUE_WASMTIME"),
        ) {
            (Some(wasm), Some(wasmtime)) => Ok(Self {
                wasm: PathBuf::from(wasm),
                wasmtime: PathBuf::from(wasmtime),
            }),
            (None, _) => Err("no component: set BLUE_COMPONENT".into()),
            (_, None) => Err("no wasmtime: set BLUE_WASMTIME".into()),
        }
    }
}

/// The label every in-process door gives the row's source.
const ROW_FILE: &str = "row.b";

/// Remove a leading `path:line:col: ` (or `path: `) that names the row file.
fn unlocate(message: &str) -> String {
    let mut m = message.trim();
    // A check-stage report is `N error(s) in the check stage:\n<lines>`; each
    // line is located. The codes carry the meaning, so they are what is kept.
    for prefix in ["runtime error: ", "import error: ", "parse error: "] {
        if let Some(rest) = m.strip_prefix(prefix) {
            m = rest;
        }
    }
    // A bare `line:col: ` (the parser's own position) goes too.
    let digits = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    if let Some((lc, rest)) = m.split_once(": ") {
        if let Some((l, c)) = lc.split_once(':') {
            if digits(l) && digits(c) {
                m = rest;
            }
        }
    }
    let mut out = m.to_owned();
    if let Some(idx) = m.find(".b:").or_else(|| m.find(".b ")) {
        let head = &m[..idx];
        if !head.contains(' ') {
            let rest = &m[idx + 2..];
            // Skip `:line:col` if present, then the `: ` separator.
            let rest = rest.trim_start_matches(|c: char| c == ':' || c.is_ascii_digit());
            out = rest.trim_start().to_owned();
        }
    }
    out
}

/// Every `error[B0001]`-style code in a rendered check report, in order.
fn codes_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("error[B").or_else(|| rest.find("warning[B")) {
        let after = &rest[i..];
        let open = after.find('[').unwrap_or(0) + 1;
        let code: String = after[open..].chars().take_while(|c| *c != ']').collect();
        out.push(code);
        rest = &after[open..];
    }
    out
}

fn failed(e: &RunError) -> Obs {
    match e {
        RunError::Parse(m) => Obs::Failed {
            stage: Stage::Parse,
            message: unlocate(m),
        },
        RunError::Types(lines) => Obs::Failed {
            stage: Stage::Check,
            message: codes_in(&lines.join("\n")).join(" "),
        },
        RunError::Import(m) => Obs::Failed {
            stage: Stage::Import,
            message: import_message(m),
        },
        RunError::Eval(m) => Obs::Failed {
            stage: Stage::Eval,
            message: unlocate(&m.located),
        },
        RunError::Lower(m) => Obs::Failed {
            stage: Stage::Eval,
            message: format!("lower: {m}"),
        },
    }
}

/// An import error names the roots it searched, which are absolute and differ
/// per machine; keep the part before them.
fn import_message(m: &str) -> String {
    let m = unlocate(m);
    match m.find(" (searched") {
        Some(i) => m[..i].to_owned(),
        None => m,
    }
}

/// The account `blue run` gives of a run: it names each definition's
/// `def_hash`, so the `def_hash` word answers as it does there.
fn identifying() -> blue_lang_runtime::Account {
    blue_lang_runtime::Account {
        identify: Some(blue_lang_mondou::def_hash::identify),
        clock: Some(blue_lang_runtime::ClockKind::Virtual),
        ..blue_lang_runtime::Account::default()
    }
}

/// Does this row's expectation run on value-and-failure evaluators?
fn runs(row: &Row) -> bool {
    matches!(row.expect, Expect::Value(_) | Expect::Fails(..))
}

pub fn walker(env: &mut Env, row: &Row) -> Obs {
    if let Expect::Leaks(_) = row.expect {
        return leaks(env, row, walker);
    }
    if let Expect::ClosesAtEnd = row.expect {
        return closes(env, row, walker);
    }
    sweep(env, row, "walker", walker);
    if !runs(row) {
        return Obs::Blind(format!(
            "a {} row is observed by the front end",
            row.expect.kind()
        ));
    }
    let loader = env.loader();
    let entry = Entry {
        path: Some(Path::new(ROW_FILE)),
        text: &row.src,
    };
    match run_framed_accounted(entry, Inputs::new(), &loader, None, None, &identifying()) {
        Ok(run) => Obs::Value(env.literal(&run.value)),
        Err(e) => failed(&e),
    }
}

/// The `memo` column: the walker under the memo, cold and then warm from the
/// disk store the cold run wrote. A disagreement between the two is reported
/// as a failure naming both, which stage 0 then disagrees with. A cold run
/// that wrote nothing leaves the warm run nothing to read, so it is not run:
/// a runaway that stores no result costs one run against the row's time
/// limit, not two.
pub fn memo(env: &mut Env, row: &Row) -> Obs {
    if !runs(row) {
        return Obs::Blind(format!(
            "a {} row is observed by the front end",
            row.expect.kind()
        ));
    }
    let store: String = row
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let store = env.scratch.join("memo").join(store);
    let _ = std::fs::remove_dir_all(&store);
    let (cold, _, written) = memo_run(env, row, &store);
    if written == 0 {
        let _ = std::fs::remove_dir_all(&store);
        return cold;
    }
    let (warm, from_disk, _) = memo_run(env, row, &store);
    let _ = std::fs::remove_dir_all(&store);
    env.memo_disk_hits += from_disk;
    if cold == warm {
        cold
    } else {
        Obs::Failed {
            stage: Stage::Eval,
            message: format!("memo: cold run {cold}, warm from disk {warm}"),
        }
    }
}

/// One memoized run over the store at `dir`, how many calls the disk
/// answered, and how many results it wrote.
fn memo_run(env: &mut Env, row: &Row, dir: &Path) -> (Obs, u64, usize) {
    use blue_lang_mondou::recall::{Plan, Policy, Recall};
    use blue_lang_mondou::store::{Identity, Store, DEFAULT_MAX_BYTES};
    use std::sync::Arc;
    let loader = env.loader();
    let entry = Entry {
        path: Some(Path::new(ROW_FILE)),
        text: &row.src,
    };
    let store = Store::open(
        dir,
        Identity::from_parts(&[b"conformance"]),
        DEFAULT_MAX_BYTES,
    )
    .ok()
    .map(Arc::new);
    let policy = Policy {
        store_min: std::time::Duration::ZERO,
        window: u64::MAX,
        ..Policy::default()
    };
    let mut held = None;
    let observed = blue_lang_runtime::pipeline::run_observed_accounted(
        entry,
        Inputs::new(),
        &loader,
        None,
        None,
        &identifying(),
        |w| {
            let m = Arc::new(Recall::new(
                Arc::clone(w.definitions),
                Plan::of(w.definitions, w.lowered, w.erased),
                store,
                None,
                policy,
            ));
            held = Some(Arc::clone(&m));
            m
        },
    );
    let (from_disk, written) = held.as_ref().map_or((0, 0), |m| {
        let flushed = m.flush();
        (m.report().total().disk_hits, flushed.written)
    });
    let obs = match observed.and_then(|o| o.outcome) {
        Ok(run) => Obs::Value(env.literal(&run.value)),
        Err(e) => failed(&e),
    };
    (obs, from_disk, written)
}

pub fn vm(env: &mut Env, row: &Row) -> Obs {
    if let Expect::Leaks(_) = row.expect {
        return leaks(env, row, vm);
    }
    if let Expect::ClosesAtEnd = row.expect {
        return closes(env, row, vm);
    }
    sweep(env, row, "vm", vm);
    if !runs(row) {
        return Obs::Blind(format!(
            "a {} row is observed by the front end",
            row.expect.kind()
        ));
    }
    let loader = env.loader();
    let entry = Entry {
        path: Some(Path::new(ROW_FILE)),
        text: &row.src,
    };
    // The same check stage as every door, through its public door.
    let checked = match check_entry(entry, &loader, None, Checking::Program) {
        Ok(c) => c,
        Err(e) => return failed(&e),
    };
    if !checked.outcome.ok() {
        let rendered: Vec<String> = checked
            .outcome
            .errors()
            .map(|d| render(&checked.program, d))
            .collect();
        return failed(&RunError::Types(rendered));
    }
    // The pipeline's own tree: lowered (every `use` declaration inert, every
    // qualified name at its key) and erased.
    let lowered = std::sync::Arc::new(checked.lowered());
    let erased = blue_lang_runtime::erase_types(&lowered);
    let mut interp = blue_lang_runtime::interpreter_hostless();
    let account = identifying();
    account.defer_identities(&checked.program, lowered, None);
    blue_lang_runtime::attach_node_accounted(&mut interp, None, &account);
    blue_lang_runtime::install_input_primitives(&mut interp, Inputs::new());
    match interp.eval_program_vm(&erased, &mut ()) {
        Ok(v) => Obs::Value(env.literal(&v)),
        Err(e) => Obs::Failed {
            stage: Stage::Eval,
            message: blue_lang_runtime::pipeline::display_keys(
                &blue_lang_runtime::messages::describe(&e, &erased),
            ),
        },
    }
}

pub fn door(env: &mut Env, row: &Row) -> Option<blue_lang_runtime::door::Door> {
    let loader = env.loader();
    let entry = Entry {
        path: Some(Path::new(ROW_FILE)),
        text: &row.src,
    };
    let checked = check_entry(entry, &loader, None, Checking::Program).ok()?;
    if !checked.outcome.ok() {
        return None;
    }
    let lowered = checked.lowered();
    let erased = blue_lang_runtime::erase_types(&lowered);
    let interp = blue_lang_runtime::interpreter_hostless();
    Some(blue_lang_runtime::door::choose(&erased, &|n| {
        interp.lookup_global(n).is_some()
    }))
}

pub fn door_gate(env: &mut Env, rows: &[Row]) -> Vec<String> {
    use blue_lang_runtime::door::{Ran, Reason, TABLE};
    let mut failures = Vec::new();
    let pending_on_vm: Vec<&Row> = rows
        .iter()
        .filter(|r| r.pending.iter().any(|p| p.on == Some(Ev::Vm)))
        .collect();
    for row in &pending_on_vm {
        if !TABLE
            .iter()
            .any(|t| matches!(t.reason, Reason::Disagrees { row: id, .. } if id == row.id))
        {
            failures.push(format!(
                "{}: pending on the vm, and no door::TABLE rule names it",
                row.id
            ));
        }
        if let Some(d) = door(env, row) {
            if d.ran != Ran::Walker {
                failures.push(format!(
                    "{}: pending on the vm, and the door sends it to the vm",
                    row.id
                ));
            }
        }
    }
    for rule in TABLE {
        if let Reason::Disagrees { row: id, .. } = rule.reason {
            if !pending_on_vm.iter().any(|r| r.id == id) {
                failures.push(format!(
                    "door::TABLE names {id}, which is not a row pending on the vm: the gap may be closed, remove the rule"
                ));
            }
        }
    }
    failures
}

pub fn wasm(_env: &mut Env, row: &Row) -> Obs {
    if !runs(row) {
        return Obs::Blind(format!(
            "a {} row is observed by the front end",
            row.expect.kind()
        ));
    }
    if row.host {
        // In a cargo test the runtime is built with `sys` on (the workspace
        // unifies it), so the host-linked ABI binds every host primitive that
        // the real wasm32 module does not. Reporting that as the wasm
        // surface's behaviour would be a claim about a build nobody ships.
        return Obs::Blind(
            "a host-effect row: this host-linked ABI binds the host primitives the wasm32 \
             module does not"
                .into(),
        );
    }
    let tagged = blue_lang_wasm::eval_tagged(&row.src);
    Obs::Abi(match blue_lang_wasm::decode(tagged) {
        blue_lang_wasm::Decoded::Int(n) => Abi::Int(n),
        blue_lang_wasm::Decoded::NonInt => Abi::NonInt,
        blue_lang_wasm::Decoded::Error => Abi::Error,
    })
}

/// What the ABI would report for an observation on another evaluator.
pub fn project(obs: &Obs) -> Option<Abi> {
    match obs {
        Obs::Value(v) => Some(match v.parse::<i64>() {
            Ok(n) if (blue_lang_wasm::MIN_TAGGED..=blue_lang_wasm::MAX_TAGGED).contains(&n) => {
                Abi::Int(n)
            }
            _ => Abi::NonInt,
        }),
        Obs::Failed { .. } => Some(Abi::Error),
        _ => None,
    }
}

pub fn statics(row: &Row, roots: &[PathBuf]) -> Obs {
    match &row.expect {
        Expect::Diagnoses(_) => static_codes(
            &row.src,
            roots,
            row.frontend.as_deref(),
            row.bidama.as_deref(),
            row.role.as_deref(),
        ),
        Expect::Formats(_) => match blue_lang_pkg::canonical::format_with(
            &blue_lang_pkg::load_path::LoadPath::new(roots.to_vec()),
            Path::new(ROW_FILE),
            &row.src,
        ) {
            Ok(t) => Obs::Text(t),
            Err(e) => Obs::Failed {
                stage: Stage::Parse,
                message: e.to_string(),
            },
        },
        Expect::Fixes(_) => static_fixed(&row.src, roots),
        Expect::Shifts(..) => {
            let s = blue_lang_lsp::shift_of(&row.src);
            Obs::Shift {
                rung: s.rung.map_or("none", |r| r.label()).to_owned(),
                holding: s.holding_back().iter().map(|f| f.subject.clone()).collect(),
            }
        }
        Expect::Facts(_) => static_facts(&row.src, roots),
        _ => Obs::Blind(format!(
            "a {} row runs on the evaluators",
            row.expect.kind()
        )),
    }
}

const FACTS: &str =
    "use(\"kuzushi\")\n\ndef facts(text)\n  kuzushi::memory_facts(read_forms(text))\nend\n";

/// The ownership facts of the entry file: its resolved tree, the forms
/// `blue ast --resolved` prints, read by kuzushi through blue-lang-host.
fn static_facts(src: &str, roots: &[PathBuf]) -> Obs {
    let loader = blue_lang_pkg::load_path::LoadPath::new(roots.to_vec());
    let entry = Entry {
        path: Some(Path::new(ROW_FILE)),
        text: src,
    };
    let checked = match check_entry(entry, &loader as &dyn Loader, None, Checking::WithTests) {
        Ok(c) => c,
        Err(e) => return failed(&e),
    };
    let tree = checked.resolve().resolved_tree(
        checked.program.forms(),
        blue_lang_check::names::Rule::Namespaced,
    );
    let text = tree
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            checked.program.owner_of(*i) == Some(blue_lang_runtime::uses::ResolvedProgram::ENTRY)
        })
        .map(|(_, f)| f.to_sexp().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let mut host = ();
    let facts = blue_lang_host::Program::load_with(
        blue_lang_host::Entry::anonymous(FACTS),
        &loader as &dyn Loader,
        &mut host,
    )
    .and_then(|mut p| p.call::<Vec<String>>("facts", (text,), &mut host));
    match facts {
        Ok(f) => Obs::Facts(f),
        Err(e) => Obs::Crashed(format!("kuzushi's memory_facts: {e}")),
    }
}

/// The codes `blue check` reports: a parse failure is `B0006`, otherwise
/// every diagnostic the check stage finds, test blocks included.
struct View<'a> {
    inner: blue_lang_pkg::load_path::LoadPath,
    table: Option<&'a str>,
    bidama: Option<&'a str>,
    role: Option<&'a str>,
}

impl Loader for View<'_> {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.inner.load(name)
    }

    fn entry_package(&self, path: &Path) -> Option<String> {
        match self.bidama {
            Some(b) => Some(b.to_owned()),
            None => self.inner.entry_package(path),
        }
    }

    fn needs(
        &self,
        package: &str,
        entry_dir: Option<&Path>,
    ) -> Option<std::collections::BTreeSet<String>> {
        self.inner.needs(package, entry_dir)
    }

    fn version(&self, package: &str, entry_dir: Option<&Path>) -> Option<String> {
        self.inner.version(package, entry_dir)
    }

    fn children(&self, name: &str) -> Vec<String> {
        self.inner.children(name)
    }

    fn moved(&self, name: &str) -> Option<blue_lang_runtime::uses::PackageMove> {
        self.inner.moved(name)
    }

    fn kept(&self, _entry: &Path) -> bool {
        self.role == Some("kept")
    }

    fn roles(&self, entry: &Path) -> Vec<blue_lang_runtime::uses::Role> {
        match self.role {
            Some(word) => blue_lang_runtime::uses::Role::named(word, "row"),
            None => self.inner.roles(entry),
        }
    }

    fn frontend(&self, entry: &Path) -> Option<blue_lang_runtime::uses::Frontend> {
        match self.table {
            Some(t) => Some(blue_lang_runtime::uses::Frontend {
                table: Some(("row.table".to_owned(), t.to_owned())),
                view: true,
            }),
            None => self.inner.frontend(entry),
        }
    }
}

fn static_codes(
    src: &str,
    roots: &[PathBuf],
    frontend: Option<&str>,
    bidama: Option<&str>,
    role: Option<&str>,
) -> Obs {
    if let Some(d) = blue_lang_runtime::pipeline::syntax_diagnostic(src) {
        return Obs::Codes(vec![d.code.as_str().to_owned()]);
    }
    let loader = View {
        inner: blue_lang_pkg::load_path::LoadPath::new(roots.to_vec()),
        table: frontend,
        bidama,
        role,
    };
    let entry = Entry {
        path: Some(Path::new(ROW_FILE)),
        text: src,
    };
    match check_entry(entry, &loader as &dyn Loader, None, Checking::WithTests) {
        Ok(c) => Obs::Codes(
            c.outcome
                .diagnostics
                .iter()
                .chain(&c.outcome.census)
                .chain(&blue_lang_runtime::pipeline::form_diagnostics(src))
                .map(|d| d.code.as_str().to_owned())
                .collect(),
        ),
        Err(e) => failed(&e),
    }
}

/// What `blue check --fix` writes: every machine-applicable fix of the entry
/// file applied and the result formatted, until nothing applies (bounded as
/// the CLI bounds it).
fn static_fixed(src: &str, roots: &[PathBuf]) -> Obs {
    use blue_lang_runtime::uses::ResolvedProgram;
    let loader = blue_lang_pkg::load_path::LoadPath::new(roots.to_vec());
    let mut text = src.to_owned();
    for _ in 0..4 {
        let entry = Entry {
            path: Some(Path::new(ROW_FILE)),
            text: &text,
        };
        let checked = match check_entry(entry, &loader as &dyn Loader, None, Checking::WithTests) {
            Ok(c) => c,
            Err(e) => return failed(&e),
        };
        let (fixed, applied) = blue_lang_check::fixes::apply_fixes(
            checked
                .outcome
                .diagnostics
                .iter()
                .chain(&checked.outcome.census)
                .map(|d| (d.top_level, d.fixes.as_slice())),
            &|i| checked.program.owner_of(i) == Some(ResolvedProgram::ENTRY),
            &text,
        );
        if applied == 0 {
            break;
        }
        text = match blue_lang_pkg::canonical::format_with(&loader, Path::new(ROW_FILE), &fixed) {
            Ok(t) => t,
            Err(e) => {
                return Obs::Failed {
                    stage: Stage::Parse,
                    message: e.to_string(),
                }
            }
        };
    }
    Obs::Text(text.trim_end().to_owned())
}

/// The measured blueshift rung of a program, or `none`.
pub fn rung_of(src: &str) -> String {
    blue_lang_lsp::shift_of(src)
        .rung
        .map_or("none", |r| r.label())
        .to_owned()
}

/// The words whose answer depends on the door rather than on a default: the
/// node clock and declared inputs.
const DOOR_WORDS: &[&str] = &[
    "sleep_for",
    "sleep_until",
    "deadline",
    "timeout",
    "definput",
];

/// Whether a row's outcome is the step bound itself, which the `default`
/// column does not hold a program to.
fn needs_the_step_bound(row: &Row) -> bool {
    matches!(&row.expect, Expect::Fails(_, m) if m.contains("budget") || m.contains("steps"))
}

/// The `default` column: `blue run` as a user runs it, with no bounds file, so
/// every default that stands down under a step bound is on.
pub fn default_path(env: &mut Env, row: &Row, n: usize) -> Obs {
    run_as_a_user(env, row, n, "default", "")
}

/// The cargo features the `blue-heapless` host is built with: a row that
/// needs any other runs blind on the cranelift and llvm columns, never as a
/// disagreement.
pub const BASELINE_HOST_FEATURES: &[&str] = &["heapless"];

/// The `cranelift` column (B4): the `default` column on the `blue-heapless`
/// host with `--door cranelift`.
/// Calls a baseline door answered natively on one recursive program: a
/// column whose host compiles nothing agrees with the walker vacuously.
pub fn baseline_answers(env: &Env, bin: &std::path::Path, door: &str) -> Result<u64, String> {
    let dir = env.scratch.join(format!("{door}-probe"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let program = dir.join("probe.b");
    std::fs::write(
        &program,
        "def gcd(a, b)\n  if b == 0\n    a\n  else\n    gcd(b, a % b)\n  end\nend\n\ndef main()\n  write_stdout(to_s(gcd(1071, 462)))\nend\n",
    )
    .map_err(|e| e.to_string())?;
    let receipt = dir.join("receipt.json");
    let out = Command::new(bin)
        .env("BLUE_MEMO", "off")
        .env_remove("BLUE_DOOR")
        .args(["run", "--quiet", "--door", door, "--door-receipt"])
        .arg(&receipt)
        .arg(&program)
        .output()
        .map_err(|e| format!("{}: {e}", bin.display()))?;
    let text = std::fs::read_to_string(&receipt).map_err(|e| {
        format!(
            "no receipt ({e}); stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })?;
    let parsed: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    match parsed["answered"].as_u64() {
        Some(0) | None => Err(parsed["why"].as_str().unwrap_or(&text).to_string()),
        Some(n) => Ok(n),
    }
}

pub fn cranelift(env: &mut Env, row: &Row, n: usize) -> Obs {
    let host = env.heapless.clone();
    baseline_column(env, row, n, "cranelift", host, "BLUE_BIN_HEAPLESS")
}

/// The `llvm` column (B5): the same host with `--door llvm`, blind unless
/// `BLUE_LIBLLVM` names the libLLVM it loads.
pub fn llvm(env: &mut Env, row: &Row, n: usize) -> Obs {
    if env.libllvm.is_none() {
        return Obs::Blind("the llvm column runs under BLUE_LIBLLVM".into());
    }
    let host = env.linked.clone();
    baseline_column(env, row, n, "llvm", host, "BLUE_BIN_NATIVE")
}

fn baseline_column(
    env: &mut Env,
    row: &Row,
    n: usize,
    door: &str,
    host: Option<PathBuf>,
    host_env: &str,
) -> Obs {
    let Some(bin) = host else {
        return Obs::Blind(format!("the {door} column runs under {host_env}"));
    };
    if let Some(f) = row
        .feature
        .as_deref()
        .filter(|f| !BASELINE_HOST_FEATURES.contains(f))
    {
        return Obs::Blind(format!(
            "the {door} column's host, {host_env}, is built without `{f}`"
        ));
    }
    run_on(env, row, n, door, "", Some(bin), &["--door", door])
}

/// The words through which a scheduler count reaches a program: a process,
/// and a `map` that rule R17 may run apart.
const SCHEDULED_WORDS: &[&str] = &["spawn", "supervisor", "map"];

/// Whether a scheduler count can reach `row`'s program.
pub fn schedules(row: &Row) -> bool {
    SCHEDULED_WORDS.iter().any(|w| row.src.contains(w))
}

/// The `scheduled` column: the `default` column on four schedulers.
pub fn scheduled(env: &mut Env, row: &Row, n: usize) -> Obs {
    if !schedules(row) {
        return Obs::Blind(
            "the program starts no process and maps nothing, so no scheduler count reaches it"
                .into(),
        );
    }
    run_as_a_user(env, row, n, "scheduled", "schedulers: 4\n")
}

fn run_as_a_user(env: &mut Env, row: &Row, n: usize, column: &str, config_text: &str) -> Obs {
    let bin = env.cli.clone();
    run_on(env, row, n, column, config_text, bin, &[])
}

fn run_on(
    env: &mut Env,
    row: &Row,
    n: usize,
    column: &str,
    config_text: &str,
    bin: Option<PathBuf>,
    flags: &[&str],
) -> Obs {
    let Some(bin) = bin else {
        return Obs::Blind("no `blue` binary: set BLUE_BIN".into());
    };
    if row.frontend.is_some() || row.bidama.is_some() || row.role.is_some() {
        return Obs::Blind("only the static door is handed this row".into());
    }
    if !matches!(
        row.expect,
        Expect::Value(_) | Expect::Fails(..) | Expect::Prints(_)
    ) {
        return Obs::Blind("this column runs programs; the static door checks and formats".into());
    }
    if needs_the_step_bound(row) {
        return Obs::Blind(
            "the row's outcome is the step bound, which this column does not set".into(),
        );
    }
    if let Some(word) = DOOR_WORDS.iter().find(|w| row.src.contains(*w)) {
        return Obs::Blind(format!(
            "`{word}` reads the node clock or a declared input: the in-process columns run a virtual clock and supply no input, `blue run` the real clock and refuses an input with no bytes"
        ));
    }
    let file = env.scratch.join(format!("{column}-row-{n}.b"));
    if let Err(e) = std::fs::write(&file, &row.src) {
        return Obs::Blind(format!("cannot write {}: {e}", file.display()));
    }
    let config = env.scratch.join(format!("{column}-config.yaml"));
    if let Err(e) = std::fs::write(&config, config_text) {
        return Obs::Blind(format!("cannot write {}: {e}", config.display()));
    }
    let blue_path = std::env::join_paths(&env.roots).expect("BLUE_PATH roots");
    let mut cmd = Command::new(&bin);
    cmd.env("BLUE_PATH", &blue_path)
        .env("RUST_BACKTRACE", "0")
        .env("BLUE_CONFIG", &config)
        .env(
            "XDG_CACHE_HOME",
            env.scratch.join(format!("{column}-cache")),
        )
        .env_remove("BLUE_TIER")
        .env_remove("BLUE_MEMO")
        .env_remove("BLUE_FOLD")
        .env_remove("BLUE_FUSE")
        .env_remove("BLUE_INDEX")
        .env_remove("BLUE_NATIVE")
        .env_remove("BLUE_DOOR")
        .current_dir(&env.scratch)
        .arg("run")
        .arg("--quiet")
        .args(flags);
    if matches!(row.expect, Expect::Value(_)) {
        cmd.arg("--literal");
    }
    cmd.arg(&file);
    let out = match output_within(&mut cmd) {
        Ok(o) => o,
        Err(crashed) => return crashed,
    };
    let raw_err = String::from_utf8_lossy(&out.stderr);
    if let Some(i) = raw_err.find("panicked at ") {
        let msg = raw_err[i..].lines().nth(1).unwrap_or("").trim();
        return Obs::Crashed(format!("panic: {msg}"));
    }
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr: String = String::from_utf8_lossy(&out.stderr)
        .replace(&file.display().to_string(), ROW_FILE)
        .lines()
        .filter(|l| !l.starts_with("blue: formatted "))
        .collect::<Vec<_>>()
        .join("\n");
    if !out.status.success() {
        return cli_failure(&stderr);
    }
    match &row.expect {
        Expect::Value(_) => Obs::Value(stdout.lines().last().unwrap_or("").to_string()),
        _ => Obs::Printed { stdout, ok: true },
    }
}

pub fn cli(env: &mut Env, row: &Row, n: usize) -> Obs {
    let Some(bin) = env.cli.clone() else {
        return Obs::Blind("no `blue` binary: set BLUE_BIN".into());
    };
    if matches!(row.expect, Expect::Value(_)) {
        // The final-value printer is not the literal renderer (G12), so a
        // value row read through it would measure the printer, not the row.
        // The printer has rows of its own (spec/rows/printing.b).
        return Obs::Blind("a value is not observable on stdout; see printing.b".into());
    }
    if let Expect::Leaks(_) | Expect::ClosesAtEnd = row.expect {
        return Obs::Blind(
            "a run's allocations and handles are counted in process, by the walker and VM columns"
                .into(),
        );
    }
    if row.frontend.is_some() {
        return Obs::Blind(
            "a frontend row is a view of a generated schema table, which only the static door is handed"
                .into(),
        );
    }
    if row.bidama.is_some() || row.role.is_some() {
        return Obs::Blind(
            "a bidama or role row is a file a project names, which only the static door is handed"
                .into(),
        );
    }
    let file = env.scratch.join(format!("row-{n}.b"));
    if let Err(e) = std::fs::write(&file, &row.src) {
        return Obs::Blind(format!("cannot write {}: {e}", file.display()));
    }
    let blue_path = std::env::join_paths(&env.roots).expect("BLUE_PATH roots");
    let bounds = env.scratch.join("bounds.yaml");
    if let Err(e) = std::fs::write(&bounds, format!("max_steps: {ROW_STEPS}\n")) {
        return Obs::Blind(format!("cannot write {}: {e}", bounds.display()));
    }
    let mut cmd = Command::new(&bin);
    cmd.env("BLUE_PATH", &blue_path)
        .env("RUST_BACKTRACE", "0")
        .env("BLUE_CONFIG", &bounds)
        .env_remove("BLUE_TIER");
    match &row.expect {
        Expect::Fails(..) | Expect::Prints(_) => {
            cmd.arg("run").arg("--quiet").arg(&file);
        }
        Expect::Formats(_) => {
            cmd.arg("fmt").arg(&file);
        }
        Expect::Diagnoses(_) => {
            cmd.arg("check").arg("--format").arg("json").arg(&file);
        }
        Expect::Fixes(_) => {
            cmd.arg("check").arg("--fix").arg(&file);
        }
        Expect::Shifts(..) => {
            cmd.arg("shift").arg(&file);
        }
        Expect::Facts(_) => {
            cmd.arg("explain").arg("--memory").arg(&file);
        }
        Expect::Value(_) | Expect::Leaks(_) | Expect::ClosesAtEnd => unreachable!("returned above"),
    }
    let out = match output_within(&mut cmd) {
        Ok(o) => o,
        Err(crashed) => return crashed,
    };
    let raw_err = String::from_utf8_lossy(&out.stderr);
    if let Some(i) = raw_err.find("panicked at ") {
        // `thread 'main' panicked at FILE:L:C:\nMESSAGE` — the message is the
        // line after the location, the same text an in-process catch keeps.
        let msg = raw_err[i..].lines().nth(1).unwrap_or("").trim();
        return Obs::Crashed(format!("panic: {msg}"));
    }
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr)
        .into_owned()
        .replace(&file.display().to_string(), ROW_FILE);
    // `run` formats a non-canonical file in place and says so; that line is
    // the door's courtesy, not the program's output.
    let stderr: String = stderr
        .lines()
        .filter(|l| !l.starts_with("blue: formatted "))
        .collect::<Vec<_>>()
        .join("\n");
    match &row.expect {
        Expect::Prints(_) if out.status.success() => Obs::Printed { stdout, ok: true },
        Expect::Fails(..) | Expect::Prints(_) => {
            if out.status.success() {
                Obs::Printed { stdout, ok: true }
            } else {
                cli_failure(&stderr)
            }
        }
        Expect::Formats(_) => {
            if out.status.success() {
                Obs::Text(stdout)
            } else {
                Obs::Failed {
                    stage: Stage::Parse,
                    message: unlocate(stderr.trim_start_matches("blue: ")),
                }
            }
        }
        Expect::Fixes(_) => match std::fs::read_to_string(&file) {
            Ok(t) => Obs::Text(t.trim_end().to_owned()),
            Err(e) => Obs::Blind(format!("cannot read {}: {e}", file.display())),
        },
        Expect::Diagnoses(_) => Obs::Codes(
            stdout
                .lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                // A waived diagnostic is reported with its waiver; the check
                // stage's outcome does not count it.
                .filter(|v| v.get("waiver").is_none_or(serde_json::Value::is_null))
                .filter_map(|v| v.get("code").and_then(|c| c.as_str()).map(str::to_owned))
                .collect(),
        ),
        Expect::Facts(_) => Obs::Facts(stdout.lines().map(str::to_owned).collect()),
        Expect::Shifts(..) => {
            let mut lines = stdout.lines();
            // `███░ checked  (…)`: the ramp, then the rung. A file with no
            // reading prints no ramp.
            let mut first = lines.next().unwrap_or("").split_whitespace();
            let rung = match (first.next(), first.next()) {
                (Some(ramp), Some(r)) if ramp.chars().all(|c| c == '█' || c == '░') => r,
                _ => "none",
            }
            .to_owned();
            let holding = stdout
                .lines()
                .filter(|l| l.trim_start().starts_with('·'))
                .filter_map(|l| l.split('`').nth(1).map(str::to_owned))
                .collect();
            Obs::Shift { rung, holding }
        }
        Expect::Value(_) | Expect::Leaks(_) | Expect::ClosesAtEnd => unreachable!("returned above"),
    }
}

/// How long any child process may run before it counts as a runaway. Long
/// enough for the VM to spend its whole default fuel budget in a debug build
/// (measured ~15 s), so a bounded runaway is reported as bounded.
/// The step budget every column runs rows under: the VM's own runaway guard.
///
/// blue's default is unbounded (a default bound would end long runs that
/// work), so a row whose program never ends — `fn.runaway_is_bounded` — only
/// ends because the suite declares a budget, as any host running code it did
/// not write should. In-process columns get it through
/// `blue_lang_runtime::set_execution_bounds` (see `main`), the `cli` column
/// through a `BLUE_CONFIG` file, so all four refuse at the same count.
pub const ROW_STEPS: usize = tatara_lisp_eval::vm::DEFAULT_FUEL;

pub const CHILD_LIMIT: std::time::Duration = std::time::Duration::from_secs(180);

/// How long the native column waits for hashiru to compile one row: the compile
/// loads the whole compiler first, so it is given more time than a program run,
/// and running past it reads as the compile's, never as the program's runaway.
pub const COMPILE_LIMIT: std::time::Duration = std::time::Duration::from_secs(180);

/// A native row's compile under [`COMPILE_LIMIT`]: past it the row is blind, the
/// message naming the compile; any other failure reads as [`output_within`]'s.
pub fn compile_within(cmd: &mut Command) -> Result<std::process::Output, Obs> {
    use blue_lang_test::bounded::Unbounded;
    match blue_lang_test::bounded::output_within(
        cmd,
        COMPILE_LIMIT,
        std::time::Duration::from_secs(5),
    ) {
        Ok(o) => Ok(o),
        Err(Unbounded::Runaway(l)) => Err(Obs::Blind(format!(
            "native: the compile ran past {l:?}, so the row was not run"
        ))),
        Err(Unbounded::Spawn(e)) => Err(Obs::Blind(e)),
        Err(other) => Err(Obs::Crashed(format!(
            "native: the compile failed: {other:?}"
        ))),
    }
}

pub fn output_within(cmd: &mut Command) -> Result<std::process::Output, Obs> {
    use blue_lang_test::bounded::Unbounded;
    blue_lang_test::bounded::output_within(cmd, CHILD_LIMIT, std::time::Duration::from_secs(5))
        .map_err(|u| match u {
            Unbounded::Spawn(e) => Obs::Blind(e),
            Unbounded::Runaway(l) => Obs::Crashed(format!("runaway: still running after {l:?}")),
            Unbounded::Wait(e) => Obs::Crashed(format!("cannot wait on the child: {e}")),
            Unbounded::Signal(sig) => Obs::Crashed(format!("the process died on signal {sig}")),
            Unbounded::HeldOpen(g) => Obs::Crashed(format!(
                "a process the child left behind held its output open {g:?} after it exited"
            )),
        })
}

pub fn component(env: &mut Env, row: &Row, n: usize) -> Obs {
    let Some(placement) = env.component.clone() else {
        return Obs::Blind(
            Placement::from_env()
                .err()
                .unwrap_or_else(|| "no component".into()),
        );
    };
    if let Some(feature) = &row.feature {
        return Obs::Blind(format!(
            "a `{feature}` row: the component is the core host, built without `{feature}`"
        ));
    }
    if !matches!(row.expect, Expect::Prints(_) | Expect::Fails(..)) {
        return Obs::Blind(format!(
            "a {} row is not a run; the component only runs programs",
            row.expect.kind()
        ));
    }
    if row.frontend.is_some() || row.bidama.is_some() || row.role.is_some() {
        return Obs::Blind(
            "a frontend, bidama or role row is handed only to the static door".into(),
        );
    }
    let dir = env.scratch.join(format!("component-{n}"));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return Obs::Blind(format!("cannot create {}: {e}", dir.display()));
    }
    let file = dir.join(ROW_FILE);
    if let Err(e) = std::fs::write(&file, &row.src) {
        return Obs::Blind(format!("cannot write {}: {e}", file.display()));
    }
    let guest_roots: Vec<String> = (0..env.roots.len())
        .map(|i| format!("/blue-path/{i}"))
        .collect();
    let mut cmd = Command::new(&placement.wasmtime);
    cmd.arg("run")
        .args([
            "-S",
            "inherit-network=y",
            "-S",
            "tcp=y",
            "-S",
            "udp=y",
            "-S",
            "cli-exit-with-code=y",
        ])
        .arg("--dir")
        .arg(format!("{}::/row", dir.display()))
        .arg("--env")
        .arg(format!("BLUE_PATH={}", guest_roots.join(":")))
        .arg("--env")
        .arg("RUST_BACKTRACE=0");
    for (root, guest) in env.roots.iter().zip(&guest_roots) {
        cmd.arg("--dir").arg(format!("{}::{guest}", root.display()));
    }
    cmd.arg(&placement.wasm).arg(format!("/row/{ROW_FILE}"));
    cache_beside(&mut cmd, &env.scratch);
    let out = match output_within(&mut cmd) {
        Ok(o) => o,
        Err(crashed) => return crashed,
    };
    let raw_err = String::from_utf8_lossy(&out.stderr);
    if let Some(i) = raw_err.find("panicked at ") {
        let msg = raw_err[i..].lines().nth(1).unwrap_or("").trim();
        return Obs::Crashed(format!("panic: {msg}"));
    }
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Obs::Printed { stdout, ok: true };
    }
    let stderr = raw_err.replace(&format!("/row/{ROW_FILE}"), ROW_FILE);
    door_failure(&stderr, "blue-component: ")
}

/// wasmtime keeps its compile cache under `$XDG_CACHE_HOME` or `$HOME`; the nix
/// sandbox's `/homeless-shelter` refuses it, so the component points both at
/// the scratch directory every row already writes to.
pub(crate) fn cache_beside(cmd: &mut Command, scratch: &std::path::Path) {
    let cache = scratch.join("wasmtime-cache");
    cmd.env("XDG_CACHE_HOME", &cache).env("HOME", &cache);
}

/// Classify what `blue run` wrote to stderr on a failing exit.
fn cli_failure(stderr: &str) -> Obs {
    door_failure(stderr, "blue: ")
}

fn door_failure(stderr: &str, door: &str) -> Obs {
    let text = stderr.trim();
    let body = text.strip_prefix(door).unwrap_or(text);
    if body.contains("error(s) in the check stage") {
        return Obs::Failed {
            stage: Stage::Check,
            message: codes_in(body).join(" "),
        };
    }
    if let Some(rest) = body.strip_prefix("runtime error: ") {
        // The first line is the error; the lines under it are the call stack
        // (`  at f (row.b:2:3)`), which the in-process columns observe as a
        // separate `Fault` field and a row does not state.
        let mut lines = rest.lines();
        let mut message = unlocate(lines.next().unwrap_or(rest));
        for cause in lines.take_while(|l| l.starts_with("  caused by ")) {
            message.push('\n');
            message.push_str(cause);
        }
        return Obs::Failed {
            stage: Stage::Eval,
            message,
        };
    }
    if let Some(rest) = body.strip_prefix("import error: ") {
        return Obs::Failed {
            stage: Stage::Import,
            message: import_message(rest),
        };
    }
    if let Some(i) = body.find("cannot be formatted, so it is not compiled: ") {
        let rest = &body[i + "cannot be formatted, so it is not compiled: ".len()..];
        let rest = rest.trim_start_matches(|c: char| c == ':' || c.is_ascii_digit());
        return Obs::Failed {
            stage: Stage::Parse,
            message: rest.trim_start().to_owned(),
        };
    }
    if let Some(rest) = body.strip_prefix("parse error: ") {
        return Obs::Failed {
            stage: Stage::Parse,
            message: unlocate(rest),
        };
    }
    Obs::Failed {
        stage: Stage::Eval,
        message: format!("<unclassified> {body}"),
    }
}

/// Whether `ev` observes rows of this kind at all (so a blind reading is the
/// design, not a gap).
pub fn observes(ev: Ev, row: &Row) -> bool {
    if row.frontend.is_some() || row.bidama.is_some() || row.role.is_some() {
        return ev == Ev::Static;
    }
    if row.feature.is_some() && ev == Ev::Component {
        return false;
    }
    if ev == Ev::Scheduled && !schedules(row) {
        return false;
    }
    match (&row.expect, ev) {
        (
            Expect::Value(_),
            Ev::Walker
            | Ev::Vm
            | Ev::Wasm
            | Ev::Memo
            | Ev::Default
            | Ev::Cranelift
            | Ev::Llvm
            | Ev::Scheduled
            | Ev::Native
            | Ev::Ir,
        ) => true,
        (Expect::Leaks(_) | Expect::ClosesAtEnd, Ev::Walker | Ev::Vm) => true,
        (
            Expect::Fails(..),
            Ev::Walker
            | Ev::Vm
            | Ev::Wasm
            | Ev::Cli
            | Ev::Memo
            | Ev::Component
            | Ev::Default
            | Ev::Cranelift
            | Ev::Llvm
            | Ev::Scheduled,
        ) => true,
        (
            Expect::Prints(_),
            Ev::Cli | Ev::Component | Ev::Default | Ev::Scheduled | Ev::Cranelift | Ev::Llvm,
        ) => true,
        (
            Expect::Diagnoses(_) | Expect::Formats(_) | Expect::Fixes(_) | Expect::Shifts(..),
            Ev::Static | Ev::Cli,
        ) => true,
        (Expect::Facts(_), Ev::Static | Ev::Cli) => true,
        _ => false,
    }
}

pub fn native_driver(repo: &Path) -> Option<PathBuf> {
    let on = std::env::var_os("BLUE_CONFORMANCE_NATIVE").is_some();
    (on && cfg!(all(target_os = "linux", target_arch = "x86_64")))
        .then(|| repo.join("gen/native-row.b"))
}

pub fn native(env: &mut Env, row: &Row, n: usize) -> Obs {
    let Some(driver) = env.native.clone() else {
        return Obs::Blind("native runs on x86-64 Linux under BLUE_CONFORMANCE_NATIVE".into());
    };
    let Some(bin) = env.cli.clone() else {
        return Obs::Blind("no `blue` binary: set BLUE_BIN".into());
    };
    if !matches!(row.expect, Expect::Value(_)) {
        return Obs::Blind("the native column observes a value row".into());
    }
    let lowered = match lower_row(env, &bin, row, &format!("native-{n}"), &["ast"]) {
        Ok(p) => p,
        Err(o) => return o,
    };
    let exe = env.scratch.join(format!("native-{n}.elf"));
    let blue_path = std::env::join_paths(&env.roots).expect("BLUE_PATH roots");
    let compiled = match compile_within(
        Command::new(&bin)
            .env("BLUE_PATH", &blue_path)
            .args(["run", "--quiet"])
            .arg(&driver)
            .arg("--")
            .arg(&lowered)
            .arg(&exe)
            .arg("show"),
    ) {
        Ok(o) => o,
        Err(crashed) => return crashed,
    };
    if let Err(not_compiled) = native_compiled(
        compiled.status.code(),
        &String::from_utf8_lossy(&compiled.stderr),
    ) {
        return not_compiled;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)) {
            return Obs::Blind(format!("cannot mark {} executable: {e}", exe.display()));
        }
    }
    match output_within(&mut Command::new(&exe)) {
        Ok(o) => native_ran(o.status.code(), &String::from_utf8_lossy(&o.stdout)),
        Err(crashed) => crashed,
    }
}

pub const NATIVE_REFUSED: i32 = 3;

pub fn native_compiled(code: Option<i32>, stderr: &str) -> Result<(), Obs> {
    match code {
        Some(0) => Ok(()),
        Some(NATIVE_REFUSED) => Err(Obs::Blind(format!(
            "native has no code for this row yet: {}",
            stderr.trim()
        ))),
        Some(c) => Err(Obs::Crashed(format!(
            "native: the compile exited {c}: {}",
            stderr.trim()
        ))),
        None => Err(Obs::Crashed("native: the compile died by a signal".into())),
    }
}

pub fn native_ran(code: Option<i32>, stdout: &str) -> Obs {
    match code {
        Some(0) => Obs::Value(stdout.to_owned()),
        Some(c) => Obs::Crashed(format!("native: the program exited {c}")),
        None => Obs::Crashed("native: the program died by a signal".into()),
    }
}

/// A row's program written to the scratch directory as `<tag>.b` and lowered
/// by `blue <ast_args> FILE` into `<tag>.lisp`, the tree a backend column
/// reads. A project row, or a program that does not lower, is blind.
fn lower_row(
    env: &Env,
    bin: &Path,
    row: &Row,
    tag: &str,
    ast_args: &[&str],
) -> Result<PathBuf, Obs> {
    if row.frontend.is_some() || row.bidama.is_some() || row.role.is_some() {
        return Err(Obs::Blind(
            "a project row is a view only the static door is handed".into(),
        ));
    }
    let file = env.scratch.join(format!("{tag}.b"));
    let lowered = env.scratch.join(format!("{tag}.lisp"));
    std::fs::write(&file, &row.src)
        .map_err(|e| Obs::Blind(format!("cannot write {}: {e}", file.display())))?;
    let blue_path = std::env::join_paths(&env.roots).expect("BLUE_PATH roots");
    let ast = match output_within(
        Command::new(bin)
            .env("BLUE_PATH", &blue_path)
            .args(ast_args)
            .arg(&file),
    ) {
        Ok(o) if o.status.success() => o.stdout,
        Ok(_) => return Err(Obs::Blind(format!("{tag}: the row does not lower"))),
        Err(crashed) => return Err(crashed),
    };
    std::fs::write(&lowered, ast)
        .map_err(|e| Obs::Blind(format!("cannot write {}: {e}", lowered.display())))?;
    Ok(lowered)
}

/// The `ir` column's driver, `gen/ir-row.b`, when `BLUE_CONFORMANCE_IR` asks
/// for the column. kuzushi is pure blue, so it runs on every host.
pub fn ir_driver(repo: &Path) -> Option<PathBuf> {
    std::env::var_os("BLUE_CONFORMANCE_IR")
        .is_some()
        .then(|| repo.join("gen/ir-row.b"))
}

/// B1's IR over one value row: `blue ast --resolved`, then `gen/ir-row.b`,
/// which lowers the core through kuzushi and runs its evaluator. Exit 0 is
/// the value's literal on stdout; exit 3 is kuzushi refusing the row (blind,
/// never counted); any other exit, a reference left live included, is a crash.
/// The call depth kuzushi's evaluator may reach under the ir column: a row deeper
/// than this is refused within seconds on any machine, where the walker's own
/// 100,000 took 20 s here and past the column's 45 s on CI (fn.tail_calls).
pub const IR_CALL_DEPTH: usize = 20_000;

pub fn ir(env: &mut Env, row: &Row, n: usize) -> Obs {
    let Some(driver) = env.ir.clone() else {
        return Obs::Blind("the ir column runs under BLUE_CONFORMANCE_IR".into());
    };
    let Some(bin) = env.cli.clone() else {
        return Obs::Blind("no `blue` binary: set BLUE_BIN".into());
    };
    if !matches!(row.expect, Expect::Value(_)) {
        return Obs::Blind("the ir column observes a value row".into());
    }
    let lowered = match lower_row(env, &bin, row, &format!("ir-{n}"), &["ast", "--resolved"]) {
        Ok(p) => p,
        Err(o) => return o,
    };
    let bound = lowered.with_file_name(format!("ir-{n}-depth.yaml"));
    if let Err(e) = std::fs::write(&bound, format!("max_call_depth: {IR_CALL_DEPTH}\n")) {
        return Obs::Blind(format!("cannot write the ir depth bound: {e}"));
    }
    let blue_path = std::env::join_paths(&env.roots).expect("BLUE_PATH roots");
    let run = match output_within(
        Command::new(&bin)
            .env("BLUE_PATH", &blue_path)
            .env("BLUE_CONFIG", &bound)
            .args(["run", "--quiet"])
            .arg(&driver)
            .arg("--")
            .arg(&lowered)
            .stdin(std::process::Stdio::null()),
    ) {
        Ok(o) => o,
        Err(crashed) => return crashed,
    };
    let stderr = String::from_utf8_lossy(&run.stderr);
    match run.status.code() {
        Some(0) => {
            let shown = String::from_utf8_lossy(&run.stdout);
            let shown = shown.trim_end();
            Obs::Value(
                shown
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .map_or_else(|| shown.to_owned(), str::to_owned),
            )
        }
        Some(3) => Obs::Blind(format!("kuzushi refuses the row: {}", stderr.trim())),
        Some(code) => Obs::Crashed(format!("ir: exited {code}: {}", stderr.trim())),
        None => Obs::Crashed("ir: the driver died by a signal".into()),
    }
}

pub fn leaks(env: &mut Env, row: &Row, run: fn(&mut Env, &Row) -> Obs) -> Obs {
    let was = SWEEPING.with(|s| s.replace(true));
    let got = measure(env, row, run);
    SWEEPING.with(|s| s.set(was));
    got
}

fn measure(env: &mut Env, row: &Row, run: fn(&mut Env, &Row) -> Obs) -> Obs {
    let probe = Row {
        expect: Expect::Value(String::new()),
        ..row.clone()
    };
    let first = run(env, &probe);
    if !matches!(first, Obs::Value(_)) {
        return first;
    }
    drop(first);
    let mut least: Option<i64> = None;
    for _ in 0..5 {
        let Some(before) = blue_lang_runtime::alloc::allocations() else {
            return Obs::Blind("this binary does not count allocations".into());
        };
        drop(run(env, &probe));
        let Some(after) = blue_lang_runtime::alloc::allocations() else {
            return Obs::Blind("this binary does not count allocations".into());
        };
        let kept = after.since(before).retained();
        least = Some(least.map_or(kept, |l| l.min(kept)));
    }
    Obs::Value(format!("leaks {}", least.unwrap_or(0).max(0)))
}

pub fn closes(env: &mut Env, row: &Row, run: fn(&mut Env, &Row) -> Obs) -> Obs {
    let probe = Row {
        expect: Expect::Value(String::new()),
        ..row.clone()
    };
    let before = blue_lang_runtime::handles::open();
    let got = run(env, &probe);
    if !matches!(got, Obs::Value(_)) {
        return got;
    }
    drop(got);
    Obs::Value(format!(
        "open {}",
        blue_lang_runtime::handles::open() - before
    ))
}

pub static SWEPT: std::sync::Mutex<Vec<(String, &'static str, i64)>> =
    std::sync::Mutex::new(Vec::new());

thread_local! {
    static SWEEPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn sweeping() -> bool {
    std::env::var_os("BLUE_CONFORMANCE_LEAKS").is_some()
}

fn sweep(env: &mut Env, row: &Row, ev: &'static str, run: fn(&mut Env, &Row) -> Obs) {
    if !sweeping()
        || !matches!(row.expect, Expect::Value(_))
        || !row.pending.is_empty()
        || SWEEPING.with(std::cell::Cell::get)
    {
        return;
    }
    let probe = Row {
        expect: Expect::Leaks(0),
        ..row.clone()
    };
    let got = leaks(env, &probe, run);
    if let Obs::Value(v) = got {
        if let Some(bytes) = v.strip_prefix("leaks ").and_then(|b| b.parse().ok()) {
            SWEPT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((row.id.clone(), ev, bytes));
        }
    }
}
