//! The JSON-RPC shim.
//!
//! Thin by construction: decode, ask the engine ([`blue_lang_mondou`]) or
//! [`crate::analysis`], encode. Every decision worth testing lives below the
//! shim, so this file's tests are about the *protocol* — that a reply carries
//! the request's id, that an unknown method is an error rather than silence,
//! that a notification gets no reply — and about each request reaching the
//! engine query it names.
//!
//! ## `handle` is a pure function
//!
//! [`handle`] takes a request and returns a reply. No sockets, no stdin, no
//! spawning. That is what makes the protocol testable at all: a server whose
//! only entry point is a read loop can only be tested by running it.
//!
//! [`Server::serve`] wraps it in the actual stdio loop, and is the only part
//! that touches I/O.
//!
//! ## One analysis per revision
//!
//! The server holds one [`Engine`] for the session. A document is parsed and
//! checked once per revision, whatever is asked of it, and the bidamas its
//! imports name are loaded once per session.
//!
//! ## Live evaluation runs beside the loop
//!
//! Under [`Server::serve`], each revision that checks clean is evaluated by
//! [`crate::live`] on a worker thread, and a newer revision supersedes it.
//! What it finds arrives as a second diagnostics push and as the answer to
//! `textDocument/inlayHint`, which waits for the revision's run.
//! `initializationOptions.liveEval: false` turns it off; the diagnostics
//! path is then the one above, alone.
//!
//! After that run, the same worker runs the revision's witness
//! ([`live::witness`]), and a `textDocument/codeAction` asked meanwhile waits
//! for it: `blueshift: lock invariants` ([`crate::lock`]) reads what it showed
//! beside what `blue test` runs recorded, in the store
//! `initializationOptions.witnessStore` names (a directory, or `false` for
//! none; when absent, `blue_lang_mondou::witness::default_root` if a run has
//! made it).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use blue_lang_mondou::store::Identity;
use blue_lang_mondou::witness::{Observation, Witnessed, Witnesses};
use blue_lang_mondou::{DefHash, Engine, FileRef, Located};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::analysis::{diagnostics, hover_of, repaired, LineIndex, Position};
use crate::frame::{read_message, write_message};
use crate::{live, lock, page, tokens};

/// What the server produced for one incoming message.
#[derive(Clone, Debug, PartialEq)]
pub enum Response {
    /// A reply to a request, to be sent back.
    Reply(Value),
    /// A notification to push (diagnostics).
    Notify(Value),
    /// Nothing to send — the correct answer to a notification.
    None,
    /// A reply and a push, in that order.
    ReplyAndNotify(Value, Value),
    /// Several messages, in order. Used when one event produces more than one
    /// PUSH — `didOpen` emits both diagnostics and the shift reading. Distinct
    /// from `ReplyAndNotify`, which pairs a *reply* with a push; conflating
    /// them would make the variant name lie about what is being sent.
    Messages(Vec<Value>),
}

/// The session: the engine, holding every open document.
pub struct Server {
    engine: Engine,
    /// Set by `shutdown`, so `serve` can stop cleanly rather than on EOF alone.
    shutting_down: bool,
    live: Live,
    witnesses: Option<Witnesses>,
    /// The static memory hints of a document (M2): where each local is last
    /// read, from its text, without running it. Served as inlay hints when live
    /// evaluation is off.
    memory_hints: Option<MemoryHints>,
    editor: Option<page::Editor>,
    taste: Taste,
    folds: HashMap<String, page::Folded>,
    cold: Vec<Cold>,
    warmed: BTreeSet<Vec<PathBuf>>,
}

/// What the client can take and what its settings turn off
/// (`initializationOptions`).
#[derive(Clone, Copy)]
struct Taste {
    /// The client fills in a text step by step.
    snippets: bool,
    /// `completion.arguments`
    arguments: bool,
    /// `completion.forms`
    forms: bool,
    /// `completion.warm`
    warm: bool,
    /// `diagnostics.layout`: `"error"` shows a line laid out another way as
    /// the error `blue check` makes of it; else it is a hint, because a save
    /// mends it and a person is still writing the line.
    layout_is_error: bool,
}

impl Default for Taste {
    fn default() -> Self {
        Self {
            snippets: false,
            arguments: true,
            forms: true,
            warm: true,
            layout_is_error: false,
        }
    }
}

impl Taste {
    fn of(params: &Value) -> Self {
        let on = |at: &str| {
            let said = params.pointer(&format!("/initializationOptions/{at}"));
            said.and_then(Value::as_bool).unwrap_or(true)
        };
        let snippets = "/capabilities/textDocument/completion/completionItem/snippetSupport";
        Self {
            snippets: params.pointer(snippets) == Some(&json!(true)),
            arguments: on("completion/arguments"),
            forms: on("completion/forms"),
            warm: on("completion/warm"),
            layout_is_error: params.pointer("/initializationOptions/diagnostics/layout")
                == Some(&json!("error")),
        }
    }
}

/// One thing the first menu needs, read before anyone waits for it.
enum Cold {
    Editor,
    Scope(Vec<PathBuf>),
    Package(Vec<PathBuf>, String),
}

/// A document's static memory hints from its text; see
/// [`Server::with_memory_hints`].
pub type MemoryHints = Box<dyn Fn(&str) -> Vec<live::Hint> + Send>;

struct Live {
    enabled: bool,
    limits: live::Limits,
    events: Option<Sender<Event>>,
    generation: u64,
    documents: HashMap<String, LiveDocument>,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            enabled: true,
            limits: live::Limits::default(),
            events: None,
            generation: 0,
            documents: HashMap::new(),
        }
    }
}

#[derive(Default)]
struct LiveDocument {
    generation: u64,
    running: Option<live::Cancel>,
    /// The revision's worker, until its witness reports: a newer revision
    /// or a close ends it.
    worker: Option<live::Cancel>,
    diagnostics: Vec<crate::Diagnostic>,
    hints: Vec<live::Hint>,
    waiting: Vec<(Value, Option<crate::Range>)>,
    witnessed: Witnessed,
    witnessing: bool,
    asked: Vec<(Value, Asked)>,
}

/// A `textDocument/codeAction` request: the range it names and the kinds it
/// wants (none named is every kind).
struct Asked {
    start: Position,
    end: Position,
    only: Vec<String>,
}

type Evaluated = Option<(Vec<crate::Diagnostic>, Vec<live::Hint>)>;

enum Event {
    Message(Value),
    Evaluated {
        uri: String,
        generation: u64,
        found: Evaluated,
    },
    Witnessed {
        uri: String,
        generation: u64,
        witnessed: Option<Witnessed>,
    },
    Closed(std::io::Result<()>),
}

const LIVE_STACK: usize = 64 << 20;

const UNTITLED: &str = "untitled.b";

/// The command of a fix no edit makes: it shows what to run, and runs
/// nothing.
const SHOW: &str = "blue.show";

impl Default for Server {
    fn default() -> Self {
        Self::with_loader(Box::new(blue_lang_runtime::uses::NoLoader))
    }
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("documents", &self.engine.document_ids())
            .field("shutting_down", &self.shutting_down)
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct Incoming {
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Serialize)]
struct Error<'a> {
    code: i64,
    message: &'a str,
}

/// JSON-RPC's code for a request the server understood and could not carry
/// out (LSP `RequestFailed`).
const REQUEST_FAILED: i64 = -32803;

impl Server {
    pub fn new() -> Self {
        Self::default()
    }

    /// The same server, answering inlay hints with `hints` when live
    /// evaluation is off: the last read of each local (blue explain --memory
    /// --hints), served without running the document.
    #[must_use]
    pub fn with_memory_hints(mut self, hints: MemoryHints) -> Self {
        self.memory_hints = Some(hints);
        self
    }

    /// The same server, deciding what to answer about a page being written
    /// with `editor` (`zenbu/cli/editor.b`).
    #[must_use]
    pub fn with_editor(mut self, editor: page::Editor) -> Self {
        self.editor = Some(editor);
        self
    }

    /// A server whose documents resolve `use(...)` through `loader`.
    #[must_use]
    pub fn with_loader(loader: Box<dyn blue_lang_runtime::uses::Loader>) -> Self {
        Self {
            engine: Engine::new(loader),
            shutting_down: false,
            live: Live::default(),
            witnesses: None,
            memory_hints: None,
            editor: None,
            taste: Taste::default(),
            folds: HashMap::new(),
            cold: Vec::new(),
            warmed: BTreeSet::new(),
        }
    }

    #[must_use]
    pub fn with_scopes(scopes: Box<dyn blue_lang_runtime::uses::Scopes>) -> Self {
        Self {
            engine: Engine::with_scopes(scopes),
            shutting_down: false,
            live: Live::default(),
            witnesses: None,
            memory_hints: None,
            editor: None,
            taste: Taste::default(),
            folds: HashMap::new(),
            cold: Vec::new(),
            warmed: BTreeSet::new(),
        }
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down
    }

    pub fn document(&self, uri: &str) -> Option<String> {
        self.engine.document_text(uri).map(|t| t.to_string())
    }

