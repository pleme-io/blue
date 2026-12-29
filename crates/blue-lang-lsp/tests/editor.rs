//! **What `blue check` can fix, the editor offers.** Every message blue can
//! raise, and real programs with a token left out or a line half written, go
//! through the server's own `textDocument/codeAction`. Each fix the check
//! stage gives a finding must come out as an action, and its edit must leave
//! every file as the fix does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use blue_lang_check::{Diagnostic, Edit, Fix, Home, Then, RULES};
use blue_lang_lsp::analysis::{LineIndex, Position};
use blue_lang_lsp::{Response, Server};
use blue_lang_pkg::witness::{all_diagnostics, World};
use blue_lang_runtime::pipeline::{check_entry, form_diagnostics, syntax_diagnostic, Checking};
use blue_lang_runtime::uses::{Entry, ResolvedProgram};
use serde_json::{json, Value};

#[path = "../../blue-lang-pkg/tests/shared/broken.rs"]
mod broken;
#[path = "../../blue-lang-pkg/tests/shared/rows.rs"]
mod rows;

type Files = BTreeMap<PathBuf, String>;

/// Every how many programs of the slips one is asked of the editor too.
const SPREAD: usize = 4;

struct Editor {
    server: Server,
    world: World,
    file: PathBuf,
    text: String,
    /// The code and the message of each diagnostic it published.
    shown: Vec<(String, String)>,
}

fn code_of(code: &Value) -> String {
    code.as_str().unwrap_or("no code").to_string()
}

/// A published message, without its help.
fn said_in(d: &Value) -> String {
    let said = d["message"].as_str().unwrap_or_default();
    let end = said.find("\nhelp: ").unwrap_or(said.len());
    said[..end].to_string()
}

fn position(at: Position) -> Value {
    json!({ "line": at.line, "character": at.character })
}

impl Editor {
    fn open(make: &dyn Fn() -> World, dir: &Path, text: &str) -> Self {
        let world = |dir: &Path| World {
            dir: dir.to_path_buf(),
            ..make()
        };
        let here = world(dir);
        for (name, src) in here.imports {
            let at = here.import_path(name);
            std::fs::create_dir_all(at.parent().expect("a folder")).expect("a folder");
            std::fs::write(at, src).expect("an import");
        }
        if let Some(bluefile) = &here.bluefile {
            std::fs::write(dir.join("Bluefile"), bluefile).expect("a Bluefile");
        }
        let mut out = Self {
            server: Server::with_loader(Box::new(world(dir))),
            world: here,
            file: dir.join("witness.b"),
            text: String::new(),
            shown: Vec::new(),
        };
        out.show(text);
        out
    }

    fn uri(&self) -> String {
        format!("file://{}", self.file.display())
    }

