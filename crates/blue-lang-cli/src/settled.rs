//! `blue check --fix` after the sure fixes: the suggestions a proof on a copy
//! of the file shows right (`blue_lang_mondou::settle`), the list of what is
//! left, and `--pick`, which applies one of that list by its id.

use std::path::Path;

use blue_lang_check::{fixes, Diagnostic, Fix, Home, Then};
pub use blue_lang_mondou::settle::ROUNDS;
use blue_lang_mondou::settle::{Applied, Left, Limits, Ran, Settled, Site, Wait};
use blue_lang_pkg::load_path::LoadPath;
use blue_lang_runtime::pipeline::{check_entry, syntax_finding, Checked, Checking};
use blue_lang_runtime::uses::Entry;
use blue_lang_syntax::Span;
use serde_json::{json, Value as Json};

use crate::{CliError, Format};

/// What the command line says of the suggestions.
pub struct Asked {
    pub pick: Option<String>,
    pub tests: bool,
    pub proofs: Option<usize>,
}

impl Asked {
    /// What a run on `text` may spend.
    pub fn limits(&self, text: &str) -> Limits {
        let of = Limits::of(text);
        Limits {
            proofs: self.proofs.unwrap_or(of.proofs),
            ..of
        }
    }
}

fn ran(checked: &Checked, steps: usize) -> Ran {
    let (passed, failed) = blue_lang_test::shown_hostless(checked, steps);
    Ran { passed, failed }
}

fn site<'a>(
    file: &'a Path,
    loader: &'a LoadPath,
    asked: &Asked,
    limits: Limits,
    rules: &'a dyn Fn(&Checked) -> usize,
) -> Site<'a> {
    Site {
        path: Some(file),
        loader,
        tests: if asked.tests { Some(&ran) } else { None },
        limits,
        rules,
    }
}

fn written(file: &Path, text: &str) -> Result<(), CliError> {
    std::fs::write(file, text).map_err(|source| CliError::Write {
        path: file.display().to_string(),
        source,
    })
}

/// One pass over a file that parses.
pub fn pass(
    file: &Path,
    loader: &LoadPath,
    text: &str,
    checked: &Checked,
    asked: &Asked,
    limits: Limits,
    rules: &dyn Fn(&Checked) -> usize,
) -> Result<Settled, CliError> {
    site(file, loader, asked, limits, rules)
        .settle(text, Some(checked), None)
        .or_else(undecided)
}

/// With no judge to ask, every suggestion stays one: the sure fixes are made
/// and the file is reported as it was before there was a judge.
fn undecided(why: String) -> Result<Settled, CliError> {
    eprintln!("blue: no suggestion is decided: {why}");
    Ok(Settled::default())
}

/// The passes over a file that does not parse: its text once one fix is
/// proved, and what is left when none is. `None` when the file parses.
pub fn unparsed(
    file: &Path,
    loader: &LoadPath,
    text: &str,
    asked: &Asked,
) -> Result<Option<(String, Vec<Left>)>, CliError> {
    let entry = Entry {
        path: Some(file),
        text,
    };
    let Some(d) = syntax_finding(entry, loader) else {
        return Ok(None);
    };
    let pass = site(file, loader, asked, asked.limits(text), &|_| 0)
        .settle(text, None, Some(&d))
        .or_else(undecided)?;
    let Some(fixed) = pass.text else {
        return Ok(Some((text.to_string(), pass.left)));
    };
    written(file, &fixed)?;
    say(file, text, &pass.applied, Format::Text)?;
    Ok(Some((fixed, Vec::new())))
}

/// Apply the suggestion `id` names, whatever file it writes.
pub fn pick(file: &Path, loader: &LoadPath, id: &str) -> Result<(), CliError> {
    let text = crate::read(file)?;
    let entry = || Entry {
        path: Some(file),
        text: &text,
    };
    let syntax = syntax_finding(entry(), loader);
    let checked = match &syntax {
        Some(_) => None,
        None => Some(check_entry(entry(), loader, None, Checking::WithTests)?),
    };
    let asked = Asked {
        pick: None,
        tests: false,
        proofs: Some(0),
    };
    let fix = site(file, loader, &asked, Limits::default(), &|_| 0)
        .pick(&text, checked.as_ref(), syntax.as_ref(), id)
        .map_err(CliError::Pkg)?;
    if let Then::Run(command) = &fix.then {
        return Err(CliError::Pkg(format!("{id} is a command: run `{command}`")));
    }
    for home in [Home::Package, Home::Project] {
        if !fix.edits.iter().any(|e| e.home == home) {
            continue;
        }
        let bluefile = blue_lang_pkg::load_path::bluefile_of(file, home)
            .ok_or_else(|| CliError::Pkg("no Bluefile names this file".to_string()))?;
        let was = crate::read(&bluefile)?;
        let now = fixes::apply_in(home, &was, &[&fix]).map_err(CliError::Pkg)?;
        written(&bluefile, &now)?;
    }
    let now = fixes::apply_in(Home::Source, &text, &[&fix]).map_err(CliError::Pkg)?;
    written(
        file,
        &blue_lang_fmt::format_source_lossless(&now).unwrap_or(now),
    )?;
    if fix.then == Then::Relock {
        crate::relock(&crate::manifest_dir_of(file))?;
    }
    eprintln!("blue: applied {id}: {}", fix.message);
    Ok(())
}

