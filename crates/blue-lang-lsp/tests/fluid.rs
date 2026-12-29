use blue_lang_lsp::{Response, Server};
use blue_lang_runtime::uses::Loader;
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
        let mut server = Server::new();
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

struct Shelf;

impl Loader for Shelf {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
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
}

#[test]
fn the_first_menu_of_a_session_reads_no_package_the_reader_waits_for() {
    let mut server = Server::with_loader(Box::new(Shelf));
    let text = "def f(xs)\n  sorte\nend\n";
    server.handle_value(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": { "textDocument": { "uri": URI, "text": text } },
    }));
    server.handle_value(&json!({
        "jsonrpc": "2.0", "method": "initialized", "params": {},
    }));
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