    /// The engine, for a test or a host that asks it directly.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Handle one decoded message.
    pub fn handle_value(&mut self, msg: &Value) -> Response {
        let Ok(req) = serde_json::from_value::<Incoming>(msg.clone()) else {
            return Response::Reply(error_reply(&Value::Null, -32700, "malformed message"));
        };
        let id = req.id.clone();
        let uri = str_at(&req.params, &["textDocument", "uri"]).unwrap_or_default();

        match req.method.as_str() {
            "initialize" => {
                self.engine.set_workspace(workspace_folders(&req.params));
                self.taste = Taste::of(&req.params);
                self.live.enabled = req
                    .params
                    .pointer("/initializationOptions/liveEval")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                self.witnesses = match req.params.pointer("/initializationOptions/witnessStore") {
                    Some(Value::String(dir)) => {
                        Witnesses::open(std::path::Path::new(dir), Identity::of_this_build()).ok()
                    }
                    Some(Value::Bool(false)) => None,
                    _ => blue_lang_mondou::witness::default_root()
                        .filter(|root| root.is_dir())
                        .and_then(|root| Witnesses::open(&root, Identity::of_this_build()).ok()),
                };
                reply(
                    &id,
                    capabilities(self.live.enabled || self.memory_hints.is_some()),
                )
            }

            "initialized" => Response::None,

            "shutdown" => {
                self.shutting_down = true;
                reply(&id, Value::Null)
            }

            "exit" => Response::None,

            "textDocument/didOpen" => {
                let text = str_at(&req.params, &["textDocument", "text"]).unwrap_or_default();
                self.engine.set_document(&uri, path_of(&uri), &text);
                self.engine.prepare_doc_views(&uri);
                self.chill(&uri);
                let pushes = Response::Messages(vec![
                    self.diagnostics_notification(&uri),
                    self.shift_notification(&uri),
                ]);
                with_messages(pushes, self.start_live(&uri))
            }

            "textDocument/didChange" => {
                // Full-document sync only — `capabilities()` advertises
                // TextDocumentSyncKind::Full (1), so a client never sends
                // incremental edits. Advertising incremental and then applying
                // only the last change is how a server drifts out of sync with
                // the buffer and reports diagnostics for text nobody has.
                let text = req
                    .params
                    .get("contentChanges")
                    .and_then(Value::as_array)
                    .and_then(|c| c.last())
                    .and_then(|c| c.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                self.engine.set_document(&uri, path_of(&uri), &text);
                // The reading is pushed on EVERY edit, so it tracks the author
                // as they type rather than when they remember to ask.
                let pushes = Response::Messages(vec![
                    self.diagnostics_notification(&uri),
                    self.shift_notification(&uri),
                ]);
                with_messages(pushes, self.start_live(&uri))
            }

            "textDocument/didClose" => {
                let answered = self.close_live(&uri);
                self.folds.remove(&uri);
                if self.engine.document_text(&uri).is_some() {
                    self.engine.close_document(&uri);
                    // Clear the client's squiggles; a closed file's diagnostics
                    // otherwise persist in the problems panel forever.
                    return with_messages(Response::Notify(publish(&uri, Vec::new())), answered);
                }
                with_messages(Response::None, answered)
            }

            "textDocument/inlayHint" if self.live.enabled => {
                let range = hint_range(&req.params);
                match self.live.documents.get_mut(&uri) {
                    Some(doc) if doc.running.is_some() => {
                        if let Some(id) = id {
                            doc.waiting.push((id, range));
                        }
                        Response::None
                    }
                    Some(doc) => reply(&id, hints_json(&doc.hints, range)),
                    None => reply(&id, json!([])),
                }
            }

            "textDocument/inlayHint" if self.memory_hints.is_some() => {
                let hints = match (&self.memory_hints, self.engine.document_text(&uri)) {
                    (Some(of), Some(text)) => of(&text),
                    _ => Vec::new(),
                };
                reply(&id, hints_json(&hints, hint_range(&req.params)))
            }

            // A file changed on disk: a bidama holding it is loaded again on
            // its next use.
            "workspace/didChangeWatchedFiles" => {
                let changes = req
                    .params
                    .get("changes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for c in changes {
                    if let Some(p) = c.get("uri").and_then(Value::as_str).and_then(path_of) {
                        self.engine.invalidate_path(&p);
                    }
                }
                Response::None
            }

            "textDocument/formatting" => {
                let Some(text) = self.engine.document_text(&uri) else {
                    return reply(&id, Value::Null);
                };
                match self.engine.formatted(&uri) {
                    // `null`, not an empty edit list: an unformattable document
                    // must not look like one that was already canonical.
                    None => reply(&id, Value::Null),
                    Some(formatted) => {
                        let whole = LineIndex::new(&text).whole_document();
                        reply(
                            &id,
                            json!([{ "range": range_json(whole), "newText": formatted }]),
                        )
                    }
                }
            }

            "textDocument/semanticTokens/full" => {
                // An unknown document replies null, not an empty token list.
                // Empty `data` is a positive claim — "this buffer has no
                // colour" — and a client caches it; null says "no answer",
                // which is the truth when the document was never opened.
                let Some(text) = self.engine.document_text(&uri) else {
                    return reply(&id, Value::Null);
                };
                let data = tokens::encode(&tokens::semantic_tokens(&text));
                reply(&id, json!({ "data": data }))
            }

            "textDocument/hover" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                match hover_of(&self.engine, &uri, offset) {
                    None => reply(&id, Value::Null),
                    Some(h) => reply(
                        &id,
                        json!({ "contents": { "kind": "markdown", "value": self.hover_markdown(&uri, &h) } }),
                    ),
                }
            }

            // Quick fixes: the check stage's own suggested repairs for every
            // diagnostic touching the requested range, and `source.fixAll`,
            // which applies exactly what `blue check --fix` would.
            "textDocument/codeAction" => {
                if self.engine.document_text(&uri).is_none() {
                    return reply(&id, json!([]));
                }
                let at = |k: &str| Position {
                    line: u32_at(&req.params, &["range", k, "line"]).unwrap_or(0),
                    character: u32_at(&req.params, &["range", k, "character"]).unwrap_or(0),
                };
                let only: Vec<String> = req
                    .params
                    .get("context")
                    .and_then(|c| c.get("only"))
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let asked = Asked {
                    start: at("start"),
                    end: at("end"),
                    only,
                };
                match self.live.documents.get_mut(&uri) {
                    Some(doc) if doc.witnessing => {
                        if let Some(id) = id {
                            doc.asked.push((id, asked));
                        }
                        Response::None
                    }
                    _ => reply(&id, self.code_actions(&uri, &asked)),
                }
            }

            "workspace/executeCommand" => {
                let told = req
                    .params
                    .pointer("/arguments/0")
                    .and_then(Value::as_str)
                    .filter(|_| str_at(&req.params, &["command"]).as_deref() == Some(SHOW));
                match told {
                    Some(told) => with_messages(
                        reply(&id, Value::Null),
                        vec![json!({
                            "jsonrpc": "2.0",
                            "method": "window/showMessage",
                            "params": { "type": 3, "message": told },
                        })],
                    ),
                    None => failed(&id, "no command has that name"),
                }
            }

            // Ranked by the resolution tiers: locals, this file, its `use`
            // lists, builtins — then names one `use` away, each with the edit
            // that adds it.
            "textDocument/completion" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                let text = self.engine.document_text(&uri).unwrap_or_default();
                let items = self.menu(&uri, &text, offset);
                reply(&id, json!({ "isIncomplete": false, "items": items }))
            }

            "textDocument/onTypeFormatting" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                let text = self.engine.document_text(&uri).unwrap_or_default();
                let (lines, line, _) = page::above(&text, offset);
                let at = lines.len() - 1;
                let wanted = self
                    .decided("stepped", &[json!(lines), json!(at)])
                    .and_then(|w| usize::try_from(w.as_u64()?).ok());
                let edits = wanted.map(|w| {
                    let here = lines[at].len() - lines[at].trim_start_matches(' ').len();
                    json!({
                        "range": {
                            "start": { "line": line, "character": 0 },
                            "end": { "line": line, "character": here },
                        },
                        "newText": " ".repeat(w),
                    })
                });
                reply(&id, json!(edits.into_iter().collect::<Vec<_>>()))
            }

