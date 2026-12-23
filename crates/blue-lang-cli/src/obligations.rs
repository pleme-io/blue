use std::path::{Path, PathBuf};
use std::process::ExitCode;

use blue_lang_check::obligations::{Refusal, OBLIGATIONS};
use blue_lang_check::relations::{CANDIDATES, KINDS, RELATIONS};
use blue_lang_check::RULES;
use serde_json::{json, Value as Json};

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObligationsCmd {
    List {
        json: bool,
    },
    Facts {
        root: PathBuf,
        dirs: Vec<String>,
    },
    Discover {
        root: PathBuf,
        dirs: Vec<String>,
        json: bool,
        check: Option<PathBuf>,
    },
    History {
        file: PathBuf,
        backfill: bool,
    },
}

#[must_use]
pub fn registry() -> Json {
    json!({
        "obligations": OBLIGATIONS.iter().map(|o| json!({
            "id": o.id,
            "code": match o.refusal { Refusal::Code(c) => Some(c.as_str()), _ => None },
            "refusal": o.refusal.label(),
            "evidence": o.evidence.label(),
            "profile": o.profile.label(),
            "held": o.held,
            "forced": o.refusal.forced(),
        })).collect::<Vec<_>>(),
        "kinds": KINDS.iter().map(|k| json!({
            "kind": k.kind.label(),
            "symmetric": k.symmetric,
            "sources": k.sources.iter().map(|s| s.label()).collect::<Vec<_>>(),
            "action": k.action.label(),
            "enabled": k.enabled,
            "law": k.law,
        })).collect::<Vec<_>>(),
        "relations": RELATIONS.iter().map(|r| json!({
            "kind": r.kind.label(),
            "a": r.a.as_str(),
            "b": r.b.as_str(),
            "state": r.state.label(),
            "why": r.state.why(),
            "tier": r.tier.label(),
            "evidence": r.evidence,
            "live": r.live(),
        })).collect::<Vec<_>>(),
        "candidates": CANDIDATES.iter().map(|c| json!({
            "kind": c.kind,
            "code": c.code.as_str(),
            "state": c.state.label(),
            "why": c.state.why(),
        })).collect::<Vec<_>>(),
    })
}

#[must_use]
pub fn rule_facts() -> Vec<Json> {
    RULES
        .iter()
        .filter(|r| r.ratchet.is_some() || blue_lang_check::obligations::of_code(r.code).is_some())
        .map(|r| {
            let o = blue_lang_check::obligations::of_code(r.code);
            json!({
                "fact": "rule",
                "code": r.code.as_str(),
                "slug": r.slug,
                "obligation": o.map(|o| o.id),
                "ratchet": r.ratchet,
                "held": o.map_or(0, |o| o.held),
                "debt": r.ratchet.unwrap_or(0) + o.map_or(0, |o| o.held),
                "law": r.law,
                "explanation": r.explanation,
            })
        })
        .collect()
}

pub fn facts(root: &Path, dirs: &[String]) -> Result<Vec<Json>, String> {
    let c = if dirs.is_empty() {
        crate::census::take(root)?
    } else {
        crate::census::take_files(root, crate::census::files_under(root, dirs))?
    };
    let mut out = rule_facts();
    out.push(json!({"fact": "forms", "files": c.files, "forms": c.forms}));
    out.extend(c.sites.iter().map(crate::census::Site::to_json));
    Ok(out)
}

fn lines(rows: &[Json]) -> String {
    let mut s = String::new();
    for r in rows {
        s.push_str(&r.to_string());
        s.push('\n');
    }
    s
}

fn miner(args: Vec<String>) -> Result<ExitCode, String> {
    crate::embedded("discover.b", args).map_err(|e| e.to_string())
}

pub fn run(cmd: ObligationsCmd) -> Result<ExitCode, String> {
    match cmd {
        ObligationsCmd::List { json: true } => {
            println!("{}", registry());
            Ok(ExitCode::SUCCESS)
        }
        ObligationsCmd::List { json: false } => {
            for o in OBLIGATIONS {
                println!(
                    "{:<24} {:<8} {:<12} held {:>4}",
                    o.id,
                    o.refusal.label(),
                    o.evidence.label(),
                    o.held
                );
            }
            for k in KINDS {
                println!(
                    "kind {:<16} {:<8} {}",
                    k.kind.label(),
                    if k.enabled { "on" } else { "off" },
                    k.law
                );
            }
            for r in RELATIONS {
                println!(
                    "{} {:<16} {} {:<10} {}",
                    r.a,
                    r.kind.label(),
                    r.b,
                    r.state.label(),
                    r.evidence
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        ObligationsCmd::Facts { root, dirs } => {
            print!("{}", lines(&facts(&root, &dirs)?));
            Ok(ExitCode::SUCCESS)
        }
        ObligationsCmd::Discover {
            root,
            dirs,
            json,
            check,
        } => {
            let scratch =
                std::env::temp_dir().join(format!("blue-obligations-{}.jsonl", std::process::id()));
            std::fs::write(&scratch, lines(&facts(&root, &dirs)?)).map_err(|e| e.to_string())?;
            std::fs::write(
                scratch.with_extension("registry.json"),
                registry().to_string(),
            )
            .map_err(|e| e.to_string())?;
            let mut args = vec![
                "discover".to_string(),
                root.display().to_string(),
                scratch.display().to_string(),
                scratch
                    .with_extension("registry.json")
                    .display()
                    .to_string(),
            ];
            if json {
                args.push("--json".into());
            }
            if let Some(f) = check {
                args.push("--check".into());
                args.push(f.display().to_string());
            }
            let got = miner(args);
            let _ = std::fs::remove_file(&scratch);
            let _ = std::fs::remove_file(scratch.with_extension("registry.json"));
            got
        }
        ObligationsCmd::History { file, backfill } => {
            let rows = rule_facts();
            let scratch = std::env::temp_dir().join(format!(
                "blue-obligations-rules-{}.jsonl",
                std::process::id()
            ));
            std::fs::write(&scratch, lines(&rows)).map_err(|e| e.to_string())?;
            let mut args = vec![
                "history".to_string(),
                file.display().to_string(),
                scratch.display().to_string(),
            ];
            if backfill {
                args.push("--backfill".into());
            }
            let got = miner(args);
            let _ = std::fs::remove_file(&scratch);
            got
        }
    }
}
