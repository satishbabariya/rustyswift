//! `rustyswift lsp`: a Language Server Protocol server over stdin/stdout. The design is in
//! `docs/design/lsp.md`.
//!
//! The main thread reads messages and answers requests from in-memory state. Every message to
//! the client goes through [`Out`], so other threads can send notifications too.

mod check;
pub mod json;
mod nav;
pub mod rpc;
mod symbols;
pub mod text;

use std::collections::HashMap;
use std::io::{self, BufReader, Write};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use json::Json;
use text::Encoding;

/// JSON-RPC error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const SERVER_NOT_INITIALIZED: i64 = -32002;

/// The writing half of the connection, shared by every thread that sends.
#[derive(Clone)]
pub struct Out(Arc<Mutex<Box<dyn Write + Send>>>);

impl Out {
    pub fn new(w: impl Write + Send + 'static) -> Out {
        Out(Arc::new(Mutex::new(Box::new(w))))
    }
    fn send(&self, msg: Json) {
        let body = msg.dump();
        log(&format!("<- {body}"));
        let mut w = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // a closed stdout means the client went away; the read loop will see end of input
        let _ = rpc::write_message(&mut *w, &body);
    }
    pub fn notify(&self, method: &str, params: Json) {
        self.send(Json::obj([("jsonrpc", Json::str("2.0")), ("method", Json::str(method)), ("params", params)]));
    }
    fn respond(&self, id: Json, result: Json) {
        self.send(Json::obj([("jsonrpc", Json::str("2.0")), ("id", id), ("result", result)]));
    }
    fn error(&self, id: Json, code: i64, message: &str) {
        let err = Json::obj([("code", Json::from(code)), ("message", Json::str(message))]);
        self.send(Json::obj([("jsonrpc", Json::str("2.0")), ("id", id), ("error", err)]));
    }
}

/// `RUSTYSWIFT_LSP_LOG=1` logs every message to stderr.
fn log(msg: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("RUSTYSWIFT_LSP_LOG").is_some_and(|v| !v.is_empty() && v != "0")) {
        eprintln!("rustyswift lsp: {msg}");
    }
}

/// An open document: the editor's text, which may differ from the file on disk.
struct Doc {
    text: String,
}

#[derive(PartialEq)]
enum Phase {
    Uninitialized,
    Running,
    ShutDown,
}

struct Server {
    out: Out,
    phase: Phase,
    enc: Encoding,
    docs: HashMap<String, Doc>,
    /// diagnostics: started by `initialize`, which fixes the position encoding
    checker: Option<check::Checker>,
    /// what the last checks found, for definition and hover
    facts: Arc<Mutex<nav::FactsDb>>,
}

