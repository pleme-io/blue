//! Reading `spec/rows/*.b` into [`Row`]s.
//!
//! A row file is blue source that is **parsed, never evaluated**. Each
//! top-level form is one call:
//!
//! ```text
//! row(ID, SRC, EXPECTATION, OPTION...)
//! ```
//!
//! Parsing rather than evaluating is deliberate. The rows are the yardstick
//! every evaluator is measured against, so reading them must not depend on any
//! evaluator being right — only on the parser, which every stage shares. A
//! future self-hosted blue reads the same files the same way.
//!
//! Anything that is not a well-formed row is refused **by name, per row**: one
//! malformed row fails the run and names itself, and every valid sibling is
//! still run and reported. A file-level refusal would hide how much of the
//! suite still holds.

use std::path::{Path, PathBuf};

use blue_lang_syntax::{Atom, Sexp};

/// Which evaluator (or door) an observation came from.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Ev {
    /// The tree-walker behind `blue run`: `pipeline::run_framed_accounted`,
    /// naming each definition's `def_hash` as `blue run` does. Stage 0: every
    /// other evaluator is compared against it.
    Walker,
    /// The bytecode VM: the same check and erasure, then batched expansion and
    /// `tatara_lisp_eval::vm` (`Interpreter::eval_program_vm`).
    Vm,
    /// The WASM surface's ABI (`blue_lang_wasm::eval_tagged`), observed at the
    /// resolution the ABI has: an integer, "not an integer", or an error.
    Wasm,
    /// The shipped `blue` binary, as a subprocess: the only door where output
    /// and the command-line surfaces (`fmt`, `check`, `shift`) are observable.
    Cli,
    /// The static stages every evaluator shares: parse, check, format and the
    /// blueshift reading, called in-process.
    Static,
    /// The tree-walker with the memo on (`blue_lang_mondou::recall`), every
    /// pure call's result stored whatever it cost, run twice over one fresh
    /// store: cold, then warm from disk. Both runs must agree with each other
    /// and with stage 0.
    Memo,
    Component,
    /// The shipped `blue` binary as a user runs it: no step bound and every
    /// default on (the fold, fusion, the membership index, the planners), a
    /// wall-clock limit as its only guard. The one column where the defaults
    /// that stand down under a step bound run (docs/FACTS.md C2).
    Default,
    Native,
    /// The `default` column on four schedulers (`schedulers: 4` in its
    /// BlueConfig): A-parity of docs/ASYNC.md, a program's answers equal at
    /// one scheduler and at n. Only rows a scheduler count can reach, ones
    /// that start a process or map, are run; the rest are blind.
    Scheduled,
    /// B1's IR: a value row's resolved core (`blue ast --resolved`) lowered by
    /// kuzushi (A-normal form, closure conversion, Perceus with borrowed
    /// parameters) and run by kuzushi's own evaluator through `gen/ir-row.b`.
    /// A row kuzushi refuses is blind; a row it accepts must give the walker's
    /// value with no reference left live. Blind unless `BLUE_CONFORMANCE_IR`
    /// is set; its passing count is the ratchet `gen/ir-rows.baseline`.
    Ir,
    /// B4: the `default` column on the `blue-heapless` host with `--door
    /// cranelift`, every named function answered from Cranelift-compiled
    /// control flow. Blind unless `BLUE_BIN_HEAPLESS` names that host; a row
    /// it runs must agree, and its passing count is the ratchet
    /// `spec/cranelift.baseline`.
    Cranelift,
    /// B5: the same column with `--door llvm`, the plan compiled by the
    /// libLLVM `BLUE_LIBLLVM` names. Blind unless both are set; its passing
    /// count is the ratchet `spec/llvm.baseline`.
    Llvm,
}

impl Ev {
    pub const ALL: [Ev; 13] = [
        Ev::Walker,
        Ev::Vm,
        Ev::Wasm,
        Ev::Cli,
        Ev::Static,
        Ev::Memo,
        Ev::Component,
        Ev::Default,
        Ev::Native,
        Ev::Scheduled,
        Ev::Ir,
        Ev::Cranelift,
        Ev::Llvm,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Ev::Walker => "walker",
            Ev::Vm => "vm",
            Ev::Wasm => "wasm",
            Ev::Cli => "cli",
            Ev::Static => "static",
            Ev::Memo => "memo",
            Ev::Component => "component",
            Ev::Default => "default",
            Ev::Native => "native",
            Ev::Scheduled => "scheduled",
            Ev::Ir => "ir",
            Ev::Cranelift => "cranelift",
            Ev::Llvm => "llvm",
        }
    }

    fn parse(name: &str) -> Option<Ev> {
        Ev::ALL.into_iter().find(|e| e.name() == name)
    }
}