    fn show(&mut self, text: &str) {
        self.text = text.to_string();
        let pushed = self.server.handle_value(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": self.uri(), "text": text } },
        }));
        let Response::Messages(pushed) = pushed else {
            panic!("no diagnostics: {pushed:?}");
        };
        let shown = pushed[0]["params"]["diagnostics"].as_array();
        self.shown = shown
            .into_iter()
            .flatten()
            .map(|d| (code_of(&d["code"]), said_in(d)))
            .collect();
        self.shown.sort();
    }

    /// The findings `blue check` reports of the text that the editor does not
    /// show, and those it shows that `blue check` does not report.
    fn compare(&self, reported: &[Diagnostic], out: &mut Tally) {
        let mut wanted: Vec<(String, String)> = reported
            .iter()
            .map(|d| (d.code.as_str().to_string(), d.message.clone()))
            .collect();
        wanted.sort();
        out.findings += wanted.len();
        for w in &wanted {
            if !self.shown.contains(w) {
                out.unseen.push(format!("{} not shown: {}", w.0, w.1));
            }
        }
        for s in &self.shown {
            if !wanted.contains(s) {
                out.unseen
                    .push(format!("{} only in the editor: {}", s.0, s.1));
            }
        }
    }

    fn actions(&mut self, from: Position, to: Position) -> Vec<Value> {
        let answer = self.server.handle_value(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": self.uri() },
                "range": { "start": position(from), "end": position(to) },
                "context": { "diagnostics": [], "only": ["quickfix"] },
            },
        }));
        let Response::Reply(answer) = answer else {
            panic!("no reply: {answer:?}");
        };
        answer["result"].as_array().cloned().unwrap_or_default()
    }

    fn read(&self, file: &Path) -> String {
        if file == self.file {
            self.text.clone()
        } else {
            std::fs::read_to_string(file).unwrap_or_default()
        }
    }

    /// Each file `fix` writes, as it leaves it.
    fn fixed(&self, fix: &Fix) -> Result<Files, String> {
        let mut out = Files::new();
        for e in &fix.edits {
            let file = match e.home {
                Home::Source => self.file.clone(),
                Home::Package | Home::Project => self.world.dir.join("Bluefile"),
                Home::Form(i) => {
                    let entry = Entry {
                        path: Some(&self.file),
                        text: &self.text,
                    };
                    let checked = check_entry(entry, &self.world, None, Checking::WithTests)
                        .map_err(|e| e.to_string())?;
                    let program = &checked.program;
                    program
                        .owner_of(i)
                        .and_then(|id| program.file(id))
                        .and_then(|f| f.path.clone())
                        .ok_or("no file holds the form")?
                }
            };
            let text = self.read(&file);
            let text = blue_lang_check::fixes::apply_in(e.home, &text, &[fix])?;
            out.insert(file, text);
        }
        Ok(out)
    }

    /// Each file `action` writes, as an editor leaves it.
    fn applied(&self, action: &Value) -> Files {
        let mut out = Files::new();
        let changes = action["edit"]["changes"].as_object();
        for (uri, edits) in changes.into_iter().flatten() {
            let file = PathBuf::from(uri.trim_start_matches("file://"));
            let mut text = self.read(&file);
            let index = LineIndex::new(&text);
            let at = |e: &Value, end: &str| {
                let n = |k: &str| {
                    let n = e["range"][end][k].as_u64().expect("a place");
                    u32::try_from(n).expect("a place")
                };
                index.offset(Position {
                    line: n("line"),
                    character: n("character"),
                })
            };
            let mut edits: Vec<(usize, usize, &str)> = edits
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| {
                    let new = e["newText"].as_str().expect("a text");
                    (at(e, "start"), at(e, "end"), new)
                })
                .collect();
            edits.sort_by_key(|(from, to, _)| std::cmp::Reverse((*from, *to)));
            for (from, to, new) in edits {
                text.replace_range(from..to, new);
            }
            out.insert(file, text);
        }
        out
    }

    /// Why an action asked for between two places does not do what `fix` does.
    fn offers(&mut self, fix: &Fix, from: Position, to: Position) -> Result<(), String> {
        let actions = self.actions(from, to);
        if let (Then::Run(run), true) = (&fix.then, fix.edits.is_empty()) {
            let said = |a: &Value| {
                let title = a["title"].as_str().unwrap_or_default();
                title.contains(run.as_str()) && a["command"]["command"].is_string()
            };
            return if actions.iter().any(said) {
                Ok(())
            } else {
                Err(format!("no action says to run `{run}`"))
            };
        }
        let wanted = self.fixed(fix)?;
        let titled = |a: &&Value| {
            let title = a["title"].as_str().unwrap_or_default();
            title.starts_with(fix.message.as_str())
        };
        let of_it: Vec<&Value> = actions.iter().filter(titled).collect();
        if of_it.is_empty() {
            Err(format!("no action, of {}: {}", actions.len(), fix.message))
        } else if of_it.iter().any(|a| self.applied(a) == wanted) {
            Ok(())
        } else {
            Err(format!("another edit: {}", fix.message))
        }
    }

    /// Ask for each fix of `found` where its finding is, and on the line its
    /// first edit is on.
    fn judge(&mut self, found: &[Diagnostic], out: &mut Tally) {
        let index = LineIndex::new(&self.text);
        for d in found {
            for (nth, fix) in d.fixes.iter().enumerate() {
                out.asked += 1;
                let at = index.range(d.span);
                let mut says = vec![("at the finding", at.start, at.end)];
                let whole = self.text.len();
                let part =
                    |e: &&Edit| e.home == Home::Source && (e.span.start, e.span.end) != (0, whole);
                let here = fix.edits.iter().find(part);
                if let Some(e) = here.filter(|_| nth == 0) {
                    let line = index.range(e.span).start;
                    let line = Position {
                        character: 0,
                        ..line
                    };
                    says.push(("on the line it edits", line, line));
                }
                for (place, from, to) in says {
                    if let Err(why) = self.offers(fix, from, to) {
                        let said = d.message.chars().take(70).collect::<String>();
                        let line = format!("{} `{said}` {place}: {why}", d.code);
                        out.lost.push(line);
                        break;
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct Tally {
    asked: usize,
    lost: Vec<String>,
    findings: usize,
    unseen: Vec<String>,
}

impl Tally {
    fn settle(&self, name: &str, least: usize) {
        println!(
            "EDITOR {name}: {} asked, {} lost",
            self.asked,
            self.lost.len()
        );
        println!(
            "EDITOR {name}: {} findings, {} not the same",
            self.findings,
            self.unseen.len()
        );
        let codes = |of: &[String]| {
            let code = |l: &String| l.split(' ').next().unwrap_or_default().to_string();
            let all: std::collections::BTreeSet<String> = of.iter().map(code).collect();
            format!("{} rules {}", all.len(), Vec::from_iter(all).join(" "))
        };
        println!("EDITOR {name}: fixes lost of {}", codes(&self.lost));
        println!(
            "EDITOR {name}: findings not the same of {}",
            codes(&self.unseen)
        );
        assert!(self.asked >= least, "only {} were asked", self.asked);
        assert!(
            self.unseen.is_empty(),
            "blue check and the editor differ:\n{}",
            self.unseen.join("\n")
        );
        let shown = self.lost.iter().take(60).cloned().collect::<Vec<_>>();
        assert!(
            self.lost.is_empty(),
            "{} of {} fixes do not reach the editor:\n{}",
            self.lost.len(),
            self.asked,
            shown.join("\n")
        );
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("blue-editor-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    dir.canonicalize().expect("a folder")
}

/// What `blue check` reports of `text`: without the findings it only counts.
fn reported(world: &World, file: &Path, text: &str) -> Vec<Diagnostic> {
    let entry = Entry {
        path: Some(file),
        text,
    };
    if syntax_diagnostic(text).is_some() {
        return all_diagnostics(text, world);
    }
    let checked = check_entry(entry, world, None, Checking::WithTests).expect("a program");
    let mut out = checked.outcome.diagnostics;
    out.retain(|d| checked.program.owner_of(d.top_level) == Some(ResolvedProgram::ENTRY));
    out.extend(form_diagnostics(text));
    out
}

/// What `blue check --format json` says of `text`, the formatter's fix with
/// it.
fn checked(world: &World, file: &Path, text: &str) -> Vec<Diagnostic> {
    let mut found = all_diagnostics(text, world);
    if let Ok(rewritten) = blue_lang_pkg::canonical::format_with(world, file, text) {
        blue_lang_check::fixes::complete_with_rewrite(&mut found, &|_| true, text, &rewritten);
    }
    found
}

#[test]
fn every_message_with_a_fix_offers_it_in_the_editor() {
    let mut all = Tally::default();
    let mut judged = 0;
    let rules = RULES
        .iter()
        .copied()
        .chain(rows::ROWS.iter().map(rows::Row::rule));
    for (n, rule) in rules.enumerate() {
        let dir = folder(&format!("row-{n}"));
        let mut e = Editor::open(&|| World::of(&rule), &dir, rule.witness);
        e.compare(&reported(&e.world, &e.file, rule.witness), &mut all);
        let mut found = checked(&e.world, &e.file, rule.witness);
        found.retain(|d| d.code == rule.code);
        let before = all.asked;
        e.judge(&found, &mut all);
        judged += usize::from(all.asked > before);
        let _ = std::fs::remove_dir_all(dir);
    }
    println!(
        "EDITOR rows with a fix: {judged} of {}",
        RULES.len() + rows::ROWS.len()
    );
    all.settle("messages", rows::ROWS.len());
}

#[test]
fn a_broken_program_offers_its_fix_in_the_editor() {
    let mut all = Tally::default();
    let world = || World::of(blue_lang_check::Code::B0006.rule());
    let dir = folder("broken");
    let mut e = Editor::open(&world, &dir, "");
    let mut ask = |text: &str| {
        if syntax_diagnostic(text).is_some() {
            e.show(text);
            let found = all_diagnostics(text, &e.world);
            e.compare(&found, &mut all);
            e.judge(&found, &mut all);
        }
    };
    for (_, text) in broken::programs().into_iter().step_by(SPREAD) {
        for places in broken::slips(&text).into_values() {
            let step = places.len().div_ceil(broken::EACH).max(1);
            for (from, to) in places.into_iter().step_by(step) {
                ask(&format!("{}{}", &text[..from], &text[to..]));
            }
        }
        for half in broken::halves(&text, broken::LINES) {
            ask(&half.text);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    all.settle("broken programs", 1000);
}

#[test]
fn nothing_too_deep_is_left_without_an_action() {
    let mut all = Tally::default();
    let world = || World::of(blue_lang_check::Code::B0006.rule());
    let dir = folder("deep");
    for text in rows::too_deep() {
        let mut e = Editor::open(&world, &dir, &text);
        let found = all_diagnostics(&text, &e.world);
        e.judge(&found, &mut all);
    }
    let _ = std::fs::remove_dir_all(dir);
    all.settle("too deep", 3);
}
