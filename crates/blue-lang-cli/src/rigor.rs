//! The proof posture's wire (RG.0 of docs/RATTLE.md): the facts of one
//! checked file, handed to the judge written in blue (`zenbu/cli/rigor.b`,
//! read from the distribution as every `zenbu/cli` program is), which resolves
//! each def's posture and gives the verdict.

use std::path::Path;

use blue_lang_ir::{Callee, Claim, Const, Function, Inst, Terminator};
use blue_lang_runtime::pipeline::Checked;
use blue_lang_runtime::uses::{self, ResolvedProgram};
use blue_lang_syntax::doc;
use serde_json::{json, Value as Json};
use tatara_lisp::Spanned;

/// What the judge said about one file.
#[derive(Default)]
pub struct Verdict {
    pub lines: Vec<String>,
    pub refused: Vec<(String, String)>,
}

impl Verdict {
    pub fn ok(&self) -> bool {
        self.refused.is_empty()
    }
}

fn attributes(form: &Spanned) -> (Option<Json>, &Spanned) {
    let mut at = form;
    let mut posture = None;
    while let Some(inner) = doc::attributed(at) {
        if let Some(p) = doc::proof(at) {
            posture = Some(json!({"mode": p.mode, "why": p.why}));
        }
        at = inner;
    }
    (posture, doc::documented(at).map_or(at, |(_, d)| d))
}

fn declarations(file: &Path, src: &str, checked: &Checked) -> Json {
    let module = checked
        .program
        .file(ResolvedProgram::ENTRY)
        .and_then(|f| f.package.clone())
        .unwrap_or_else(|| "%root".to_string());
    let mut defs = Vec::new();
    let mut file_posture = Json::Null;
    for form in blue_lang_syntax::parse_program_documented(src).unwrap_or_default() {
        let (posture, inner) = attributes(&form);
        if doc::moduledoc_text(inner).is_some() {
            file_posture = posture.unwrap_or(Json::Null);
        } else if let Some(name) = doc::defined_name(inner) {
            let (line, _) = blue_lang_syntax::Span::line_col(src, inner.span.start);
            defs.push(json!({"name": format!("{module}/{name}"), "line": line, "proof": posture}));
        }
    }
    json!({
        "file": file.display().to_string(),
        "project": blue_lang_pkg::capabilities::proof_for(file),
        "posture": file_posture,
        "defs": defs,
        "gathered": false,
        "unlowered": [],
        "goals": [],
    })
}

/// A claim as the prover reads it.
fn claim(goal: &blue_lang_ir::Goal) -> Json {
    let block = goal.block;
    match &goal.claim {
        Claim::Fits { result } => json!({"kind": "fits", "value": result, "block": block}),
        Claim::NonZero { value } => json!({"kind": "nonzero", "value": value, "block": block}),
        Claim::AtLeast { list, items } => {
            json!({"kind": "at_least", "value": list, "items": items, "block": block})
        }
        Claim::Within { value, low, high } => {
            json!({"kind": "within", "value": value, "low": low, "high": high, "block": block})
        }
        Claim::Unreached { .. } => json!({"kind": "unreached", "value": null, "block": block}),
        Claim::Bytes { list } => json!({"kind": "bytes", "value": list, "block": block}),
        Claim::Reads { text, what } => {
            json!({"kind": "reads", "value": text, "what": what, "block": block})
        }
        Claim::Has { record, field } => {
            json!({"kind": "has", "value": record, "field": field, "block": block})
        }
    }
}

/// An instruction as the prover reads it: the value it makes, the word, and
/// what it reads. One left out makes a value the prover cannot see into.
fn instruction(inst: &Inst) -> Option<Json> {
    match inst {
        Inst::Const {
            to,
            value: Const::Int(n),
            ..
        } => Some(json!({"to": to, "op": "const", "value": n})),
        Inst::Const {
            to,
            value: Const::Str(s),
            ..
        } => Some(json!({"to": to, "op": "const", "value": s})),
        Inst::Map { to, pairs, .. }
        | Inst::MakeRecord {
            to, fields: pairs, ..
        } => {
            let (keys, args): (Vec<_>, Vec<_>) = pairs.iter().cloned().unzip();
            Some(json!({"to": to, "op": "record", "keys": keys, "args": args}))
        }
        Inst::List { to, items, .. } => Some(json!({"to": to, "op": "list", "args": items})),
        Inst::Call {
            to,
            callee: Callee::Builtin(word),
            args,
            ..
        } => Some(json!({"to": to, "op": word, "args": args})),
        _ => None,
    }
}

fn terminator(term: &Terminator) -> Json {
    match term {
        Terminator::Jump { to, .. } => json!({"kind": "jump", "to": to}),
        Terminator::Branch {
            cond,
            then,
            otherwise,
        } => json!({"kind": "branch", "test": cond, "then": then.0, "otherwise": otherwise.0}),
        Terminator::SwitchTag {
            arms, otherwise, ..
        } => json!({
            "kind": "switch",
            "to": arms.iter().map(|(_, b)| *b).chain(*otherwise).collect::<Vec<_>>(),
        }),
        Terminator::Ret { .. } | Terminator::Raise { .. } | Terminator::Refused { .. } => {
            json!({"kind": "leaves"})
        }
    }
}

