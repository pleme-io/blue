use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use blue_lang_lsp::{Response, Server};
use blue_lang_pkg::load_path::LoadPath;
use blue_lang_runtime::uses::{Asked, Loader};
use serde_json::{json, Value};

const URI: &str = "file:///fluid.b";

struct Page {
    server: Server,
    text: String,
}

fn place(text: &str, offset: usize) -> Value {
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    json!({ "line": line, "character": before[start..].encode_utf16().count() })
}

impl Page {
    fn open(marked: &str, options: &Value) -> (Self, usize) {
        let at = marked.find('|').expect("a cursor");
        let text = format!("{}{}", &marked[..at], &marked[at + 1..]);
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let here = here.canonicalize().expect("the checkout");
        let mut server = Server::with_loader(Box::new(LoadPath::for_dir(&here)))
            .with_editor(Box::new(blue_lang_pkg::repairs::editor));
        server.handle_value(&json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "capabilities": { "textDocument": { "completion": {
                    "completionItem": { "snippetSupport": true } } } },
                "initializationOptions": options,
            },
        }));
        server.handle_value(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": URI, "text": text } },
        }));
        (Self { server, text }, at)
    }

    fn ask(&mut self, method: &str, more: Value) -> Value {
        let mut params = more;
        params["textDocument"] = json!({ "uri": URI });
        let answer = self.server.handle_value(&json!({
            "jsonrpc": "2.0", "id": 1, "method": method, "params": params,
        }));
        let Response::Reply(answer) = answer else {
            panic!("{method} got no reply: {answer:?}");
        };
        assert!(answer["error"].is_null(), "{method}: {}", answer["error"]);
        answer["result"].clone()
    }

    fn at(&mut self, method: &str, offset: usize) -> Value {
        let position = place(&self.text, offset);
        self.ask(method, json!({ "position": position }))
    }
}

fn rows_with(marked: &str, options: &Value) -> Vec<Value> {
    let (mut page, at) = Page::open(marked, options);
    let answer = page.at("textDocument/completion", at);
    answer["items"].as_array().cloned().unwrap_or_default()
}

fn rows(marked: &str) -> Vec<Value> {
    rows_with(marked, &json!({}))
}

fn labels(rows: &[Value]) -> Vec<&str> {
    rows.iter().filter_map(|r| r["label"].as_str()).collect()
}

fn row<'a>(rows: &'a [Value], label: &str) -> &'a Value {
    rows.iter()
        .find(|r| r["label"] == label)
        .unwrap_or_else(|| panic!("no row {label} in {:?}", labels(rows)))
}

#[test]
fn an_empty_file_offers_the_forms_and_they_come_first() {
    let empty = rows("|");
    let names = labels(&empty);
    for form in ["def", "record", "test", "use"] {
        assert!(names.contains(&form), "{form} is not offered: {names:?}");
    }
    let typed = rows("rec|");
    assert_eq!(typed[0]["label"], "record");
    assert_eq!(typed[0]["insertTextFormat"], 2);
}

#[test]
fn a_form_is_filled_in_step_by_step_and_a_test_knows_the_function_above_it() {
    let offered = rows("def twice(n)\n  n * 2\nend\n\ntes|");
    let form = row(&offered, "test")["insertText"].as_str().unwrap();
    assert!(form.starts_with("test \""), "{form}");
    assert!(form.contains("twice"), "{form}");
    assert!(form.contains("$0") && form.ends_with("end"), "{form}");
}

#[test]
fn a_form_is_not_offered_where_it_cannot_stand() {
    let inside = rows("def f(x)\n  tes|\n  x\nend\n");
    assert!(!inside
        .iter()
        .any(|r| r["label"] == "test" && r["insertTextFormat"] == 2));
}

#[test]
fn a_dot_after_a_record_offers_its_fields_and_nothing_else() {
    let source = "record tally(word: Str, count: Int)\n\ndef f(t: tally)\n  t.|\nend\n";
    assert_eq!(labels(&rows(source)), ["word", "count"]);
    let begun = source.replace("t.|", "t.co|");
    assert_eq!(labels(&rows(&begun)), ["count"]);
}

#[test]
fn a_dot_after_a_name_nobody_knows_the_shape_of_offers_nothing() {
    let source = "record tally(word: Str, count: Int)\n\ndef f(t)\n  t.|\nend\n";
    assert!(rows(source).is_empty());
}

