//! The proof posture's wire (RG.0 of docs/RATTLE.md): the facts of one
//! checked file, handed to the judge written in blue (`zenbu/cli/rigor.b`,
//! read from the distribution as every `zenbu/cli` program is), which resolves
//! each def's posture and gives the verdict.

use std::path::Path;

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

fn gather(facts: &mut Json, checked: &Checked) {
    let (modules, refused) = blue_lang_ir::lower_each(checked);
    facts["gathered"] = json!(true);
    facts["unlowered"] = refused
        .iter()
        .map(|(name, why)| json!({"name": name, "why": why.to_string()}))
        .collect();
    facts["goals"] = blue_lang_ir::goals(&modules)
        .iter()
        .map(|g| json!({"function": g.function, "op": g.op, "claim": g.claim}))
        .collect();
}

type Judge = blue_lang_runtime::hosted::Hosted<()>;

fn budget() -> tatara_lisp_eval::vm::Budget {
    tatara_lisp_eval::vm::Budget {
        fuel: Some(blue_lang_runtime::project_rules::RULE_STEPS),
        max_depth: Some(blue_lang_runtime::execution_bounds().max_call_depth),
        quantum: None,
    }
}

const JUDGE: &str = "rigor.b";

fn source() -> Result<String, String> {
    static TEXT: std::sync::OnceLock<Result<String, String>> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| crate::program(JUDGE).2.map_err(|e| e.to_string()))
        .clone()
}

fn load() -> Result<Judge, String> {
    let text = source()?;
    blue_lang_runtime::hosted::load_hosted_in_frame(
        uses::Entry {
            path: Some(Path::new("zenbu/cli/rigor.b")),
            text: &text,
        },
        &uses::NoLoader,
        &mut (),
        |_| {},
        &blue_lang_runtime::project_rules::permits,
        budget(),
    )
    .map_err(|e| format!("{e:?}"))
}

fn judge(judge: &mut Judge, facts: &Json) -> Result<Json, String> {
    let said = judge
        .call_budgeted(
            "judge",
            vec![tatara_lisp_eval::Value::Str(facts.to_string().into())],
            &mut (),
            budget(),
        )
        .map_err(|e| e.to_string())?;
    match said {
        tatara_lisp_eval::Value::Str(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
        other => Err(format!("the judge answered {}", other.type_name())),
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
    let said = load().and_then(|mut j| {
        let said = judge(&mut j, &facts)?;
        if said["lower"] == json!(true) {
            gather(&mut facts, checked);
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