/// Run the server until `exit` or end of input. Exit status 0 after `shutdown`, 1 otherwise.
pub fn run() -> ExitCode {
    let mut input = BufReader::new(io::stdin().lock());
    let mut server = Server { out: Out::new(io::stdout()), phase: Phase::Uninitialized, enc: Encoding::Utf16, docs: HashMap::new(), checker: None, facts: Arc::default() };
    loop {
        let body = match rpc::read_message(&mut input) {
            Ok(Some(b)) => b,
            Ok(None) => break,
            Err(e) => {
                eprintln!("rustyswift lsp: {e}");
                break;
            }
        };
        log(&format!("-> {body}"));
        let msg = match Json::parse(&body) {
            Ok(m) => m,
            Err(e) => {
                server.out.error(Json::Null, PARSE_ERROR, &format!("invalid JSON: {e}"));
                continue;
            }
        };
        if msg.get("method").as_str() == Some("exit") {
            return if server.phase == Phase::ShutDown { ExitCode::SUCCESS } else { ExitCode::from(1) };
        }
        server.handle(&msg);
    }
    if server.phase == Phase::ShutDown { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

impl Server {
    fn handle(&mut self, msg: &Json) {
        let Some(method) = msg.get("method").as_str() else {
            return; // a response to a request we never sent
        };
        let id = msg.get("id").clone();
        let params = msg.get("params");
        let is_request = !id.is_null();
        match self.phase {
            Phase::Uninitialized if method != "initialize" => {
                if is_request {
                    self.out.error(id, SERVER_NOT_INITIALIZED, "the server is not initialized");
                }
                return;
            }
            Phase::ShutDown => {
                if is_request {
                    self.out.error(id, INVALID_REQUEST, "the server is shut down");
                }
                return;
            }
            _ => {}
        }
        match method {
            "initialize" if self.phase == Phase::Uninitialized => {
                let result = self.initialize(params);
                self.phase = Phase::Running;
                self.checker = Some(check::Checker::start(self.out.clone(), self.enc, self.facts.clone()));
                self.out.respond(id, result);
            }
            "initialize" => self.out.error(id, INVALID_REQUEST, "the server is already initialized"),
            "shutdown" => {
                self.phase = Phase::ShutDown;
                self.out.respond(id, Json::Null);
            }
            "textDocument/didOpen" => {
                let doc = params.get("textDocument");
                if let (Some(uri), Some(text)) = (doc.get("uri").as_str(), doc.get("text").as_str()) {
                    self.docs.insert(uri.to_string(), Doc { text: text.to_string() });
                    self.check(uri);
                }
            }
            "textDocument/didChange" => {
                let uri = params.at(&["textDocument", "uri"]).as_str();
                // full sync: the last change holds the whole text
                let text = params.get("contentChanges").as_arr().last().and_then(|c| c.get("text").as_str());
                if let (Some(uri), Some(text)) = (uri, text) {
                    self.docs.insert(uri.to_string(), Doc { text: text.to_string() });
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params.at(&["textDocument", "uri"]).as_str() {
                    self.docs.remove(uri);
                }
            }
            "textDocument/didSave" => {
                if let Some(uri) = params.at(&["textDocument", "uri"]).as_str() {
                    self.check(uri);
                }
            }
            "textDocument/documentSymbol" => {
                let Some(uri) = params.at(&["textDocument", "uri"]).as_str() else {
                    return self.out.error(id, INVALID_PARAMS, "missing textDocument.uri");
                };
                match self.text_of(uri) {
                    Some(text) => {
                        let syms = symbols::document_symbols(&text, self.enc);
                        self.out.respond(id, syms);
                    }
                    None => self.out.respond(id, Json::Null),
                }
            }
            "textDocument/definition" | "textDocument/hover" => {
                let uri = params.at(&["textDocument", "uri"]).as_str();
                let pos = params.get("position");
                let (Some(uri), Some(line), Some(ch)) = (uri, pos.get("line").as_i64(), pos.get("character").as_i64()) else {
                    return self.out.error(id, INVALID_PARAMS, "missing textDocument.uri or position");
                };
                let r = if method == "textDocument/definition" { self.definition(uri, line as u32, ch as u32) } else { self.hover(uri, line as u32, ch as u32) };
                self.out.respond(id, r.unwrap_or(Json::Null));
            }
            _ if is_request => self.out.error(id, METHOD_NOT_FOUND, &format!("unsupported method `{method}`")),
            // unknown notifications (`initialized`, `$/cancelRequest`, `$/setTrace`, …) are ignored
            _ => {}
        }
    }

    fn initialize(&mut self, params: &Json) -> Json {
        let offered = params.at(&["capabilities", "general", "positionEncodings"]).as_arr();
        self.enc = if offered.iter().any(|e| e.as_str() == Some("utf-8")) { Encoding::Utf8 } else { Encoding::Utf16 };
        let enc = match self.enc {
            Encoding::Utf8 => "utf-8",
            Encoding::Utf16 => "utf-16",
        };
        let sync = Json::obj([
            ("openClose", Json::Bool(true)),
            ("change", Json::from(1i64)), // full
            ("save", Json::obj([("includeText", Json::Bool(false))])),
        ]);
        let caps = Json::obj([
            ("positionEncoding", Json::str(enc)),
            ("textDocumentSync", sync),
            ("documentSymbolProvider", Json::Bool(true)),
            ("definitionProvider", Json::Bool(true)),
            ("hoverProvider", Json::Bool(true)),
        ]);
        let info = Json::obj([("name", Json::str("rustyswift")), ("version", Json::str(crate::VERSION))]);
        Json::obj([("capabilities", caps), ("serverInfo", info)])
    }

    /// Check the module of `uri` (a `.swift` file on disk) in the background.
    fn check(&self, uri: &str) {
        if let (Some(path), Some(c)) = (text::uri_to_path(uri), &self.checker)
            && path.extension().is_some_and(|e| e == "swift")
            && path.is_file()
        {
            c.request(&path);
        }
    }

    /// The text of a file: the editor's, if open, else the file on disk.
    fn text_of_path(&self, p: &std::path::Path) -> Option<String> {
        self.text_of(&text::path_to_uri(p)).or_else(|| std::fs::read_to_string(p).ok())
    }

    /// The facts of `path` when they were computed from `text`: (uses, types).
    fn facts_for<R>(&self, path: &std::path::Path, text: &str, f: impl FnOnce(&nav::FileFacts) -> R) -> Option<R> {
        let db = self.facts.lock().unwrap_or_else(|e| e.into_inner());
        db.get(path).filter(|ff| ff.text == text).map(f)
    }

    /// The parsed files of `path`'s module (for the fallback).
    fn module(&self, path: &std::path::Path) -> Vec<nav::Parsed> {
        check::module_files(&check::target_of(path)).into_iter().filter_map(|f| Some(nav::Parsed::new(f.clone(), self.text_of_path(&f)?))).collect()
    }

    fn position(&self, uri: &str, line: u32, ch: u32) -> Option<(std::path::PathBuf, String, usize)> {
        let path = text::uri_to_path(uri)?;
        let path = path.canonicalize().unwrap_or(path);
        let text = self.text_of(uri)?;
        let off = text::LineIndex::new(&text).offset(line, ch, self.enc);
        Some((path, text, off))
    }

    fn definition(&self, uri: &str, line: u32, ch: u32) -> Option<Json> {
        let (path, text, off) = self.position(uri, line, ch)?;
        let fact = self.facts_for(&path, &text, |ff| ff.uses.iter().find(|u| u.0 as usize <= off && off <= u.1 as usize).map(|u| u.2.clone())).flatten();
        if let Some(def) = fact {
            let def_text = self.text_of_path(&def.0)?;
            let def = match nav::ident_at(&text, off) {
                Some((_, _, name)) => nav::narrow(&def, &def_text, name),
                None => def,
            };
            return Some(nav::location(&def, &def_text, self.enc));
        }
        let (_, _, found) = nav::resolve(&path, &text, off, &self.module(&path))?;
        match found {
            nav::Found::Local(l, _) => Some(nav::location(&l, &text, self.enc)),
            nav::Found::Symbols(v) => {
                let locs: Vec<Json> = v.iter().filter_map(|(l, _)| Some(nav::location(l, &self.text_of_path(&l.0)?, self.enc))).collect();
                Some(if locs.len() == 1 { locs.into_iter().next().unwrap() } else { Json::Arr(locs) })
            }
        }
    }

    fn hover(&self, uri: &str, line: u32, ch: u32) -> Option<Json> {
        let (path, text, off) = self.position(uri, line, ch)?;
        let (lo, hi, name) = nav::ident_at(&text, off)?;
        // compiler facts: the definition (or this identifier itself, at a declaration) and type
        let facts = self.facts_for(&path, &text, |ff| {
            let def = ff.uses.iter().find(|u| u.0 as usize <= off && off <= u.1 as usize).map(|u| u.2.clone());
            let ty = ff.types.iter().find(|t| t.0 as usize <= off && off <= t.1 as usize).map(|t| t.2.clone());
            (def, ty)
        });
        if let Some((def, ty)) = facts
            && (def.is_some() || ty.is_some())
        {
            let def = def.unwrap_or_else(|| (path.clone(), lo as u32, hi as u32));
            let decl = self.text_of_path(&def.0).and_then(|t| nav::decl_at(&nav::narrow(&def, &t, name), &t));
            let value = match (decl, ty) {
                (Some((d, false)), Some(t)) => format!("{d}: {t}"),
                (Some((d, _)), _) => d,
                (None, Some(t)) => format!("{name}: {t}"),
                (None, None) => return None,
            };
            return Some(nav::hover_json(&text, lo, hi, &value, self.enc));
        }
        let (lo, hi, found) = nav::resolve(&path, &text, off, &self.module(&path))?;
        let decl = match found {
            nav::Found::Local(_, d) => d,
            nav::Found::Symbols(v) => v.into_iter().map(|(_, d)| d).collect::<Vec<_>>().join("\n"),
        };
        Some(nav::hover_json(&text, lo, hi, &decl, self.enc))
    }

    /// The text of `uri`: the editor's, if open, else the file on disk.
    fn text_of(&self, uri: &str) -> Option<String> {
        if let Some(d) = self.docs.get(uri) {
            return Some(d.text.clone());
        }
        std::fs::read_to_string(text::uri_to_path(uri)?).ok()
    }
}