#[test]
fn a_call_is_filled_in_one_argument_after_another() {
    let offered = rows("def f(text)\n  spli|\nend\n");
    let split = row(&offered, "split");
    assert_eq!(split["insertText"], "split(${1:s}, ${2:sep})");
    assert_eq!(split["insertTextFormat"], 2);
}

#[test]
fn a_call_keeps_the_arguments_that_are_there() {
    let offered = rows("def f(text)\n  spli|(text, \",\")\nend\n");
    let split = row(&offered, "split");
    assert!(split["insertTextFormat"] != 2, "{split}");
    assert!(split["insertText"].is_null() || split["insertText"] == "split");
}

#[test]
fn filled_arguments_can_be_turned_off() {
    let off = json!({ "completion": { "arguments": false, "forms": false } });
    let offered = rows_with("def f(text)\n  spli|\nend\n", &off);
    assert!(row(&offered, "split")["insertTextFormat"] != 2);
    let top = rows_with("rec|", &off);
    assert!(!top.iter().any(|r| r["insertTextFormat"] == 2));
}

#[test]
fn an_end_steps_back_to_the_form_it_closes() {
    let (mut page, at) = Page::open("def f(x)\n  if x\n    1\n    end|\nend\n", &json!({}));
    let position = place(&page.text, at);
    let edits = page.ask(
        "textDocument/onTypeFormatting",
        json!({
            "position": position,
            "ch": "d",
            "options": { "tabSize": 2, "insertSpaces": true },
        }),
    );
    assert_eq!(edits.as_array().map(Vec::len), Some(1), "{edits}");
    let line = json!({
        "start": { "line": 3, "character": 0 },
        "end": { "line": 3, "character": 4 },
    });
    assert_eq!(edits[0]["range"], line);
    assert_eq!(edits[0]["newText"], "  ");
}

#[test]
fn a_word_that_only_ends_in_end_stays_where_it_is() {
    let (mut page, at) = Page::open("def f(x)\n    append|\nend\n", &json!({}));
    let position = place(&page.text, at);
    let edits = page.ask(
        "textDocument/onTypeFormatting",
        json!({
            "position": position,
            "ch": "d",
            "options": { "tabSize": 2, "insertSpaces": true },
        }),
    );
    assert!(edits.as_array().is_none_or(Vec::is_empty), "{edits}");
}

#[test]
fn the_same_name_lights_up_and_one_that_only_looks_the_same_does_not() {
    let source = "def f(x|)\n  x + 1\nend\n\ndef g(x)\n  x\nend\n";
    let (mut page, at) = Page::open(source, &json!({}));
    let lit = page.at("textDocument/documentHighlight", at - 1);
    let lines: Vec<i64> = lit
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| h["range"]["start"]["line"].as_i64())
        .collect();
    assert_eq!(lines, [0, 1]);
}

#[test]
fn a_definition_folds_with_its_document() {
    let source = "|@doc \"\"\"\nTwice.\n\"\"\"\ndef f(x)\n  x\nend\n";
    let (mut page, _) = Page::open(source, &json!({}));
    let folds = page.ask("textDocument/foldingRange", json!({}));
    let has = |from: i64, to: i64| {
        folds
            .as_array()
            .into_iter()
            .flatten()
            .any(|f| f["startLine"] == from && f["endLine"] == to)
    };
    assert!(has(0, 2), "{folds}");
    assert!(has(3, 5), "{folds}");
}

#[test]
fn a_selection_grows_from_the_name_to_the_call_to_the_definition() {
    let source = "def f(xs)\n  length(x|s)\nend\n";
    let (mut page, at) = Page::open(source, &json!({}));
    let position = place(&page.text, at);
    let grown = page.ask(
        "textDocument/selectionRange",
        json!({ "positions": [position] }),
    );
    let mut seen = Vec::new();
    let mut here = &grown[0];
    while !here["range"].is_null() {
        let (a, b) = (&here["range"]["start"], &here["range"]["end"]);
        seen.push(json!([
            a["line"],
            a["character"],
            b["line"],
            b["character"]
        ]));
        here = &here["parent"];
    }
    let steps = [
        json!([1, 9, 1, 11]),
        json!([1, 2, 1, 12]),
        json!([0, 0, 2, 3]),
    ];
    let mut left = seen.iter();
    for step in &steps {
        assert!(left.any(|s| s == step), "{step} is not in {seen:?}");
    }
}

#[derive(Default)]
struct Shelf {
    read: Arc<AtomicBool>,
}