/// Where a failure is expected to stop the program.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Stage {
    Parse,
    Import,
    Check,
    Eval,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Parse => "parse",
            Stage::Check => "check",
            Stage::Import => "import",
            Stage::Eval => "eval",
        }
    }

    fn parse(name: &str) -> Option<Stage> {
        [Stage::Parse, Stage::Import, Stage::Check, Stage::Eval]
            .into_iter()
            .find(|s| s.name() == name)
    }
}

/// What a row expects.
#[derive(Clone, Debug)]
pub enum Expect {
    /// `value("[1, 2]")`: the program's final value, rendered as its blue
    /// literal by blue's own `to_s` literal renderer (okite D0006).
    Value(String),
    /// `fails(:eval, "division by zero")`: the program stops at that stage,
    /// and the message contains the text. For `:check` the text is a rule
    /// code (`"B0001"`).
    Fails(Stage, String),
    /// `prints("hi\n")`: exactly this on stdout, and a clean exit.
    Prints(String),
    /// `diagnoses(["B0002"])`: the check stage reports exactly these codes,
    /// warnings included, in order of appearance.
    Diagnoses(Vec<String>),
    /// `formats("x = 1\n")`: the one formatting of the source is this text,
    /// and formatting it again changes nothing.
    Formats(String),
    /// `fixes("find([1], (x) -> x)\n")`: `blue check --fix` leaves this text.
    Fixes(String),
    /// `shifts("annotated", ["loose"])`: the blueshift reading is this rung,
    /// and these declarations are what hold it back.
    Shifts(String, Vec<String>),
    /// `facts(["f: last_use x (+ x 1)"])`: the ownership facts kuzushi reads
    /// from the resolved tree, one line each, in order (docs/PURE-BLUE.md M1).
    Facts(Vec<String>),
    Leaks(i64),
    ClosesAtEnd,
}

impl Expect {
    pub fn kind(&self) -> &'static str {
        match self {
            Expect::Value(_) => "value",
            Expect::Fails(..) => "fails",
            Expect::Prints(_) => "prints",
            Expect::Diagnoses(_) => "diagnoses",
            Expect::Formats(_) => "formats",
            Expect::Fixes(_) => "fixes",
            Expect::Shifts(..) => "shifts",
            Expect::Facts(_) => "facts",
            Expect::Leaks(_) => "leaks",
            Expect::ClosesAtEnd => "closes_at",
        }
    }
}

/// `pending("G12")` or `pending("G16", "wasm")`: the row states the DESTINATION
/// behaviour, which the named gap has not reached yet — on every evaluator, or
/// on one.
#[derive(Clone, Debug)]
pub struct Pending {
    pub gap: String,
    pub on: Option<Ev>,
    pub flaky: bool,
    pub misses: Option<Expect>,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub file: String,
    pub id: String,
    pub src: String,
    pub expect: Expect,
    pub pending: Vec<Pending>,
    /// `position("checked")`: the blueshift rung this behaviour applies at.
    /// The runner measures the program's rung and refuses a row whose program
    /// does not sit where it says.
    pub position: Option<String>,
    /// `covers("builtin:append", "form:x = 5", …)`: the registry rows this row
    /// specifies. The missing-row gate reads these.
    pub covers: Vec<String>,
    /// `host()`: the program reaches a host effect (files, processes, the
    /// clock). The WASM surface is blind to such a row in this build; see
    /// `eval::wasm`.
    pub host: bool,
    /// `isolate()`: the program may take its evaluator down with it (a stack
    /// overflow aborts the OS process; a runaway never returns). The row runs
    /// in a child process with a time limit, and a death is an observation.
    pub isolate: bool,
    pub frontend: Option<String>,
    /// `bidama("kagi")`: the program is the source of that bidama, as the
    /// rules that judge a bidama's own file (B0056–B0060) see it; the static
    /// door checks it, the cli door is blind to it.
    pub bidama: Option<String>,
    /// `role("generator")`: the program is the program of that project row
    /// (`generator`, `service`, or a `binding` service), as the project-point
    /// rules (B0085-B0087) see it; the static door checks it.
    pub role: Option<String>,
    pub feature: Option<String>,
}

impl Row {
    /// The pending mark that applies to `ev`, if any.
    pub fn pending_on(&self, ev: Ev) -> Option<&Pending> {
        self.pending.iter().find(|p| p.on.is_none_or(|on| on == ev))
    }
}

/// Every row file, sorted, so a report is reproducible.
pub fn row_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| {
            panic!(
                "{} must exist: it is the specification ({e})",
                dir.display()
            )
        })
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "b"))
        .collect();
    files.sort();
    files
}