            "textDocument/documentHighlight" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                let text = self.engine.document_text(&uri).unwrap_or_default();
                let index = LineIndex::new(&text);
                let lit: Vec<Value> = self
                    .engine
                    .references(&uri, offset, true)
                    .iter()
                    .filter(|l| l.file == FileRef::Document(uri.clone()))
                    .map(|l| json!({ "range": range_json(index.range(l.span)) }))
                    .collect();
                reply(&id, Value::Array(lit))
            }

            "textDocument/foldingRange" => {
                let Some(text) = self.engine.document_text(&uri) else {
                    return reply(&id, Value::Null);
                };
                let ask = |word: &str, asked: &[Value]| self.decided(word, asked);
                let Some(found) = page::folds(self.folds.get(&uri), &text, &ask) else {
                    return reply(&id, Value::Null);
                };
                let ranges = page::folding_ranges(&found);
                self.folds.insert(uri, (text, found));
                reply(&id, Value::Array(ranges))
            }

            "textDocument/selectionRange" => {
                let Some(a) = self.engine.analysis(&uri) else {
                    return reply(&id, Value::Null);
                };
                let index = LineIndex::new(&a.text);
                let forms = a.parsed.as_ref().as_ref().map_or(&[][..], Vec::as_slice);
                let positions = req.params.get("positions").and_then(Value::as_array);
                let chains: Vec<Value> = positions
                    .into_iter()
                    .flatten()
                    .map(|p| {
                        let offset = index.offset(Position {
                            line: u32_at(p, &["line"]).unwrap_or(0),
                            character: u32_at(p, &["character"]).unwrap_or(0),
                        });
                        let asked = [json!(page::form_at(forms, offset)), json!(offset)];
                        let grown = self.decided("grown", &asked).unwrap_or_default();
                        page::chain(&grown, offset, &index)
                    })
                    .collect();
                reply(&id, Value::Array(chains))
            }

            "textDocument/definition" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                let Some(a) = self.engine.analysis(&uri) else {
                    return reply(&id, Value::Null);
                };
                let found = a.definition(&self.engine, offset);
                let locations: Vec<Value> = found
                    .iter()
                    .filter_map(|l| self.location_json(&uri, l))
                    .collect();
                reply(&id, Value::Array(locations))
            }

            "textDocument/references" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                let declarations = req
                    .params
                    .get("context")
                    .and_then(|c| c.get("includeDeclaration"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let locations: Vec<Value> = self
                    .engine
                    .references(&uri, offset, declarations)
                    .iter()
                    .filter_map(|l| self.location_json(&uri, l))
                    .collect();
                reply(&id, Value::Array(locations))
            }

            "textDocument/prepareRename" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                let text = self.engine.document_text(&uri).unwrap_or_default();
                match self.engine.prepare_rename(&uri, offset) {
                    Ok((span, placeholder)) => reply(
                        &id,
                        json!({ "range": range_json(LineIndex::new(&text).range(span)), "placeholder": placeholder }),
                    ),
                    Err(refusal) => failed(&id, &refusal.to_string()),
                }
            }

            // Refused, with the reason, when the new name would change what
            // any reference means.
            "textDocument/rename" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                let new_name = str_at(&req.params, &["newName"]).unwrap_or_default();
                match self.engine.rename(&uri, offset, &new_name) {
                    Ok(per_document) => {
                        let mut changes = serde_json::Map::new();
                        for (doc, edits) in per_document {
                            let text = self.engine.document_text(&doc).unwrap_or_default();
                            let index = LineIndex::new(&text);
                            let list: Vec<Value> = edits
                                .iter()
                                .map(|(s, t)| json!({ "range": range_json(index.range(*s)), "newText": t }))
                                .collect();
                            changes.insert(doc, Value::Array(list));
                        }
                        reply(&id, json!({ "changes": changes }))
                    }
                    Err(refusal) => failed(&id, &refusal.to_string()),
                }
            }

            "textDocument/documentSymbol" => {
                let Some(a) = self.engine.analysis(&uri) else {
                    return reply(&id, Value::Null);
                };
                let index = LineIndex::new(&a.text);
                let symbols: Vec<Value> = a
                    .items()
                    .iter()
                    .map(|i| {
                        json!({
                            "name": i.name,
                            "detail": i.signature,
                            "kind": symbol_kind(i.kind),
                            "range": range_json(index.range(i.span)),
                            "selectionRange": range_json(index.range(i.name_span)),
                        })
                    })
                    .collect();
                reply(&id, Value::Array(symbols))
            }

            "workspace/symbol" => {
                let query = str_at(&req.params, &["query"]).unwrap_or_default();
                let mut out = Vec::new();
                for s in self.engine.workspace_symbols(&query) {
                    let Some(location) = self.location_json("", &s.at) else {
                        continue;
                    };
                    out.push(json!({
                        "name": s.item.name,
                        "kind": symbol_kind(s.item.kind),
                        "containerName": s.container,
                        "location": location,
                    }));
                }
                reply(&id, Value::Array(out))
            }

            "textDocument/signatureHelp" => {
                let Some(offset) = self.offset_of(&uri, &req.params) else {
                    return reply(&id, Value::Null);
                };
                match self.engine.signature_at(&uri, offset) {
                    None => reply(&id, Value::Null),
                    Some(s) => reply(
                        &id,
                        json!({
                            "signatures": [{
                                "label": s.label,
                                "documentation": s.doc,
                                "parameters": s.parameters.iter().map(|p| json!({ "label": p })).collect::<Vec<_>>(),
                            }],
                            "activeSignature": 0,
                            "activeParameter": s.active,
                        }),
                    ),
                }
            }

            // `blue/shift` — the reading. A custom method because LSP has no
            // standard "where am I on this language's own continuum", which is
            // the point: no other language has one to report.
            "blue/shift" => match self.shift(&uri) {
                Some(s) => reply(&id, shift_json(&s)),
                None => reply(&id, Value::Null),
            },

            // An unknown METHOD with an id is an error reply; an unknown
            // NOTIFICATION is silence, per the JSON-RPC spec. Replying to a
            // notification is a protocol violation some clients treat as fatal.
            _ => match id {
                Some(id) => Response::Reply(error_reply(&id, -32601, "method not found")),
                None => Response::None,
            },
        }
    }

    /// The stdio loop. The only part of this crate that does I/O: `input` is
    /// read on its own thread, and its messages and finished live
    /// evaluations are answered here, in the order they arrive.
    pub fn serve<R: BufRead + Send, W: Write>(
        &mut self,
        input: R,
        mut output: W,
    ) -> std::io::Result<()> {
        let (events, inbox) = mpsc::channel();
        self.live.events = Some(events.clone());
        let served = std::thread::scope(|scope| {
            scope.spawn(move || read_messages(input, &events));
            let served = self.pump(&inbox, &mut output);
            drop(inbox);
            served
        });
        self.live.events = None;
        for doc in self.live.documents.values_mut() {
            doc.running = None;
            if let Some(worker) = doc.worker.take() {
                worker.supersede();
            }
        }
        served
    }

    fn pump<W: Write>(&mut self, inbox: &Receiver<Event>, output: &mut W) -> std::io::Result<()> {
        loop {
            let event = match inbox.try_recv() {
                Err(TryRecvError::Empty) if self.warm() => continue,
                Err(TryRecvError::Empty) => inbox.recv().ok(),
                got => got.ok(),
            };
            let Some(event) = event else {
                break;
            };
            match event {
                Event::Message(msg) => {
                    let response = self.handle_value(&msg);
                    write_response(output, response)?;
                    if self.shutting_down {
                        break;
                    }
                }
                Event::Evaluated {
                    uri,
                    generation,
                    found,
                } => {
                    for m in self.evaluated(&uri, generation, found) {
                        write_message(output, &m)?;
                    }
                }
                Event::Witnessed {
                    uri,
                    generation,
                    witnessed,
                } => {
                    for m in self.witnessed(&uri, generation, witnessed) {
                        write_message(output, &m)?;
                    }
                }
                Event::Closed(result) => return result,
            }
        }
        Ok(())
    }

    /// What `editor.b` answers to `word`, or nothing when there is no such
    /// program here or it failed; why it failed goes to the log.
    fn decided(&self, word: &str, asked: &[Value]) -> Option<Value> {
        match self.editor.as_ref()?(word, asked) {
            Ok(said) => Some(said).filter(|s| !s.is_null()),
            Err(why) => {
                eprintln!("blue lsp: editor.b, {word}: {why}");
                None
            }
        }
    }

    fn menu(&self, uri: &str, text: &str, offset: usize) -> Vec<Value> {
        let (lines, _, column) = page::above(text, offset);
        let ask = |more: Value| {
            let mut facts = more;
            facts["lines"] = json!(lines);
            facts["column"] = json!(column);
            self.decided("menu", &[facts]).unwrap_or_default()
        };
        if page::after_dot(text, offset) {
            let said = ask(json!({ "records": self.engine.records(uri) }));
            if let Some(fields) = said["fields"].as_array() {
                return page::field_rows(fields);
            }
        }
        let found = self.engine.completions(uri, offset);
        let taste = self.taste;
        let said = if taste.snippets && (taste.arguments || taste.forms) {
            ask(json!({ "words": page::words(&found) }))
        } else {
            Value::Null
        };
        let forms = said["forms"].as_array().filter(|_| taste.forms);
        let mut rows = forms.map_or_else(Vec::new, |f| page::form_rows(f));
        let starts: Vec<Value> = rows.iter().map(|r| r["label"].clone()).collect();
        let index = LineIndex::new(text);
        for (rank, c) in found.into_iter().enumerate() {
            if c.kind == blue_lang_mondou::CompletionKind::Keyword
                && starts.iter().any(|s| *s == c.label)
            {
                continue;
            }
            let mut row = completion_json(rank, c, &index);
            if let Some(call) = said["calls"][rank].as_str().filter(|_| taste.arguments) {
                row["insertText"] = json!(call);
                row["insertTextFormat"] = json!(2);
            }
            rows.push(row);
        }
        rows
    }

    /// Note what the first menu on `uri` would read, for [`Self::warm`].
    fn chill(&mut self, uri: &str) {
        let scope = self.engine.scope_of(path_of(uri).as_deref());
        if self.taste.warm && self.warmed.insert(scope.clone()) {
            self.cold.push(Cold::Scope(scope));
            self.cold.push(Cold::Editor);
        }
    }

    /// Read one thing the first menu needs, and say whether there was one.
    /// [`Self::serve`] does this whenever no message waits.
    pub fn warm(&mut self) -> bool {
        match self.cold.pop() {
            None => return false,
            Some(Cold::Editor) => {
                self.decided("menu", &[json!({ "lines": [""], "column": 0 })]);
            }
            Some(Cold::Scope(scope)) => {
                let named = self.engine.available(&scope).into_iter();
                self.cold
                    .extend(named.map(|name| Cold::Package(scope.clone(), name)));
            }
            Some(Cold::Package(scope, name)) => self.engine.warm(&scope, &name),
        }
        true
    }

    /// The findings of a document as the editor shows them.
    fn shown(engine: &Engine, taste: Taste, uri: &str) -> Vec<Value> {
        let layout = blue_lang_check::Code::B0024.as_str();
        let quiet = |mut d: crate::Diagnostic| {
            if d.code == Some(layout) && !taste.layout_is_error {
                d.severity = crate::Severity::Hint;
            }
            diagnostic_json(&d)
        };
        let found = diagnostics(engine, uri);
        found.into_iter().map(quiet).collect()
    }

    fn start_live(&mut self, uri: &str) -> Vec<Value> {
        let Some(events) = self.live.events.clone().filter(|_| self.live.enabled) else {
            return Vec::new();
        };
        let job = self.live_job(uri);
        let limits = self.live.limits;
        self.live.generation += 1;
        let generation = self.live.generation;
        let doc = self.live.documents.entry(uri.to_string()).or_default();
        doc.generation = generation;
        doc.running = None;
        if let Some(worker) = doc.worker.take() {
            worker.supersede();
        }
        doc.diagnostics.clear();
        doc.hints.clear();
        if let Some((text, path, snapshot)) = job {
            let cancel = live::Cancel::default();
            let running = cancel.clone();
            let uri = uri.to_string();
            let spawned = std::thread::Builder::new()
                .name("blue-lsp-live".to_string())
                .stack_size(LIVE_STACK)
                .spawn(move || {
                    let found =
                        live::evaluate(&text, &path, Box::new(snapshot.clone()), limits, &running)
                            .map(|f| (live::diagnostics(&f, &text), live::hints(&f, &text)));
                    let ran = found.is_some();
                    let _ = events.send(Event::Evaluated {
                        uri: uri.clone(),
                        generation,
                        found,
                    });
                    let witnessed = ran
                        .then(|| live::witness(&text, &path, &snapshot, limits, &running))
                        .flatten();
                    let _ = events.send(Event::Witnessed {
                        uri,
                        generation,
                        witnessed,
                    });
                });
            if spawned.is_ok() {
                doc.running = Some(cancel.clone());
                doc.worker = Some(cancel);
                doc.witnessing = true;
                return Vec::new();
            }
        }
        doc.witnessing = false;
        let asked = std::mem::take(&mut doc.asked);
        let mut out: Vec<Value> = doc
            .waiting
            .drain(..)
            .map(|(id, _)| result_message(&id, json!([])))
            .collect();
        out.extend(self.answer(uri, asked));
        out
    }

    /// The revision's witness finished: keep what it showed and answer every
    /// code action that waited for it.
    fn witnessed(
        &mut self,
        uri: &str,
        generation: u64,
        witnessed: Option<Witnessed>,
    ) -> Vec<Value> {
        let Some(doc) = self.live.documents.get_mut(uri) else {
            return Vec::new();
        };
        if doc.generation != generation {
            return Vec::new();
        }
        doc.witnessing = false;
        doc.worker = None;
        if let Some(w) = witnessed {
            doc.witnessed = w;
        }
        let asked = std::mem::take(&mut doc.asked);
        self.answer(uri, asked)
    }

    fn answer(&self, uri: &str, asked: Vec<(Value, Asked)>) -> Vec<Value> {
        asked
            .into_iter()
            .map(|(id, a)| result_message(&id, self.code_actions(uri, &a)))
            .collect()
    }

    /// The code actions on a range: each diagnostic's fixes, `source.fixAll`,
    /// and `blueshift: lock invariants` on a loose `def` head the evidence
    /// locks.
    fn code_actions(&self, uri: &str, asked: &Asked) -> Value {
        let (start, end) = (asked.start, asked.end);
        let wants = |kind: &str| {
            asked.only.is_empty()
                || asked
                    .only
                    .iter()
                    .any(|o| kind == o || kind.starts_with(&format!("{o}.")))
        };
        let mut actions = Vec::new();
        if wants("quickfix") {
            let text = self.engine.document_text(uri).unwrap_or_default();
            let whole = LineIndex::new(&text).whole_document();
            let edited = |e: &crate::analysis::TextEdit| {
                e.file.is_none()
                    && e.range != whole
                    && e.range.start.line <= end.line
                    && start.line <= e.range.end.line
            };
            for d in repaired(&self.engine, uri) {
                let there = d.range.start <= end && start <= d.range.end;
                for fix in &d.fixes {
                    if !there && !fix.edits.iter().any(edited) {
                        continue;
                    }
                    if let Some(told) = &fix.told {
                        actions.push(json!({
                            "title": fix.title,
                            "kind": "quickfix",
                            "diagnostics": [diagnostic_json(&d)],
                            "command": { "title": fix.title, "command": SHOW, "arguments": [told] },
                        }));
                        continue;
                    }
                    let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
                    for e in &fix.edits {
                        let file = e.file.as_deref().map_or_else(|| uri.to_string(), uri_of);
                        changes
                            .entry(file)
                            .or_default()
                            .push(json!({ "range": range_json(e.range), "newText": e.new_text }));
                    }
                    actions.push(json!({
                        "title": fix.title,
                        "kind": "quickfix",
                        "isPreferred": fix.preferred,
                        "diagnostics": [diagnostic_json(&d)],
                        "edit": { "changes": changes },
                    }));
                }
            }
        }
        if wants("source.fixAll") {
            let tests = |c: &blue_lang_runtime::pipeline::Checked, steps: usize| {
                let (passed, failed) = blue_lang_test::shown_hostless(c, steps);
                blue_lang_mondou::settle::Ran { passed, failed }
            };
            // A menu is asked for at every move of the cursor, so it offers
            // the sure fixes; only a request for this kind pays for proofs.
            let asked_for = asked.only.iter().any(|o| o.starts_with("source"));
            let proofs: Option<blue_lang_mondou::settle::Tests<'_>> =
                if asked_for { Some(&tests) } else { None };
            if let (Some(fixed), Some(text)) = (
                self.engine.fix_all(uri, proofs),
                self.engine.document_text(uri),
            ) {
                let whole = LineIndex::new(&text).whole_document();
                actions.push(json!({
                    "title": if asked_for {
                        "apply every fix blue can prove (blue check --fix)"
                    } else {
                        "apply every machine-applicable fix"
                    },
                    "kind": "source.fixAll",
                    "edit": { "changes": { uri: [{ "range": range_json(whole), "newText": fixed }] } },
                }));
            }
        }
        if wants(lock::KIND) {
            let live = self.live.documents.get(uri).map(|d| &d.witnessed);
            let evidence = |def: &DefHash| -> Vec<Observation> {
                let mut all: BTreeSet<Observation> =
                    live.and_then(|w| w.of(def)).cloned().unwrap_or_default();
                if let Some(store) = &self.witnesses {
                    all.extend(store.load(def));
                }
                all.into_iter().collect()
            };
            for l in lock::locks(&self.engine, uri, crate::Range { start, end }, &evidence) {
                actions.push(json!({
                    "title": lock::TITLE,
                    "kind": lock::KIND,
                    "edit": { "changes": { uri: [{ "range": range_json(l.edit.range), "newText": l.edit.new_text }] } },
                }));
            }
        }
        Value::Array(actions)
    }

    fn live_job(&self, uri: &str) -> Option<(String, PathBuf, live::Snapshot)> {
        let a = self.engine.analysis(uri)?;
        let checked = a.checked().filter(|c| c.outcome.ok())?;
        let path = a.path.clone().unwrap_or_else(|| PathBuf::from(UNTITLED));
        Some((
            a.text.to_string(),
            path,
            live::Snapshot::of(&checked.program),
        ))
    }

    fn evaluated(&mut self, uri: &str, generation: u64, found: Evaluated) -> Vec<Value> {
        let Some(doc) = self.live.documents.get_mut(uri) else {
            return Vec::new();
        };
        if doc.generation != generation {
            return Vec::new();
        }
        doc.running = None;
        if let Some((found_diagnostics, mut hints)) = found {
            if let (Some(of), Some(text)) = (&self.memory_hints, self.engine.document_text(uri)) {
                hints.extend(of(&text));
            }
            doc.diagnostics = found_diagnostics;
            doc.hints = hints;
        }
        let mut out = Vec::new();
        if !doc.diagnostics.is_empty() {
            let mut all = Self::shown(&self.engine, self.taste, uri);
            all.extend(doc.diagnostics.iter().map(diagnostic_json));
            out.push(publish(uri, all));
        }
        for (id, range) in doc.waiting.drain(..) {
            out.push(result_message(&id, hints_json(&doc.hints, range)));
        }
        out
    }

    fn close_live(&mut self, uri: &str) -> Vec<Value> {
        let Some(mut doc) = self.live.documents.remove(uri) else {
            return Vec::new();
        };
        if let Some(worker) = doc.worker.take() {
            worker.supersede();
        }
        doc.waiting
            .drain(..)
            .map(|(id, _)| result_message(&id, json!([])))
            .chain(
                doc.asked
                    .drain(..)
                    .map(|(id, _)| result_message(&id, json!([]))),
            )
            .collect()
    }

    /// The byte offset a request's `position` names in its document.
    fn offset_of(&self, uri: &str, params: &Value) -> Option<usize> {
        let text = self.engine.document_text(uri)?;
        let pos = Position {
            line: u32_at(params, &["position", "line"]).unwrap_or(0),
            character: u32_at(params, &["position", "character"]).unwrap_or(0),
        };
        Some(LineIndex::new(&text).offset(pos))
    }

    fn diagnostics_notification(&self, uri: &str) -> Value {
        publish(uri, Self::shown(&self.engine, self.taste, uri))
    }

    /// The reading, from the tree the engine parsed this revision into.
    fn shift(&self, uri: &str) -> Option<crate::Shift> {
        let a = self.engine.analysis(uri)?;
        let forms = a.parsed.as_ref().as_ref().ok().map(Vec::as_slice);
        Some(crate::shift::shift_of_tree(&a.text, forms))
    }

    /// A `blue/shift` notification, pushed on open and on every change.
    fn shift_notification(&self, uri: &str) -> Value {
        let mut params = self.shift(uri).map_or(Value::Null, |s| shift_json(&s));
        if let Some(obj) = params.as_object_mut() {
            obj.insert("uri".to_string(), json!(uri));
        }
        json!({ "jsonrpc": "2.0", "method": "blue/shift", "params": params })
    }

    /// Hover: the signature, where it resolved, its doc line, and under it
    /// the document's shift reading. A custom request only helps a client
    /// that knows to ask; hover works in every editor today, which is what
    /// makes the shift *always visible* rather than opt-in.
    fn hover_markdown(&self, uri: &str, h: &crate::analysis::Hover) -> String {
        let mut md = format_code(&h.signature);
        md.push_str("\n\n");
        md.push_str(&h.namespace);
        if let Some(doc) = &h.doc {
            md.push_str("\n\n");
            md.push_str(doc);
        }
        if !h.derived.is_empty() {
            md.push_str("\n\n");
            for line in &h.derived {
                md.push_str("- ");
                md.push_str(line);
                md.push('\n');
            }
        }
        if let Some(reading) = self.shift(uri) {
            md.push_str("\n\n---\n\n");
            md.push_str(&reading.summary());
            if let Some(rung) = reading.rung {
                md.push_str("\n\n");
                md.push_str(rung.meaning());
            }
            // Name what is holding it back — the actionable half.
            let held = reading.holding_back();
            if !held.is_empty() {
                md.push_str("\n\nshifting further:");
                for f in held.iter().take(3) {
                    md.push_str("\n- ");
                    md.push_str(&f.detail);
                }
            }
        }
        md
    }

    /// A located span as an LSP `Location`: an open document by its uri,
    /// any other file by a `file://` uri of its path.
    fn location_json(&self, from: &str, l: &Located) -> Option<Value> {
        let (uri, text) = match &l.file {
            FileRef::Document(doc) => (doc.clone(), self.engine.document_text(doc)?.to_string()),
            FileRef::Path(p) => {
                let text = match self.engine.analysis(from) {
                    Some(a) => a.file_text(&l.file).map(str::to_string),
                    None => None,
                }
                .or_else(|| std::fs::read_to_string(p).ok())?;
                (uri_of(p), text)
            }
        };
        Some(json!({ "uri": uri, "range": range_json(LineIndex::new(&text).range(l.span)) }))
    }
}