fn function(f: &Function) -> Json {
    let ints: serde_json::Map<String, Json> = f
        .types
        .iter()
        .filter(|(_, ty)| **ty == blue_lang_check::Ty::Int)
        .map(|(v, _)| (v.to_string(), json!("Int")))
        .collect();
    json!({
        "name": f.name,
        "params": f.blocks.first().map(|b| &b.param_values),
        "types": ints,
        "blocks": f.blocks.iter().map(|b| json!({
            "insts": b.insts.iter().filter_map(instruction).collect::<Vec<_>>(),
            "term": terminator(&b.term),
            "catch": b.catch,
        })).collect::<Vec<_>>(),
    })
}

/// What the prover (`zenbu/cli/prover.b`) says of each goal, asked one
/// function at a time under its own budget: a function the prover fails on is
/// unread, and no other function loses by it. A prover that does not load is
/// said, never read as a prover that paid nothing.
fn answers(
    modules: &[blue_lang_ir::Module],
    goals: &[blue_lang_ir::Goal],
) -> Result<Vec<Json>, String> {
    let mut out = vec![json!("unread"); goals.len()];
    let mut prover = load("prover.b")?;
    for f in modules.iter().flat_map(|m| &m.functions) {
        let own: Vec<usize> = (0..goals.len())
            .filter(|i| goals[*i].function == f.name)
            .collect();
        if own.is_empty() {
            continue;
        }
        let asked = json!({
            "functions": [function(f)],
            "goals": own.iter().map(|i| json!({
                "function": f.name,
                "claim": claim(&goals[*i]),
            })).collect::<Vec<_>>(),
        });
        if let Ok(Json::Array(said)) = call(&mut prover, "answers", &asked) {
            for (i, word) in own.iter().zip(said) {
                out[*i] = word;
            }
        }
    }
    Ok(out)
}

fn gather(facts: &mut Json, checked: &Checked) -> Result<(), String> {
    let (modules, refused) = blue_lang_ir::lower_each(checked);
    let goals = blue_lang_ir::goals(&modules);
    let said = answers(&modules, &goals)?;
    facts["gathered"] = json!(true);
    facts["unlowered"] = refused
        .iter()
        .map(|(name, why)| json!({"name": name, "why": why.to_string()}))
        .collect();
    facts["goals"] = goals
        .iter()
        .zip(said)
        .map(|(g, said)| {
            json!({
                "function": g.function,
                "op": g.op,
                "claim": g.claim.to_string(),
                "said": said,
            })
        })
        .collect();
    Ok(())
}

type Judge = blue_lang_runtime::hosted::Hosted<()>;

fn budget() -> tatara_lisp_eval::vm::Budget {
    tatara_lisp_eval::vm::Budget {
        fuel: Some(blue_lang_runtime::project_rules::RULE_STEPS),
        max_depth: Some(blue_lang_runtime::execution_bounds().max_call_depth),
        quantum: None,
    }
}

/// The judge or the prover, with the packages it uses.
fn load(name: &str) -> Result<Judge, String> {
    let (path, packages, text) = crate::program(name);
    let text = text.map_err(|e| e.to_string())?;
    blue_lang_runtime::hosted::load_hosted_in_frame(
        uses::Entry {
            path: Some(Path::new(&path)),
            text: &text,
        },
        &packages,
        &mut (),
        |_| {},
        &blue_lang_runtime::project_rules::permits,
        budget(),
    )
    .map_err(|e| format!("{e:?}"))
}

fn judge(judge: &mut Judge, facts: &Json) -> Result<Json, String> {
    call(judge, "judge", facts)
}

fn call(program: &mut Judge, word: &str, facts: &Json) -> Result<Json, String> {
    let said = program
        .call_budgeted(
            word,
            vec![tatara_lisp_eval::Value::Str(facts.to_string().into())],
            &mut (),
            budget(),
        )
        .map_err(|e| e.to_string())?;
    match said {
        tatara_lisp_eval::Value::Str(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
        other => Err(format!("`{word}` answered {}", other.type_name())),
    }
}

fn declares(facts: &Json) -> bool {
    !facts["project"].is_null()
        || !facts["posture"].is_null()
        || facts["defs"]
            .as_array()
            .is_some_and(|defs| defs.iter().any(|d| !d["proof"].is_null()))
}

/// The verdict on `file`: the judge resolves every def's posture from the
/// declarations, and when one is not off it reads the goals the IR lifts. A
/// file nothing declares a posture for asks no judge, so a blue with no
/// distribution, as a bidama's build runs, still checks it.
pub fn verdict(file: &Path, src: &str, checked: &Checked) -> Verdict {
    let mut facts = declarations(file, src, checked);
    if !declares(&facts) {
        return Verdict::default();
    }
    let said = load("rigor.b").and_then(|mut j| {
        let said = judge(&mut j, &facts)?;
        if said["lower"] == json!(true) {
            gather(&mut facts, checked)?;
            return judge(&mut j, &facts);
        }
        Ok(said)
    });
    match said {
        Ok(s) => Verdict {
            lines: strings(&s["lines"]),
            refused: s["refused"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| (string(&r["def"]), string(&r["text"])))
                .collect(),
        },
        Err(why) => Verdict {
            lines: Vec::new(),
            refused: vec![(
                "%judge".to_string(),
                format!("{}: the proof judge failed: {why}", file.display()),
            )],
        },
    }
}

fn string(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array().into_iter().flatten().map(string).collect()
}