/// Read every row. Returns the rows and, separately, every refusal.
pub fn load(dir: &Path) -> (Vec<Row>, Vec<String>) {
    let mut rows = Vec::new();
    let mut refusals = Vec::new();
    for path in row_files(dir) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                refusals.push(format!("{name}: unreadable: {e}"));
                continue;
            }
        };
        let forms = match blue_lang_syntax::parse_program(&text) {
            Ok(f) => f,
            Err(e) => {
                // A file that does not parse has no rows to refuse one by one.
                refusals.push(format!("{name}: does not parse: {e}"));
                continue;
            }
        };
        for (i, form) in forms.iter().enumerate() {
            match row_of(&name, form) {
                Ok(row) => rows.push(row),
                Err(why) => refusals.push(format!("{name}: form {}: {why}", i + 1)),
            }
        }
    }
    (rows, refusals)
}

fn str_of(s: &Sexp) -> Option<String> {
    blue_lang_syntax::constant_text(s)
}

fn head_of(s: &Sexp) -> Option<(&str, &[Sexp])> {
    match s {
        Sexp::List(items) => match items.split_first() {
            Some((Sexp::Atom(Atom::Symbol(h)), rest)) => Some((h.as_str(), rest)),
            _ => None,
        },
        _ => None,
    }
}

/// A blue list literal of strings, `["a", "b"]`, which lowers to `(list …)`.
fn strings_of(s: &Sexp) -> Option<Vec<String>> {
    let (head, items) = head_of(s)?;
    if head != "list" {
        return None;
    }
    items.iter().map(str_of).collect()
}

fn one_str(what: &str, args: &[Sexp]) -> Result<String, String> {
    match args {
        [s] => str_of(s).ok_or_else(|| format!("{what}(…) takes one string")),
        _ => Err(format!("{what}(…) takes one string")),
    }
}

fn expect_of(s: &Sexp) -> Result<Expect, String> {
    let (head, args) = head_of(s).ok_or("the third argument must be an expectation call")?;
    Ok(match head {
        "value" => Expect::Value(one_str("value", args)?.to_owned()),
        "leaks" => match args {
            [Sexp::Atom(Atom::Int(n))] => Expect::Leaks(*n),
            _ => return Err("leaks(N) takes one integer, the bytes a run may leave live".into()),
        },
        "closes_at" => match args {
            [Sexp::Atom(Atom::Keyword(k))] if k == "end" => Expect::ClosesAtEnd,
            _ => {
                return Err(
                    "closes_at(:end): every handle the run opens is closed when it ends".into(),
                )
            }
        },
        "prints" => Expect::Prints(one_str("prints", args)?.to_owned()),
        "formats" => Expect::Formats(one_str("formats", args)?.to_owned()),
        "fixes" => Expect::Fixes(one_str("fixes", args)?.to_owned()),
        "fails" => match args {
            [Sexp::Atom(Atom::Keyword(k)), needle] => Expect::Fails(
                Stage::parse(k).ok_or_else(|| {
                    format!("fails(:{k}, …): the stage is one of :parse, :check, :import, :eval")
                })?,
                str_of(needle)
                    .ok_or("fails(:stage, TEXT): TEXT is a string")?
                    .to_owned(),
            ),
            _ => return Err("fails(:stage, \"text\")".into()),
        },
        "diagnoses" => match args {
            [codes] => Expect::Diagnoses(
                strings_of(codes).ok_or("diagnoses([\"B0001\", …]) takes a list of codes")?,
            ),
            _ => return Err("diagnoses([\"B0001\", …]) takes a list of codes".into()),
        },
        "shifts" => match args {
            [rung, holding] => Expect::Shifts(
                str_of(rung).ok_or("shifts(RUNG, [NAME, …])")?.to_owned(),
                strings_of(holding).ok_or("shifts(RUNG, [NAME, …])")?,
            ),
            _ => return Err("shifts(\"rung\", [\"name\", …])".into()),
        },
        "facts" => match args {
            [facts] => Expect::Facts(
                strings_of(facts)
                    .ok_or("facts([\"f: last_use x (+ x 1)\", …]) takes a list of facts")?,
            ),
            _ => return Err("facts([\"f: last_use x (+ x 1)\", …]) takes a list of facts".into()),
        },
        other => return Err(format!("`{other}` is not an expectation")),
    })
}