/// Handle one message against a fresh server. For callers that do not need
/// document state to persist.
pub fn handle(msg: &Value) -> Response {
    Server::new().handle_value(msg)
}

fn capabilities(live: bool) -> Value {
    let mut caps = json!({
        "capabilities": {
            // 1 = Full. Incremental sync is NOT advertised, because this server
            // does not apply incremental edits; advertising it and then using
            // only the last change would silently desynchronise the buffer.
            "textDocumentSync": 1,
            "documentFormattingProvider": true,
            "hoverProvider": true,
            "executeCommandProvider": { "commands": [SHOW] },
            "codeActionProvider": { "codeActionKinds": ["quickfix", "source.fixAll", lock::KIND] },
            "completionProvider": { "resolveProvider": false, "triggerCharacters": [":", "."] },
            "documentOnTypeFormattingProvider": { "firstTriggerCharacter": "d" },
            "documentHighlightProvider": true,
            "foldingRangeProvider": true,
            "selectionRangeProvider": true,
            "definitionProvider": true,
            "referencesProvider": true,
            "renameProvider": { "prepareProvider": true },
            "documentSymbolProvider": true,
            "workspaceSymbolProvider": true,
            "signatureHelpProvider": { "triggerCharacters": ["(", ","] },
            // Colour. The legend is derived from `tokens::SemanticTokenType`,
            // never written out here — the enum's order IS the wire format,
            // and a second spelling of it is a way to repaint every buffer
            // wrongly with a one-line edit.
            //
            // `range` is deliberately absent: blue lexes a whole document
            // fast enough that a range request would add a second code path
            // for no measured gain, and a client falls back to `full`.
            "semanticTokensProvider": {
                "legend": {
                    "tokenTypes": tokens::legend_types(),
                    "tokenModifiers": tokens::legend_modifiers(),
                },
                "full": true,
            },
        },
        "serverInfo": { "name": "blue-lsp", "version": crate::version() },
    });
    if live {
        caps["capabilities"]["inlayHintProvider"] = json!(true);
    }
    caps
}

fn with_messages(response: Response, more: Vec<Value>) -> Response {
    if more.is_empty() {
        return response;
    }
    let mut all = match response {
        Response::None => Vec::new(),
        Response::Reply(v) | Response::Notify(v) => vec![v],
        Response::ReplyAndNotify(a, b) => vec![a, b],
        Response::Messages(all) => all,
    };
    all.extend(more);
    Response::Messages(all)
}

fn result_message(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// The range an inlay-hint request asks about, when it names one.
fn hint_range(params: &Value) -> Option<crate::Range> {
    let at = |k: &str| {
        Some(Position {
            line: u32_at(params, &["range", k, "line"])?,
            character: u32_at(params, &["range", k, "character"])?,
        })
    };
    at("start")
        .zip(at("end"))
        .map(|(start, end)| crate::Range { start, end })
}

fn hints_json(hints: &[live::Hint], range: Option<crate::Range>) -> Value {
    Value::Array(
        hints
            .iter()
            .filter(|h| range.is_none_or(|r| r.start <= h.position && h.position <= r.end))
            .map(|h| {
                json!({
                    "position": { "line": h.position.line, "character": h.position.character },
                    "label": h.label,
                    "paddingLeft": true,
                })
            })
            .collect(),
    )
}

fn reply(id: &Option<Value>, result: Value) -> Response {
    match id {
        Some(id) => Response::Reply(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
        // A request with no id is a notification; a reply would be a protocol
        // violation.
        None => Response::None,
    }
}

/// A request understood and refused, with the reason a person reads.
fn failed(id: &Option<Value>, message: &str) -> Response {
    match id {
        Some(id) => Response::Reply(error_reply(id, REQUEST_FAILED, message)),
        None => Response::None,
    }
}

fn error_reply(id: &Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": serde_json::to_value(Error { code, message }).unwrap_or(Value::Null),
    })
}

/// A completion as LSP JSON: ranked by tier through `sortText`, its
/// namespace and tier in `labelDetails`, and the `use` it needs, if any, as
/// an additional edit.
fn completion_json(rank: usize, c: blue_lang_mondou::Completion, index: &LineIndex) -> Value {
    let kind = match c.kind {
        blue_lang_mondou::CompletionKind::Function => 3,
        blue_lang_mondou::CompletionKind::Value => 6,
        blue_lang_mondou::CompletionKind::Keyword => 14,
    };
    let mut v = json!({
        "label": c.label,
        "kind": kind,
        "detail": c.namespace,
        "labelDetails": { "description": c.tier.label() },
        "sortText": format!("{}{rank:05}", c.tier as u8),
    });
    let Some(obj) = v.as_object_mut() else {
        return v;
    };
    if let Some(insert) = c.insert {
        obj.insert("insertText".to_string(), json!(insert));
    }
    let documentation = match (c.signature, c.doc) {
        (Some(s), Some(d)) => Some(format!("{}\n\n{d}", format_code(&s))),
        (Some(s), None) => Some(format_code(&s)),
        (None, Some(d)) => Some(d),
        (None, None) => None,
    };
    if let Some(d) = documentation {
        obj.insert(
            "documentation".to_string(),
            json!({ "kind": "markdown", "value": d }),
        );
    }
    if let Some((span, text)) = c.edit {
        obj.insert(
            "additionalTextEdits".to_string(),
            json!([{ "range": range_json(index.range(span)), "newText": text }]),
        );
    }
    v
}

/// LSP `SymbolKind`.
fn symbol_kind(kind: blue_lang_mondou::ItemKind) -> i64 {
    use blue_lang_mondou::ItemKind;
    use blue_lang_syntax::scope::DefinitionKind;
    match kind {
        ItemKind::Definition(DefinitionKind::Function | DefinitionKind::Macro) => 12,
        ItemKind::Definition(DefinitionKind::Value) => 13,
        ItemKind::Definition(DefinitionKind::Record) => 23,
        ItemKind::Definition(DefinitionKind::Union) => 10,
        ItemKind::Test => 24,
        ItemKind::Use => 2,
    }
}

/// A diagnostic as LSP JSON: the registry code in `code`, the help line
/// appended to the message.
fn diagnostic_json(d: &crate::Diagnostic) -> Value {
    let mut message = d.message.clone();
    if let Some(help) = &d.help {
        message.push_str("\nhelp: ");
        message.push_str(help);
    }
    let mut v = json!({
        "range": range_json(d.range),
        "severity": d.severity as i64,
        "source": d.source,
        "message": message,
    });
    if let (Some(code), Some(obj)) = (d.code, v.as_object_mut()) {
        obj.insert("code".to_string(), json!(code));
    }
    v
}

fn publish(uri: &str, diagnostics: Vec<Value>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": { "uri": uri, "diagnostics": diagnostics },
    })
}

/// The reading as JSON.
fn shift_json(s: &crate::Shift) -> Value {
    json!({
        "rung": s.rung.map(|r| r.label()),
        "ramp": s.rung.map(crate::Rung::ramp),
        "meaning": s.rung.map(crate::Rung::meaning),
        "summary": s.summary(),
        "analysedNodes": s.analysed_nodes,
        "typedDeclarations": s.typed_declarations,
        "totalDeclarations": s.total_declarations,
        "factors": s.factors.iter().map(|f| json!({
            "kind": f.kind.label(),
            "subject": f.subject,
            "shiftsForward": f.kind.shifts_forward(),
            "range": range_json(f.range),
            "detail": f.detail,
        })).collect::<Vec<_>>(),
    })
}

pub(crate) fn range_json(r: crate::Range) -> Value {
    json!({
        "start": { "line": r.start.line, "character": r.start.character },
        "end": { "line": r.end.line, "character": r.end.character },
    })
}