impl Loader for Shelf {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.read.store(true, Ordering::SeqCst);
        match name {
            "junjo" => Ok(vec![(
                "junjo.b".to_string(),
                "def sorted(xs)\n  xs\nend\n".to_string(),
            )]),
            other => Err(format!("no bidama {other}")),
        }
    }

    fn available(&self) -> Vec<String> {
        vec!["junjo".to_string()]
    }

    fn repairs(&self, _: &Asked<'_>) -> (Vec<(usize, blue_lang_check::Fix)>, usize) {
        (Vec::new(), 0)
    }
}

fn opened(text: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": { "textDocument": { "uri": URI, "text": text } },
    })
}

#[test]
fn the_first_menu_of_a_session_reads_no_package_the_reader_waits_for() {
    let mut server = Server::with_loader(Box::new(Shelf::default()));
    server.handle_value(&opened("def f(xs)\n  sorte\nend\n"));
    while server.warm() {}
    let before = server.engine().stats().package_loads;
    assert!(before.contains_key("junjo"), "{before:?}");
    let offered = server.handle_value(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "textDocument/completion",
        "params": {
            "textDocument": { "uri": URI },
            "position": { "line": 1, "character": 7 },
        },
    }));
    let Response::Reply(offered) = offered else {
        panic!("no reply: {offered:?}");
    };
    let rows = offered["result"]["items"].as_array().cloned();
    assert_eq!(row(&rows.unwrap_or_default(), "sorted")["label"], "sorted");
    assert_eq!(server.engine().stats().package_loads, before);
}

struct Pause {
    said: std::io::Cursor<Vec<u8>>,
    most: Duration,
    read: Arc<AtomicBool>,
}

impl Read for Pause {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let got = self.said.read(into)?;
        let start = Instant::now();
        while got == 0 && !self.read.load(Ordering::SeqCst) && start.elapsed() < self.most {
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(got)
    }
}

fn read_while_nobody_types(options: &Value, most: u64) -> bool {
    let read = Arc::new(AtomicBool::new(false));
    let hello = json!({
        "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "initializationOptions": options },
    });
    let mut said = Vec::new();
    for m in [hello, opened("x = 1\n")] {
        blue_lang_lsp::frame::write_message(&mut said, &m).expect("a message");
    }
    let shelf = Shelf { read: read.clone() };
    let quiet = Pause {
        said: std::io::Cursor::new(said),
        most: Duration::from_secs(most),
        read: read.clone(),
    };
    Server::with_loader(Box::new(shelf))
        .serve(BufReader::new(quiet), Vec::new())
        .expect("a session");
    read.load(Ordering::SeqCst)
}

#[test]
fn a_quiet_server_reads_the_packages_by_itself_unless_told_not_to() {
    assert!(read_while_nobody_types(&json!({ "liveEval": false }), 60));
    let off = json!({ "liveEval": false, "completion": { "warm": false } });
    assert!(!read_while_nobody_types(&off, 1));
}

fn severity_of_an_empty_line(options: &Value) -> Value {
    let mut server = Server::new();
    server.handle_value(&json!({
        "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "initializationOptions": options },
    }));
    let pushed = server.handle_value(&opened("def f(x)\n  y = x\n  \n  y\nend\n"));
    let Response::Messages(pushed) = pushed else {
        panic!("no findings: {pushed:?}");
    };
    let found = &pushed[0]["params"]["diagnostics"][0];
    assert_eq!(found["code"], "B0024", "{pushed:?}");
    found["severity"].clone()
}

#[test]
fn an_empty_line_being_written_is_a_hint_and_not_a_red_error() {
    assert_eq!(severity_of_an_empty_line(&json!({})), 4);
    let error = json!({ "diagnostics": { "layout": "error" } });
    assert_eq!(severity_of_an_empty_line(&error), 1);
}

#[test]
fn a_finding_no_fix_was_looked_for_says_so_in_the_list() {
    let mut server = Server::with_loader(Box::new(Shelf::default()));
    server.handle_value(&opened("def f(xs)\n  zzqqxx(xs)\nend\n"));
    let answer = server.handle_value(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "textDocument/codeAction",
        "params": {
            "textDocument": { "uri": URI },
            "range": {
                "start": { "line": 1, "character": 2 },
                "end": { "line": 1, "character": 2 },
            },
            "context": { "diagnostics": [], "only": ["quickfix"] },
        },
    }));
    let Response::Reply(answer) = answer else {
        panic!("no reply: {answer:?}");
    };
    let title = answer["result"][0]["title"].as_str().unwrap_or_default();
    assert!(
        title.starts_with("no fix was looked for here yet"),
        "{answer}"
    );
}