fn place(file: &Path, text: &str, span: Span) -> (String, usize, usize) {
    let (line, column) = Span::line_col(text, span.start);
    (file.display().to_string(), line, column)
}

/// Say each fix a proof let through, with the proof.
pub fn say(file: &Path, text: &str, applied: &[Applied], format: Format) -> Result<(), CliError> {
    for a in applied {
        let (path, line, column) = place(file, text, a.span);
        match format {
            Format::Text => {
                let why = a.why.as_ref().map(|w| format!("; before the next, {w}"));
                eprintln!(
                    "blue: applied {} at {path}:{line}:{column}: {} ({}{})",
                    a.id,
                    a.message,
                    a.proof,
                    why.unwrap_or_default()
                );
            }
            Format::Json => println!(
                "{}",
                json!({
                    "applied": a.id, "code": a.code.as_str(), "file": path, "line": line,
                    "column": column, "message": a.message, "proof": a.proof.kind(),
                    "evidence": a.proof.to_string(), "why": a.why,
                })
            ),
        }
    }
    Ok(())
}

fn edits(file: &Path, text: &str, fix: &Fix) -> Json {
    let of = |home: Home| match home {
        Home::Source => Some((file.to_path_buf(), text.to_string())),
        _ => {
            let path = blue_lang_pkg::load_path::bluefile_of(file, home)?;
            let text = std::fs::read_to_string(&path).ok()?;
            Some((path, text))
        }
    };
    fix.edits
        .iter()
        .filter_map(|e| {
            let (path, text) = of(e.home)?;
            let (line, column) = Span::line_col(&text, e.span.start);
            let (end_line, end_column) = Span::line_col(&text, e.span.end);
            Some(json!({
                "file": path.display().to_string(), "line": line, "column": column,
                "end_line": end_line, "end_column": end_column,
                "byte_start": e.span.start, "byte_end": e.span.end,
                "original": e.original, "replacement": e.replacement,
            }))
        })
        .collect()
}

fn left_json(file: &Path, text: &str, l: &Left) -> Json {
    let (path, line, column) = place(file, text, l.finding.span);
    let mut out = json!({
        "left": l.wait.kind(), "id": l.id, "code": l.finding.code.as_str(),
        "file": path, "line": line, "column": column,
        "message": l.finding.message, "counted": l.counted,
        "choices": l.choices.iter().map(|c| json!({
            "id": c.id, "message": c.fix.message, "reason": c.reason,
            "edits": edits(file, text, &c.fix),
        })).collect::<Vec<_>>(),
    });
    match &l.wait {
        Wait::Pick | Wait::Untried => {}
        Wait::Fact(question) => out["question"] = json!(question),
        Wait::Never(why) => out["why"] = json!(why),
    }
    out
}

fn first_line(d: &Diagnostic) -> &str {
    d.message.lines().next().unwrap_or_default()
}

fn choices(l: &Left) {
    for c in &l.choices {
        println!("    {}  {} ({})", c.id, c.fix.message, c.reason);
    }
}

/// The list of what is left, grouped by the help it waits for.
pub fn show(
    file: &Path,
    text: &str,
    left: &[Left],
    asked: &Asked,
    (untried, later): (usize, usize),
    format: Format,
) -> Result<(), CliError> {
    if matches!(format, Format::Json) {
        for l in left {
            println!("{}", left_json(file, text, l));
        }
        if untried + later > 0 {
            println!("{}", json!({ "untried": untried, "later": later }));
        }
        return Ok(());
    }
    let (counted, refused): (Vec<&Left>, Vec<&Left>) = left.iter().partition(|l| l.counted);
    let path = file.display();
    for (kind, title) in [
        ("pick", format!("pick one (blue check --pick ID {path})")),
        (
            "fact",
            format!("needs a fact from you (--pick ID writes the place for it in {path})"),
        ),
        ("never", "never applied for you".to_string()),
        (
            "untried",
            "not tried in this run (repair the others and check again)".to_string(),
        ),
    ] {
        let of: Vec<&&Left> = refused.iter().filter(|l| l.wait.kind() == kind).collect();
        if of.is_empty() {
            continue;
        }
        println!("{title}: {}", of.len());
        for l in of {
            let (_, line, column) = place(file, text, l.finding.span);
            let at = format!("{path}:{line}:{column}");
            match &l.wait {
                Wait::Pick | Wait::Untried => {
                    println!(
                        "  {at} {} {}",
                        l.finding.code.as_str(),
                        first_line(&l.finding)
                    );
                    choices(l);
                }
                Wait::Fact(question) => {
                    println!("  {at} {} {question}", l.finding.code.as_str());
                    choices(l);
                }
                Wait::Never(why) => println!(
                    "  {at} {} {} ({why})",
                    l.finding.code.as_str(),
                    first_line(&l.finding)
                ),
            }
        }
    }
    if !counted.is_empty() {
        println!(
            "counted, not refused: {} more; `--format json` lists them",
            counted.len()
        );
    }
    if later > 0 {
        println!("counted, judged once the file checks: {later}");
    }
    if untried > 0 {
        println!(
            "{untried} suggestion(s) were not tried in this run: it tries {} on a file this long, and `--proofs N` tries more",
            asked.limits(text).proofs
        );
    }
    Ok(())
}