/// A signature as a markdown code block. Built by concatenation rather than
/// `format!` of arbitrary structure — see the fleet's typed-emission rule.
fn format_code(sig: &str) -> String {
    let mut out = String::with_capacity(sig.len() + 16);
    out.push_str("```blue\n");
    out.push_str(sig);
    out.push_str("\n```");
    out
}

fn workspace_folders(params: &Value) -> Vec<PathBuf> {
    let listed: Vec<PathBuf> = params
        .get("workspaceFolders")
        .and_then(Value::as_array)
        .map(|fs| {
            fs.iter()
                .filter_map(|f| f.get("uri").and_then(Value::as_str))
                .filter_map(path_of)
                .collect()
        })
        .unwrap_or_default();
    if !listed.is_empty() {
        return listed;
    }
    params
        .get("rootUri")
        .and_then(Value::as_str)
        .and_then(path_of)
        .or_else(|| {
            params
                .get("rootPath")
                .and_then(Value::as_str)
                .map(PathBuf::from)
        })
        .into_iter()
        .collect()
}

/// The file a `file://` uri names; `None` for any other scheme.
fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok().map(PathBuf::from)
}

/// A `file://` uri for `path`, escaping what a uri cannot hold.
fn uri_of(path: &std::path::Path) -> String {
    let mut out = String::from("file://");
    for b in path.display().to_string().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn str_at(v: &Value, path: &[&str]) -> Option<String> {
    let mut cur = v;
    for key in path {
        cur = cur.get(key)?;
    }
    cur.as_str().map(str::to_string)
}

fn u32_at(v: &Value, path: &[&str]) -> Option<u32> {
    let mut cur = v;
    for key in path {
        cur = cur.get(key)?;
    }
    cur.as_u64().map(|n| n as u32)
}

fn read_messages<R: BufRead>(mut input: R, events: &Sender<Event>) {
    let closed = loop {
        match read_message(&mut input) {
            Ok(Some(msg)) => {
                if events.send(Event::Message(msg)).is_err() {
                    return;
                }
            }
            Ok(None) => break Ok(()),
            Err(e) => break Err(e),
        }
    };
    let _ = events.send(Event::Closed(closed));
}

fn write_response<W: Write>(output: &mut W, response: Response) -> std::io::Result<()> {
    match response {
        Response::None => Ok(()),
        Response::Reply(v) | Response::Notify(v) => write_message(output, &v),
        Response::ReplyAndNotify(a, b) => {
            write_message(output, &a)?;
            write_message(output, &b)
        }
        Response::Messages(all) => {
            for m in all {
                write_message(output, &m)?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Only the tests assert on severity codes, so this is imported here rather
    // than at module scope where it would be dead in a normal build.
    use crate::Severity;

    const PROGRAM: &str = "def add(a: Int, b: Int) -> Int\n  a + b\nend";

    fn open(server: &mut Server, uri: &str, text: &str) -> Response {
        server.handle_value(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": uri, "text": text } },
        }))
    }

    /// The diagnostics push from an open/change, which now also carries a
    /// `blue/shift` push alongside it.
    fn diagnostics_of(r: &Response) -> Value {
        match r {
            Response::Notify(v) => v.clone(),
            Response::Messages(all) => all
                .iter()
                .find(|m| m["method"] == json!("textDocument/publishDiagnostics"))
                .cloned()
                .expect("a diagnostics push"),
            other => panic!("expected a push, got {other:?}"),
        }
    }

    fn req(id: i64, method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    }

    /// Each advertised provider and the request it promises an answer to.
    const ADVERTISED: &[(&str, &str)] = &[
        ("documentFormattingProvider", "textDocument/formatting"),
        ("hoverProvider", "textDocument/hover"),
        ("codeActionProvider", "textDocument/codeAction"),
        ("completionProvider", "textDocument/completion"),
        ("definitionProvider", "textDocument/definition"),
        ("referencesProvider", "textDocument/references"),
        ("renameProvider", "textDocument/rename"),
        ("documentSymbolProvider", "textDocument/documentSymbol"),
        ("workspaceSymbolProvider", "workspace/symbol"),
        ("signatureHelpProvider", "textDocument/signatureHelp"),
        ("semanticTokensProvider", "textDocument/semanticTokens/full"),
        ("inlayHintProvider", "textDocument/inlayHint"),
        ("executeCommandProvider", "workspace/executeCommand"),
        (
            "documentHighlightProvider",
            "textDocument/documentHighlight",
        ),
        (
            "documentOnTypeFormattingProvider",
            "textDocument/onTypeFormatting",
        ),
        ("foldingRangeProvider", "textDocument/foldingRange"),
        ("selectionRangeProvider", "textDocument/selectionRange"),
    ];

    /// Requests a client may send that this server does not answer, so it
    /// must not claim them.
    const NOT_IMPLEMENTED: &[(&str, &str)] = &[
        ("typeDefinitionProvider", "textDocument/typeDefinition"),
        ("implementationProvider", "textDocument/implementation"),
        ("declarationProvider", "textDocument/declaration"),
        (
            "documentRangeFormattingProvider",
            "textDocument/rangeFormatting",
        ),
        ("codeLensProvider", "textDocument/codeLens"),
        ("documentLinkProvider", "textDocument/documentLink"),
        ("callHierarchyProvider", "textDocument/prepareCallHierarchy"),
    ];

    /// **`initialize` advertises exactly what is implemented**, in both
    /// directions: every capability it lists has a request arm that answers
    /// (not `method not found`), every capability key is one this test knows,
    /// and every request it does not answer is absent. A capability claimed
    /// and not delivered is worse than one absent: the client stops offering
    /// its own fallback.
    ///
    /// Red run (2026-10-10): `definitionProvider` advertised with the
    /// `textDocument/definition` arm removed — `definitionProvider is
    /// advertised and textDocument/definition answers method not found`.
    #[test]
    fn initialize_advertises_only_what_is_implemented() {
        let Response::Reply(r) = handle(&req(1, "initialize", json!({}))) else {
            panic!("expected a reply");
        };
        let caps = r["result"]["capabilities"]
            .as_object()
            .expect("capabilities");
        let mut known: Vec<&str> = ADVERTISED.iter().map(|(c, _)| *c).collect();
        known.push("textDocumentSync");
        for key in caps.keys() {
            assert!(
                known.contains(&key.as_str()),
                "`{key}` is advertised and nothing here says it is implemented"
            );
        }
        let answers = |method: &str| {
            let mut s = Server::new();
            open(&mut s, "file:///caps.b", PROGRAM);
            let params = json!({
                "textDocument": { "uri": "file:///caps.b" },
                "position": { "line": 0, "character": 5 },
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
                "context": { "includeDeclaration": true, "diagnostics": [] },
                "newName": "plus",
                "query": "",
            });
            match s.handle_value(&req(2, method, params)) {
                Response::Reply(r) => r["error"]["code"] != json!(-32601),
                _ => false,
            }
        };
        for (cap, method) in ADVERTISED {
            assert!(
                caps.contains_key(*cap),
                "`{cap}` is implemented and not advertised"
            );
            assert!(
                answers(method),
                "{cap} is advertised and {method} answers method not found"
            );
        }
        for (cap, method) in NOT_IMPLEMENTED {
            assert!(
                !caps.contains_key(*cap),
                "`{cap}` is advertised and not implemented"
            );
            assert!(
                !answers(method),
                "{method} answers and `{cap}` is not advertised"
            );
        }
        assert_eq!(
            caps["codeActionProvider"]["codeActionKinds"],
            json!(["quickfix", "source.fixAll", "refactor.rewrite"])
        );
        assert_eq!(caps["renameProvider"]["prepareProvider"], json!(true));
    }

    const TYPO: &str = "def f(xs)\n  lenght(xs)\nend\n\ndef g(x, y)\n  x\nend\n";

    /// **A published diagnostic carries its registry code**, and its help
    /// line. Red run (2026-09-29): `diagnostic_json` without the `code`
    /// insert — `left: Null, right: String("B0001")`.
    #[test]
    fn diagnostics_carry_their_code() {
        let mut s = Server::new();
        let r = open(&mut s, "file:///t.b", TYPO);
        let d = diagnostics_of(&r);
        let items = d["params"]["diagnostics"].as_array().expect("array");
        assert_eq!(items.len(), 2, "{items:?}");
        assert_eq!(items[0]["code"], json!("B0001"));
        assert_eq!(items[0]["severity"], json!(1));
        assert!(
            items[0]["message"]
                .as_str()
                .is_some_and(|m| m.contains("help: did you mean `length` (builtin)?")),
            "{}",
            items[0]["message"]
        );
        assert_eq!(items[1]["code"], json!("B0002"));
        assert_eq!(items[1]["severity"], json!(2), "unused is a warning");
    }

    /// **A code action applies the check stage's fix.** The suggestion is
    /// offered and not preferred; the machine-applicable rename is preferred.
    /// Red run (2026-09-29): the `codeAction` arm removed — the request falls
    /// to `method not found`, and `r["result"]` is `Null`.
    #[test]
    fn code_actions_offer_the_fixes() {
        let mut s = Server::new();
        open(&mut s, "file:///t.b", TYPO);
        let whole =
            json!({ "start": { "line": 0, "character": 0 }, "end": { "line": 9, "character": 0 } });
        let Response::Reply(r) = s.handle_value(&req(
            7,
            "textDocument/codeAction",
            json!({ "textDocument": { "uri": "file:///t.b" }, "range": whole, "context": { "diagnostics": [], "only": ["quickfix"] } }),
        )) else {
            panic!("expected a reply");
        };
        let actions = r["result"].as_array().expect("an array of actions");
        let titles: Vec<(&str, bool)> = actions
            .iter()
            .map(|a| {
                (
                    a["title"].as_str().unwrap_or(""),
                    a["isPreferred"] == json!(true),
                )
            })
            .collect();
        assert_eq!(
            titles,
            vec![
                ("replace with `length` (builtin)", false),
                ("rename to `_y`", true)
            ]
        );
        let edit = &actions[0]["edit"]["changes"]["file:///t.b"][0];
        assert_eq!(edit["newText"], json!("length"));
        assert_eq!(edit["range"]["start"], json!({ "line": 1, "character": 2 }));
        assert_eq!(edit["range"]["end"], json!({ "line": 1, "character": 8 }));
    }

    #[test]
    fn a_fix_no_edit_makes_is_shown_and_runs_nothing() {
        let mut s = Server::new();
        let ask = |command: &str| json!({ "command": command, "arguments": ["then run `nix run .#regen`"] });
        let said = s.handle_value(&req(1, "workspace/executeCommand", ask("blue.show")));
        let Response::Messages(said) = said else {
            panic!("expected a reply and a message: {said:?}");
        };
        assert_eq!(said[0]["result"], Value::Null);
        assert_eq!(said[1]["method"], json!("window/showMessage"));
        assert_eq!(
            said[1]["params"]["message"],
            json!("then run `nix run .#regen`")
        );
        let refused = s.handle_value(&req(2, "workspace/executeCommand", ask("sh")));
        assert!(matches!(refused, Response::Reply(r) if r["error"].is_object()));
    }

    /// **Completion is the check stage's name table**, prefix-filtered, each
    /// item naming its namespace.
    #[test]
    fn completion_offers_names_in_scope() {
        let mut s = Server::new();
        let text = "def lengthy(x)\n  x\nend\n\nlen\n";
        open(&mut s, "file:///c.b", text);
        let Response::Reply(r) = s.handle_value(&req(
            8,
            "textDocument/completion",
            json!({ "textDocument": { "uri": "file:///c.b" }, "position": { "line": 4, "character": 3 } }),
        )) else {
            panic!("expected a reply");
        };
        let items = r["result"]["items"].as_array().expect("items");
        let got: Vec<(&str, &str)> = items
            .iter()
            .map(|i| {
                (
                    i["label"].as_str().unwrap_or(""),
                    i["detail"].as_str().unwrap_or(""),
                )
            })
            .collect();
        assert!(got.contains(&("lengthy", "this file")), "{got:?}");
        assert!(got.contains(&("length", "builtin")), "{got:?}");
        assert!(got.iter().all(|(l, _)| l.starts_with("len")), "{got:?}");
    }

    #[test]
    fn initialize_advertises_semantic_tokens_with_a_derived_legend() {
        let Response::Reply(r) = handle(&req(1, "initialize", json!({}))) else {
            panic!("expected a reply");
        };
        let provider = &r["result"]["capabilities"]["semanticTokensProvider"];

        assert_eq!(provider["full"], json!(true));
        // `range` is not implemented, so it is not claimed.
        assert!(provider.get("range").is_none());

        // The legend must BE the enum's order. A client resolves a token's
        // type by indexing this array, so a legend that disagrees with
        // `SemanticTokenType::index()` paints every token as the wrong thing
        // while looking entirely well-formed on the wire.
        let types: Vec<&str> = provider["legend"]["tokenTypes"]
            .as_array()
            .expect("tokenTypes")
            .iter()
            .map(|v| v.as_str().expect("a string"))
            .collect();
        assert_eq!(types, tokens::legend_types());
        for ty in tokens::SemanticTokenType::ALL {
            assert_eq!(types[ty.index() as usize], ty.lsp_name());
        }

        let mods: Vec<&str> = provider["legend"]["tokenModifiers"]
            .as_array()
            .expect("tokenModifiers")
            .iter()
            .map(|v| v.as_str().expect("a string"))
            .collect();
        assert_eq!(mods, tokens::legend_modifiers());
    }

    #[test]
    fn semantic_tokens_full_paints_an_open_document() {
        let mut s = Server::new();
        s.handle_value(&req(
            0,
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": "file:///a.b", "text": "def add(a, b)\n  a + b\nend\n" } }),
        ));

        let Response::Reply(r) = s.handle_value(&req(
            1,
            "textDocument/semanticTokens/full",
            json!({ "textDocument": { "uri": "file:///a.b" } }),
        )) else {
            panic!("expected a reply");
        };

        let data: Vec<u32> = r["result"]["data"]
            .as_array()
            .expect("data")
            .iter()
            .map(|v| v.as_u64().expect("a u32") as u32)
            .collect();

        assert!(!data.is_empty());
        assert_eq!(data.len() % 5, 0, "five integers per token");

        // First token is `def` at 0:0, length 3, a keyword, no modifiers.
        assert_eq!(
            data[..5],
            [0, 0, 3, tokens::SemanticTokenType::Keyword.index(), 0]
        );
        // Second is `add` — same line, delta 4 — a function DECLARATION.
        assert_eq!(
            data[5..10],
            [
                0,
                4,
                3,
                tokens::SemanticTokenType::Function.index(),
                tokens::SemanticTokenModifier::Declaration.bit(),
            ]
        );

        // And it agrees with the analysis core, so the shim really is a shim.
        assert_eq!(
            data,
            tokens::encode(&tokens::semantic_tokens("def add(a, b)\n  a + b\nend\n"))
        );
    }

    #[test]
    fn semantic_tokens_for_an_unopened_document_is_null_not_empty() {
        // Empty `data` claims "this buffer has no colour" and gets cached.
        let Response::Reply(r) = Server::new().handle_value(&req(
            1,
            "textDocument/semanticTokens/full",
            json!({ "textDocument": { "uri": "file:///never-opened.b" } }),
        )) else {
            panic!("expected a reply");
        };
        assert_eq!(r["result"], Value::Null);
    }

    /// **Full sync only, and advertised as such.** Advertising incremental and
    /// then applying only the last change silently desynchronises the buffer.
    #[test]
    fn sync_is_advertised_as_full_because_that_is_what_is_implemented() {
        let Response::Reply(r) = handle(&req(1, "initialize", json!({}))) else {
            panic!()
        };
        assert_eq!(r["result"]["capabilities"]["textDocumentSync"], json!(1));
    }

    #[test]
    fn a_reply_carries_the_requests_id() {
        let Response::Reply(r) = handle(&req(42, "initialize", json!({}))) else {
            panic!()
        };
        assert_eq!(r["id"], json!(42));
        assert_eq!(r["jsonrpc"], json!("2.0"));
    }

    #[test]
    fn opening_a_document_pushes_diagnostics() {
        let mut s = Server::new();
        let n = diagnostics_of(&open(&mut s, "file:///a.b", "def add("));
        assert_eq!(n["method"], json!("textDocument/publishDiagnostics"));
        let diags = n["params"]["diagnostics"].as_array().expect("array");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0]["source"], json!("parse"));
        assert_eq!(diags[0]["severity"], json!(Severity::Error as i64));
    }

    /// A clean document pushes an EMPTY list, not nothing. Pushing nothing
    /// leaves the previous squiggles on screen after the author fixes the file.
    #[test]
    fn a_clean_document_pushes_an_empty_diagnostic_list() {
        let mut s = Server::new();
        let n = diagnostics_of(&open(&mut s, "file:///a.b", PROGRAM));
        assert_eq!(n["params"]["diagnostics"], json!([]));
    }

    /// Closing clears them, for the same reason.
    #[test]
    fn closing_a_document_clears_its_diagnostics() {
        let mut s = Server::new();
        open(&mut s, "file:///a.b", "def add(");
        let Response::Notify(n) = s.handle_value(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": { "textDocument": { "uri": "file:///a.b" } },
        })) else {
            panic!("expected a clearing push")
        };
        assert_eq!(n["params"]["diagnostics"], json!([]));
        assert!(s.document("file:///a.b").is_none(), "and forgets the text");
    }

    #[test]
    fn a_change_replaces_the_document_and_re_publishes() {
        let mut s = Server::new();
        open(&mut s, "file:///a.b", "def add(");
        let n = diagnostics_of(&s.handle_value(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {
                "textDocument": { "uri": "file:///a.b" },
                "contentChanges": [{ "text": PROGRAM }],
            },
        })));
        assert_eq!(
            n["params"]["diagnostics"],
            json!([]),
            "the fixed document must clear its errors"
        );
        assert_eq!(s.document("file:///a.b").as_deref(), Some(PROGRAM));
    }

    #[test]
    fn formatting_returns_a_whole_document_edit() {
        let mut s = Server::new();
        open(&mut s, "file:///a.b", "1   +   2");
        let Response::Reply(r) = s.handle_value(&req(
            7,
            "textDocument/formatting",
            json!({ "textDocument": { "uri": "file:///a.b" } }),
        )) else {
            panic!()
        };
        let edits = r["result"].as_array().expect("edits");
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0]["newText"].as_str().unwrap().trim(), "1 + 2");
    }

    /// **An unformattable document returns `null`, not an empty edit list.** An
    /// empty list means "already canonical", which is a different and false
    /// claim.
    #[test]
    fn formatting_an_unparseable_document_returns_null_not_an_empty_edit() {
        let mut s = Server::new();
        open(&mut s, "file:///a.b", "def add(");
        let Response::Reply(r) = s.handle_value(&req(
            8,
            "textDocument/formatting",
            json!({ "textDocument": { "uri": "file:///a.b" } }),
        )) else {
            panic!()
        };
        assert_eq!(r["result"], Value::Null);
    }

    #[test]
    fn hover_returns_the_signature() {
        let mut s = Server::new();
        open(&mut s, "file:///a.b", PROGRAM);
        let Response::Reply(r) = s.handle_value(&req(
            9,
            "textDocument/hover",
            json!({
                "textDocument": { "uri": "file:///a.b" },
                "position": { "line": 0, "character": 5 },
            }),
        )) else {
            panic!()
        };
        let value = r["result"]["contents"]["value"].as_str().expect("markdown");
        assert!(
            value.contains("def add(a: Int, b: Int) -> Int"),
            "got {value}"
        );
        assert!(value.starts_with("```blue"), "fenced as blue: {value}");
    }

    #[test]
    fn hover_on_a_document_the_server_does_not_have_is_null() {
        let mut s = Server::new();
        let Response::Reply(r) = s.handle_value(&req(
            10,
            "textDocument/hover",
            json!({
                "textDocument": { "uri": "file:///missing.b" },
                "position": { "line": 0, "character": 0 },
            }),
        )) else {
            panic!()
        };
        assert_eq!(r["result"], Value::Null);
    }

    /// **An unknown request is an error; an unknown notification is silence.**
    /// Replying to a notification is a protocol violation some clients treat as
    /// fatal.
    #[test]
    fn an_unknown_request_errors_and_an_unknown_notification_is_silent() {
        let Response::Reply(r) = handle(&req(11, "textDocument/typeDefinition", json!({}))) else {
            panic!("a request must get an error reply")
        };
        assert_eq!(r["error"]["code"], json!(-32601));

        assert_eq!(
            handle(&json!({ "jsonrpc": "2.0", "method": "$/setTrace", "params": {} })),
            Response::None,
            "a notification must get no reply at all"
        );
    }

    #[test]
    fn shutdown_is_acknowledged_and_recorded() {
        let mut s = Server::new();
        let Response::Reply(r) = s.handle_value(&req(12, "shutdown", json!({}))) else {
            panic!()
        };
        assert_eq!(r["result"], Value::Null);
        assert!(s.is_shutting_down());
    }

    // ---- the shift reading, where an author actually sees it -----------

    /// **Every hover carries the reading.** A custom request only helps a
    /// client that knows to ask; hover works in every editor today, which is
    /// what makes the shift always-visible rather than opt-in.
    #[test]
    fn hover_carries_the_shift_reading() {
        let mut s = Server::new();
        open(&mut s, "file:///a.b", PROGRAM);
        let Response::Reply(r) = s.handle_value(&req(
            20,
            "textDocument/hover",
            json!({
                "textDocument": { "uri": "file:///a.b" },
                "position": { "line": 0, "character": 5 },
            }),
        )) else {
            panic!()
        };
        let md = r["result"]["contents"]["value"].as_str().expect("markdown");
        assert!(md.contains("def add("), "the signature: {md}");
        assert!(md.contains("checked"), "and the rung: {md}");
        assert!(md.contains("nodes analysed"), "and its cost: {md}");
    }

    #[test]
    fn hover_names_the_defaults_a_definition_gets_and_what_the_next_waits_on() {
        let mut s = Server::new();
        open(
            &mut s,
            "file:///a.b",
            "def fib(n)\n  if n < 2\n    n\n  else\n    fib(n - 1) + fib(n - 2)\n  end\nend\n\ndef tick(n)\n  if n < 2\n    now_ms\n  else\n    tick(n - 1) + tick(n - 2)\n  end\nend\n",
        );
        let hover = |s: &mut Server, line: u32| {
            let Response::Reply(r) = s.handle_value(&req(
                23,
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": "file:///a.b" },
                    "position": { "line": line, "character": 5 },
                }),
            )) else {
                panic!()
            };
            r["result"]["contents"]["value"]
                .as_str()
                .expect("markdown")
                .to_string()
        };
        let md = hover(&mut s, 0);
        assert!(
            md.contains("- R2 waits on: it is opt-in: BLUE_MEMO=plan turns it on"),
            "{md}"
        );
        let md = hover(&mut s, 8);
        assert!(md.contains("- R2 waits on: "), "{md}");
    }

    #[test]
    fn hover_carries_the_host_reach_of_the_definition() {
        let mut s = Server::new();
        open(
            &mut s,
            "file:///a.b",
            "def slurp(p)\n  read_file(p)\nend\n\ndef stamp()\n  now_ms\nend\n\ndef add(a, b)\n  a + b\nend\n",
        );
        let hover = |s: &mut Server, line: u32| {
            let Response::Reply(r) = s.handle_value(&req(
                22,
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": "file:///a.b" },
                    "position": { "line": line, "character": 5 },
                }),
            )) else {
                panic!()
            };
            r["result"]["contents"]["value"]
                .as_str()
                .expect("markdown")
                .to_string()
        };
        let md = hover(&mut s, 0);
        assert!(md.contains("- reaches `filesystem`\n"), "{md}");
        let md = hover(&mut s, 4);
        assert!(md.contains("- reaches `clock`\n"), "{md}");
        let md = hover(&mut s, 8);
        assert!(md.contains("- pure: reaches no host capability\n"), "{md}");
    }

    #[test]
    fn hover_carries_the_seam_cost_of_each_crossing() {
        let mut s = Server::new();
        open(
            &mut s,
            "file:///c.b",
            "def nap()\n  sleep_ms(5)\n  getenv(\"HOME\", \"x\")\nend\n\ndef add(a, b)\n  a + b\nend\n",
        );
        let hover = |s: &mut Server, line: u32| {
            let Response::Reply(r) = s.handle_value(&req(
                23,
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": "file:///c.b" },
                    "position": { "line": line, "character": 5 },
                }),
            )) else {
                panic!()
            };
            r["result"]["contents"]["value"]
                .as_str()
                .expect("markdown")
                .to_string()
        };
        let md = hover(&mut s, 0);
        assert!(
            md.contains("- crosses `sleep_ms` (host clock): [registers(1)] → sized\n"),
            "{md}"
        );
        assert!(
            md.contains("- crosses `getenv` (host environment): [sized, sized] → sized\n"),
            "{md}"
        );
        let md = hover(&mut s, 5);
        assert!(!md.contains("crosses"), "{md}");
    }

    /// And it names what is HOLDING IT BACK, which is the actionable half.
    #[test]
    fn hover_names_what_is_holding_the_shift_back() {
        let mut s = Server::new();
        open(
            &mut s,
            "file:///a.b",
            "def typed(a: Int) -> Int\n  a\nend\ndef loose(x)\n  x\nend",
        );
        let Response::Reply(r) = s.handle_value(&req(
            21,
            "textDocument/hover",
            json!({
                "textDocument": { "uri": "file:///a.b" },
                "position": { "line": 0, "character": 5 },
            }),
        )) else {
            panic!()
        };
        let md = r["result"]["contents"]["value"].as_str().expect("markdown");
        assert!(md.contains("annotated"), "the mixed rung: {md}");
        assert!(md.contains("loose"), "must name the untyped decl: {md}");
    }

    /// **The reading is PUSHED on every edit**, so it tracks the author as they
    /// type rather than when they remember to ask.
    #[test]
    fn every_edit_pushes_a_shift_reading() {
        let mut s = Server::new();
        let opened = open(&mut s, "file:///a.b", PROGRAM);
        let Response::Messages(all) = &opened else {
            panic!("didOpen must push more than diagnostics: {opened:?}")
        };
        let shift = all
            .iter()
            .find(|m| m["method"] == json!("blue/shift"))
            .expect("a blue/shift push");
        assert_eq!(shift["params"]["rung"], json!("checked"));
        assert_eq!(shift["params"]["uri"], json!("file:///a.b"));
    }

    /// The custom request answers on demand, with every factor located.
    #[test]
    fn the_shift_request_returns_located_factors() {
        let mut s = Server::new();
        open(
            &mut s,
            "file:///a.b",
            "def typed(a: Int) -> Int\n  a\nend\ndef loose(x)\n  x\nend",
        );
        let Response::Reply(r) = s.handle_value(&req(
            22,
            "blue/shift",
            json!({ "textDocument": { "uri": "file:///a.b" } }),
        )) else {
            panic!()
        };
        let res = &r["result"];
        assert_eq!(res["rung"], json!("annotated"));
        assert_eq!(res["typedDeclarations"], json!(1));
        assert_eq!(res["totalDeclarations"], json!(2));
        let factors = res["factors"].as_array().expect("factors");
        assert!(!factors.is_empty());
        for f in factors {
            assert!(f["range"].is_object(), "every factor must be LOCATED: {f}");
            assert!(f["detail"].as_str().is_some_and(|d| !d.is_empty()));
        }
        assert!(
            factors
                .iter()
                .any(|f| f["shiftsForward"] == json!(false) && f["subject"] == json!("loose")),
            "must mark what holds it back: {factors:?}"
        );
    }

    /// Anti-vacuity: the pushed rung MOVES with the document. A constant would
    /// satisfy the assertions above.
    #[test]
    fn the_pushed_reading_moves_with_the_document() {
        let mut s = Server::new();
        let loose = open(&mut s, "file:///a.b", "def f(x)\n  x\nend");
        let tight = open(&mut s, "file:///b.b", PROGRAM);
        let rung = |r: &Response| match r {
            Response::Messages(all) => all
                .iter()
                .find(|m| m["method"] == json!("blue/shift"))
                .map(|m| m["params"]["rung"].clone())
                .expect("shift"),
            other => panic!("{other:?}"),
        };
        assert_eq!(rung(&loose), json!("dynamic"));
        assert_eq!(rung(&tight), json!("checked"));
    }

    // ---- framing --------------------------------------------------------

    fn framed(body: &str) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
        out.extend_from_slice(body.as_bytes());
        out
    }

    #[test]
    fn the_stdio_loop_frames_a_reply() {
        let mut input = framed(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
        input.extend_from_slice(&framed(r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#));
        let mut out = Vec::new();
        Server::new()
            .serve(std::io::BufReader::new(&input[..]), &mut out)
            .expect("serve");
        let text = String::from_utf8(out).expect("utf8");
        assert!(text.starts_with("Content-Length: "), "must frame: {text}");
        assert!(text.contains("\r\n\r\n"), "header/body separator: {text}");
        assert!(text.contains("blue-lsp"), "the initialize reply: {text}");
    }

    /// **A message with no `Content-Length` stops the loop rather than being
    /// guessed at.** Guessing a length desynchronises the stream for every
    /// message after it, which surfaces as the server appearing to hang.
    #[test]
    fn an_unframed_message_does_not_desynchronise_the_stream() {
        let input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n";
        let mut out = Vec::new();
        Server::new()
            .serve(std::io::BufReader::new(&input[..]), &mut out)
            .expect("serve must not error");
        assert!(
            out.is_empty(),
            "nothing should be replied to an unframed message"
        );
    }

    #[test]
    fn the_loop_ends_at_eof() {
        let mut out = Vec::new();
        Server::new()
            .serve(std::io::BufReader::new(&b""[..]), &mut out)
            .expect("clean EOF");
        assert!(out.is_empty());
    }

    struct Client {
        input: Option<std::io::PipeWriter>,
        inbox: mpsc::Receiver<Value>,
        seen: Vec<Value>,
        server: Option<std::thread::JoinHandle<std::io::Result<()>>>,
        next_id: i64,
        capabilities: Value,
    }

    impl Client {
        fn start(options: Value) -> Self {
            Self::start_with(options, Server::new)
        }

        fn start_with(options: Value, make: impl FnOnce() -> Server + Send + 'static) -> Self {
            let (server_in, input) = std::io::pipe().expect("a pipe to the server");
            let (from_server, server_out) = std::io::pipe().expect("a pipe from the server");
            let server = std::thread::spawn(move || {
                make().serve(std::io::BufReader::new(server_in), server_out)
            });
            let (sink, inbox) = mpsc::channel();
            std::thread::spawn(move || {
                let mut reader = std::io::BufReader::new(from_server);
                while let Ok(Some(m)) = read_message(&mut reader) {
                    if sink.send(m).is_err() {
                        break;
                    }
                }
            });
            let mut client = Self {
                input: Some(input),
                inbox,
                seen: Vec::new(),
                server: Some(server),
                next_id: 0,
                capabilities: Value::Null,
            };
            let init = client.request("initialize", json!({ "initializationOptions": options }));
            client.capabilities = init["result"]["capabilities"].clone();
            client.notify("initialized", json!({}));
            client
        }

        fn send(&mut self, v: &Value) {
            let input = self.input.as_mut().expect("the pipe is open");
            write_message(input, v).expect("write to the server");
        }

        fn notify(&mut self, method: &str, params: Value) {
            self.send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
        }

        fn request(&mut self, method: &str, params: Value) -> Value {
            self.next_id += 1;
            let id = self.next_id;
            self.send(&req(id, method, params));
            self.until(|m| m["id"] == json!(id) && m.get("method").is_none())
        }

        fn open(&mut self, uri: &str, text: &str) {
            self.notify(
                "textDocument/didOpen",
                json!({ "textDocument": { "uri": uri, "languageId": "blue", "version": 1, "text": text } }),
            );
        }

        fn inlay_hints(&mut self, uri: &str) -> Value {
            self.request(
                "textDocument/inlayHint",
                json!({
                    "textDocument": { "uri": uri },
                    "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 999, "character": 0 } },
                }),
            )
        }

        fn until(&mut self, wanted: impl Fn(&Value) -> bool) -> Value {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                let m = self
                    .inbox
                    .recv_timeout(left)
                    .unwrap_or_else(|_| panic!("nothing wanted arrived; saw {:#?}", self.seen));
                self.seen.push(m.clone());
                if wanted(&m) {
                    return m;
                }
            }
        }

        fn settle(&mut self, quiet: std::time::Duration) {
            while let Ok(m) = self.inbox.recv_timeout(quiet) {
                self.seen.push(m);
            }
        }

        fn live_diagnostics(&self, uri: &str) -> Vec<Value> {
            self.seen
                .iter()
                .filter(|m| {
                    m["method"] == json!("textDocument/publishDiagnostics")
                        && m["params"]["uri"] == json!(uri)
                })
                .flat_map(|m| {
                    m["params"]["diagnostics"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                })
                .filter(|d| d["source"] == json!("live"))
                .collect()
        }
    }

    impl Drop for Client {
        fn drop(&mut self) {
            drop(self.input.take());
            if let Some(server) = self.server.take() {
                let _ = server.join();
            }
        }
    }

    fn live_push(uri: &str) -> impl Fn(&Value) -> bool + '_ {
        move |m: &Value| {
            m["method"] == json!("textDocument/publishDiagnostics")
                && m["params"]["uri"] == json!(uri)
                && m["params"]["diagnostics"]
                    .as_array()
                    .is_some_and(|ds| ds.iter().any(|d| d["source"] == json!("live")))
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("blue-lsp-live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    const DOCTEST: &str =
        "@doc \"\"\"\ninc adds one.\n\n    inc(1) #=> 3\n\"\"\"\ndef inc(n)\n  n + 1\nend\n";

    const RUNAWAY: &str = "def spin(n)\n  spin(n + 1)\nend\n\nspin(0)\n";

    const SLOW_LOAD: &str = "def turn(n)\n  if n == 0\n    0\n  else\n    turn(n - 1)\n  end\nend\n\nturned = turn(300_000)\n\n@doc \"\"\"\ninc adds one.\n\n    inc(1) #=> 3\n\"\"\"\ndef inc(n)\n  n + 1\nend\n";

    fn host_write(target: &std::path::Path) -> String {
        format!("write_file(\"{}\", \"y\")\n", target.display())
    }

    #[test]
    fn live_eval_warns_on_a_mismatched_doctest() {
        let mut c = Client::start(json!({}));
        let uri = "file:///live/doctest.b";
        c.open(uri, DOCTEST);
        let push = c.until(live_push(uri));
        let live: Vec<&Value> = push["params"]["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .filter(|d| d["source"] == json!("live"))
            .collect();
        assert_eq!(live.len(), 1, "{live:#?}");
        assert_eq!(live[0]["message"], json!("doctest: got 2, expected 3"));
        assert_eq!(live[0]["severity"], json!(Severity::Warning as i64));
        assert_eq!(live[0]["range"]["start"]["line"], json!(3));
    }

    #[test]
    fn live_eval_hints_the_value_of_a_top_level_expression() {
        let mut c = Client::start(json!({}));
        assert_eq!(c.capabilities["inlayHintProvider"], json!(true));
        let uri = "file:///live/sum.b";
        c.open(uri, "1 + 2\n");
        let hints = c.inlay_hints(uri);
        assert_eq!(
            hints["result"],
            json!([{ "position": { "line": 0, "character": 5 }, "label": "=> 3", "paddingLeft": true }])
        );
    }

    #[test]
    fn live_hints_carry_the_memory_hints_beside_the_values() {
        let served = || {
            Server::new().with_memory_hints(Box::new(|_| {
                vec![live::Hint {
                    position: Position {
                        line: 0,
                        character: 0,
                    },
                    label: "last read of x".to_owned(),
                }]
            }))
        };
        let mut c = Client::start_with(json!({}), served);
        let uri = "file:///live/merged.b";
        c.open(uri, "1 + 2\n");
        let hints = c.inlay_hints(uri);
        let labels: Vec<&str> = hints["result"]
            .as_array()
            .expect("hints")
            .iter()
            .filter_map(|h| h["label"].as_str())
            .collect();
        assert!(labels.contains(&"=> 3"), "{hints:#?}");
        assert!(labels.contains(&"last read of x"), "{hints:#?}");
    }

    #[test]
    fn live_eval_refuses_the_host_and_writes_nothing() {
        let dir = scratch("host");
        let target = dir.join("x");
        let mut c = Client::start(json!({}));
        let uri = format!("file://{}", dir.join("write.b").display());
        c.open(&uri, &host_write(&target));
        c.inlay_hints(&uri);
        assert!(
            !target.exists(),
            "live evaluation wrote {}",
            target.display()
        );
        let live = c.live_diagnostics(&uri);
        assert_eq!(live.len(), 1, "{live:#?}");
        assert_eq!(
            live[0]["message"],
            json!("capability boundary: `write_file` reaches the host (filesystem); live evaluation grants none")
        );
        assert_eq!(live[0]["severity"], json!(Severity::Information as i64));
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn live_eval_stops_a_runaway_and_keeps_answering() {
        let mut c = Client::start_with(json!({}), || {
            let mut server = Server::new();
            server.live.limits.wall = std::time::Duration::from_secs(60);
            server
        });
        let uri = "file:///live/spin.b";
        c.open(uri, RUNAWAY);
        let push = c.until(live_push(uri));
        let live: Vec<&Value> = push["params"]["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .filter(|d| d["source"] == json!("live"))
            .collect();
        assert_eq!(live.len(), 1, "{live:#?}");
        assert_eq!(
            live[0]["message"],
            json!("live evaluation stopped after 200000 steps")
        );
        assert_eq!(live[0]["severity"], json!(Severity::Hint as i64));
        assert_eq!(live[0]["range"]["start"]["line"], json!(4));
        let shift = c.request("blue/shift", json!({ "textDocument": { "uri": uri } }));
        assert!(shift["result"]["rung"].is_string(), "{shift:#?}");
    }

    #[test]
    fn live_eval_does_not_count_the_load_against_the_wall() {
        let mut c = Client::start_with(json!({}), || {
            let mut server = Server::new();
            server.live.limits.wall = std::time::Duration::from_millis(100);
            server.live.limits.steps = 100_000_000;
            server
        });
        let uri = "file:///live/slow-load.b";
        c.open(uri, SLOW_LOAD);
        let push = c.until(live_push(uri));
        let live: Vec<&Value> = push["params"]["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .filter(|d| d["source"] == json!("live"))
            .collect();
        assert_eq!(live.len(), 1, "{live:#?}");
        let said = live[0]["message"].as_str().expect("a message");
        assert!(!said.contains("stopped"), "{said}");
    }

    #[test]
    fn live_eval_off_produces_none_of_it() {
        let dir = scratch("off");
        let target = dir.join("x");
        let mut c = Client::start(json!({ "liveEval": false }));
        assert!(
            c.capabilities.get("inlayHintProvider").is_none(),
            "{:#?}",
            c.capabilities
        );
        let docs = [
            (
                "file:///live/off-doctest.b".to_string(),
                DOCTEST.to_string(),
            ),
            ("file:///live/off-sum.b".to_string(), "1 + 2\n".to_string()),
            (
                format!("file://{}", dir.join("off-write.b").display()),
                host_write(&target),
            ),
            ("file:///live/off-spin.b".to_string(), RUNAWAY.to_string()),
        ];
        for (uri, text) in &docs {
            c.open(uri, text);
        }
        for (uri, _) in &docs {
            let hints = c.inlay_hints(uri);
            assert_eq!(hints["error"]["code"], json!(-32601), "{hints:#?}");
        }
        c.settle(std::time::Duration::from_millis(750));
        for (uri, _) in &docs {
            assert_eq!(c.live_diagnostics(uri), Vec::<Value>::new());
        }
        assert!(!target.exists());
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    const INC: &str = "def inc(x)\n  x + 1\nend\n\ninc(1)\n";

    fn lock_client(name: &str, live: bool) -> (Client, PathBuf) {
        let store = scratch(name);
        let c = Client::start(json!({
            "liveEval": live,
            "witnessStore": store.display().to_string(),
        }));
        (c, store)
    }

    fn lock_actions(c: &mut Client, uri: &str) -> Vec<Value> {
        let r = c.request(
            "textDocument/codeAction",
            json!({
                "textDocument": { "uri": uri },
                "range": { "start": { "line": 0, "character": 4 }, "end": { "line": 0, "character": 4 } },
                "context": { "diagnostics": [] },
            }),
        );
        r["result"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a["kind"] == json!(lock::KIND))
            .collect()
    }

    fn applied(text: &str, action: &Value, uri: &str) -> String {
        let edits = action["edit"]["changes"][uri]
            .as_array()
            .expect("one document's edits");
        assert_eq!(edits.len(), 1, "{edits:#?}");
        let index = LineIndex::new(text);
        let at = |p: &Value| {
            index.offset(Position {
                line: u32::try_from(p["line"].as_u64().expect("line")).expect("line"),
                character: u32::try_from(p["character"].as_u64().expect("character"))
                    .expect("character"),
            })
        };
        let (start, end) = (
            at(&edits[0]["range"]["start"]),
            at(&edits[0]["range"]["end"]),
        );
        let new_text = edits[0]["newText"].as_str().expect("newText");
        format!("{}{new_text}{}", &text[..start], &text[end..])
    }

    fn record_a_test_run(store: &std::path::Path, text: &str) {
        use blue_lang_runtime::pipeline::{check_entry, Checking};
        use blue_lang_runtime::uses::{Entry, NoLoader};
        let checked = check_entry(
            Entry { path: None, text },
            &NoLoader,
            None,
            Checking::WithTests,
        )
        .expect("the fixture checks");
        let witness = std::sync::Arc::new(blue_lang_mondou::witness::Witness::of_checked(
            &checked, None,
        ));
        let report = blue_lang_test::run_checked(&checked, None, Some(witness.clone()));
        assert_eq!((report.passed, report.failures.len()), (1, 0));
        Witnesses::open(store, Identity::of_this_build())
            .expect("a store")
            .record(&witness.witnessed())
            .expect("recorded");
    }

    /// Red run (2026-10-30): `live::witness` answering an empty table: no
    /// action, `left: 0, right: 1`.
    #[test]
    fn lock_types_a_definition_from_the_ints_it_was_called_with() {
        let (mut c, store) = lock_client("lock-ints", true);
        let uri = "file:///lock/inc.b";
        c.open(uri, INC);
        let locks = lock_actions(&mut c, uri);
        assert_eq!(locks.len(), 1, "{locks:#?}");
        assert_eq!(locks[0]["title"], json!("blueshift: lock invariants"));
        let typed = applied(INC, &locks[0], uri);
        assert_eq!(typed, "def inc(x: Int) -> Int\n  x + 1\nend\n\ninc(1)\n");
        assert_eq!(
            blue_lang_fmt::format_source_lossless(&typed).expect("formats"),
            typed
        );
        let analysis = crate::analysis::analyse(&typed);
        assert!(
            analysis.diagnostics.is_empty(),
            "{:#?}",
            analysis.diagnostics
        );
        assert_eq!(
            crate::shift::shift_of(&typed).declaration_rung("inc"),
            Some(crate::Rung::Checked)
        );
        drop(c);
        let _ = std::fs::remove_dir_all(&store);
    }

    /// Red run (2026-10-30): `witness::join` answering its left side for any
    /// two shapes: `show(x: Int) -> Int` offered for a parameter that saw a
    /// string.
    #[test]
    fn lock_offers_nothing_for_types_with_no_union() {
        let (mut c, store) = lock_client("lock-mixed", true);
        let one = "file:///lock/show-one.b";
        c.open(one, "def show(x)\n  x\nend\n\nshow(1)\n");
        assert_eq!(lock_actions(&mut c, one).len(), 1, "the control locks");
        let mixed = "file:///lock/show-mixed.b";
        c.open(mixed, "def show(x)\n  x\nend\n\nshow(1)\nshow(\"a\")\n");
        assert_eq!(lock_actions(&mut c, mixed), Vec::<Value>::new());
        drop(c);
        let _ = std::fs::remove_dir_all(&store);
    }

    /// Red run (2026-10-30): `witness::lock` writing `dyn` for a position no
    /// call reached: `inc(x: dyn) -> dyn` offered.
    #[test]
    fn lock_offers_nothing_without_observations() {
        let (mut c, store) = lock_client("lock-none", true);
        let uri = "file:///lock/uncalled.b";
        c.open(uri, "def inc(x)\n  x + 1\nend\n");
        assert_eq!(lock_actions(&mut c, uri), Vec::<Value>::new());
        drop(c);
        let _ = std::fs::remove_dir_all(&store);
    }

    /// The store holds what a `blue test` run showed, keyed by `def_hash`:
    /// it locks the definition that ran, and nothing once the definition
    /// changes.
    ///
    /// Red run (2026-10-30): every definition hashed by its key alone, so an
    /// edit keeps the hash: the stale lock offered, `left: [{…}], right: []`.
    #[test]
    fn lock_is_not_offered_from_stale_observations() {
        let before = "def inc(x)\n  x + 1\nend\n\ntest \"inc\"\n  assert inc(1) == 2\nend\n";
        let after = "def inc(x)\n  x + 2\nend\n\ntest \"inc\"\n  assert inc(1) == 3\nend\n";
        let (mut c, store) = lock_client("lock-stale", false);
        record_a_test_run(&store, before);
        let uri = "file:///lock/stale.b";
        c.open(uri, before);
        let locks = lock_actions(&mut c, uri);
        assert_eq!(locks.len(), 1, "a test run's evidence locks: {locks:#?}");
        assert!(applied(before, &locks[0], uri).starts_with("def inc(x: Int) -> Int\n"));
        c.notify(
            "textDocument/didChange",
            json!({ "textDocument": { "uri": uri, "version": 2 }, "contentChanges": [{ "text": after }] }),
        );
        assert_eq!(lock_actions(&mut c, uri), Vec::<Value>::new());
        drop(c);
        let _ = std::fs::remove_dir_all(&store);
    }

    /// The witness runs `test` blocks, which live evaluation never does, so
    /// it is held to the same pure frame; a code action waits for it.
    ///
    /// Red run (2026-10-30): the witness's guard without its hold: the test
    /// block wrote the file, and `touch(p: Str) -> Nil` was offered.
    #[test]
    fn the_witness_refuses_the_host_and_writes_nothing() {
        let (mut c, store) = lock_client("witness-host", true);
        let target = store.join("x");
        let uri = format!("file://{}", store.join("touch.b").display());
        c.open(
            &uri,
            &format!(
                "def touch(p)\n  write_file(p, \"y\")\nend\n\ntest \"touch\"\n  touch(\"{}\")\nend\n",
                target.display()
            ),
        );
        assert_eq!(lock_actions(&mut c, &uri), Vec::<Value>::new());
        assert!(!target.exists(), "the witness wrote {}", target.display());
        drop(c);
        let _ = std::fs::remove_dir_all(&store);
    }

    /// Red run (2026-10-30): the witness's guard with no step bound and no
    /// interrupt: the code action never answered, the client's 30 s deadline
    /// panicked.
    #[test]
    fn the_witness_stops_a_runaway_test_and_answers() {
        let (mut c, store) = lock_client("witness-spin", true);
        let uri = "file:///lock/spin.b";
        c.open(
            uri,
            "def spin(n)\n  spin(n + 1)\nend\n\ntest \"spin\"\n  spin(0)\nend\n",
        );
        assert_eq!(lock_actions(&mut c, uri), Vec::<Value>::new());
        drop(c);
        let _ = std::fs::remove_dir_all(&store);
    }
}