/// `doctests()`: the program's `@doc` and `@moduledoc` examples, appended
/// so the program's value is the list of their checks, `[true, …]` when every
/// example holds. Each evaluator runs the examples as it runs the program.
fn with_doctests(src: &str) -> Result<String, String> {
    use blue_lang_syntax::doc::{documented, examples, moduledoc_text, Step};
    let forms = blue_lang_syntax::parse_program_documented(src).map_err(|e| e.to_string())?;
    let mut setup = String::new();
    let mut checks = Vec::new();
    for f in &forms {
        let Some(text) = documented(f).map(|(t, _)| t).or_else(|| moduledoc_text(f)) else {
            continue;
        };
        for example in examples(text) {
            for (_, step) in example.steps {
                match step {
                    Step::Run(code) => {
                        setup.push_str(&code);
                        setup.push('\n');
                    }
                    Step::Check { expr, value } => checks.push(format!("({expr}) == ({value})")),
                }
            }
        }
    }
    if checks.is_empty() {
        return Err("doctests(): the program has no example".into());
    }
    Ok(format!("{src}\n{setup}[{}]\n", checks.join(", ")))
}

const RUNGS: [&str; 4] = ["dynamic", "annotated", "checked", "restricted"];

fn row_of(file: &str, form: &Sexp) -> Result<Row, String> {
    let (head, args) = head_of(form).ok_or("a row file holds only row(…) calls")?;
    if head != "row" {
        return Err(format!(
            "`{head}(…)` is not a row; a row file holds only row(…) calls"
        ));
    }
    let [id, src, expect, options @ ..] = args else {
        return Err("row(ID, SRC, EXPECTATION, OPTION...) needs at least three arguments".into());
    };
    let id = str_of(id).ok_or("the row id is a string")?.to_owned();
    let label = |why: String| format!("row \"{id}\": {why}");
    let src = str_of(src)
        .ok_or_else(|| label("the program is a string".into()))?
        .to_owned();
    let expect = expect_of(expect).map_err(label)?;
    let mut row = Row {
        file: file.to_owned(),
        id: id.clone(),
        src,
        expect,
        pending: Vec::new(),
        position: None,
        covers: Vec::new(),
        host: false,
        isolate: false,
        frontend: None,
        bidama: None,
        role: None,
        feature: None,
    };
    for option in options {
        let (name, args) = head_of(option).ok_or_else(|| label("an option is a call".into()))?;
        match name {
            "pending" | "flaky" => {
                let flaky = name == "flaky";
                let (gap, on, misses) = match args {
                    [gap] => (gap, None, None),
                    [gap, on] if str_of(on).is_some() => (gap, Some(on), None),
                    [gap, miss] => (gap, None, Some(miss)),
                    [gap, on, miss] => (gap, Some(on), Some(miss)),
                    _ => {
                        return Err(label(format!(
                            "{name}(GAP), {name}(GAP, EVALUATOR), {name}(GAP, MISS) or {name}(GAP, EVALUATOR, MISS)"
                        )))
                    }
                };
                let gap = str_of(gap)
                    .ok_or_else(|| label("pending(\"G12\"): the gap is a string".into()))?
                    .to_owned();
                let misses = misses
                    .map(|m| {
                        expect_of(m).map_err(|why| {
                            label(format!(
                                "{name}({gap:?}, MISS): the miss is an expectation, value(…) or fails(:stage, …) ({why})"
                            ))
                        })
                    })
                    .transpose()?;
                let on = match on {
                    None => None,
                    Some(e) => {
                        let e =
                            str_of(e).ok_or_else(|| label("the evaluator is a string".into()))?;
                        Some(Ev::parse(&e).ok_or_else(|| {
                            label(format!(
                                "`{e}` is not an evaluator: walker, vm, wasm, cli, static"
                            ))
                        })?)
                    }
                };
                row.pending.push(Pending {
                    gap,
                    on,
                    flaky,
                    misses,
                });
            }
            "position" => {
                let p = one_str("position", args).map_err(label)?;
                if !RUNGS.contains(&p.as_str()) {
                    return Err(label(format!(
                        "position(\"{p}\"): the rung is one of {}",
                        RUNGS.join(", ")
                    )));
                }
                row.position = Some(p.to_owned());
            }
            "covers" => {
                for a in args {
                    row.covers.push(
                        str_of(a)
                            .ok_or_else(|| label("covers(…) takes strings".into()))?
                            .to_owned(),
                    );
                }
            }
            "frontend" => row.frontend = Some(one_str("frontend", args).map_err(label)?.to_owned()),
            "bidama" => row.bidama = Some(one_str("bidama", args).map_err(label)?.to_owned()),
            "role" => row.role = Some(one_str("role", args).map_err(label)?.to_owned()),
            "feature" => row.feature = Some(one_str("feature", args).map_err(label)?.to_owned()),
            "doctests" if args.is_empty() => row.src = with_doctests(&row.src).map_err(label)?,
            "host" if args.is_empty() => row.host = true,
            "isolate" if args.is_empty() => row.isolate = true,
            other => return Err(label(format!("`{other}(…)` is not a row option"))),
        }
    }
    Ok(row)
}
