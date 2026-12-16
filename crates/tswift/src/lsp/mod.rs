//! `tswift lsp`: a Language Server Protocol server over stdin/stdout. The design is in
//! `docs/design/lsp.md`.
//!
//! The main thread reads messages and answers requests from in-memory state. Every message to
//! the client goes through [`Out`], so other threads can send notifications too.

mod check;
pub mod json;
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

/// `TSWIFT_LSP_LOG=1` logs every message to stderr.
fn log(msg: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("TSWIFT_LSP_LOG").is_some_and(|v| !v.is_empty() && v != "0")) {
        eprintln!("tswift lsp: {msg}");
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
}

/// Run the server until `exit` or end of input. Exit status 0 after `shutdown`, 1 otherwise.
pub fn run() -> ExitCode {
    let mut input = BufReader::new(io::stdin().lock());
    let mut server = Server { out: Out::new(io::stdout()), phase: Phase::Uninitialized, enc: Encoding::Utf16, docs: HashMap::new(), checker: None };
    loop {
        let body = match rpc::read_message(&mut input) {
            Ok(Some(b)) => b,
            Ok(None) => break,
            Err(e) => {
                eprintln!("tswift lsp: {e}");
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
                self.checker = Some(check::Checker::start(self.out.clone(), self.enc));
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
        let caps = Json::obj([("positionEncoding", Json::str(enc)), ("textDocumentSync", sync), ("documentSymbolProvider", Json::Bool(true))]);
        let info = Json::obj([("name", Json::str("tswift")), ("version", Json::str(crate::VERSION))]);
        Json::obj([("capabilities", caps), ("serverInfo", info)])
    }

    /// Check the module of `uri` (a `.tswift` file on disk) in the background.
    fn check(&self, uri: &str) {
        if let (Some(path), Some(c)) = (text::uri_to_path(uri), &self.checker)
            && path.extension().is_some_and(|e| e == "tswift")
            && path.is_file()
        {
            c.request(&path);
        }
    }

    /// The text of `uri`: the editor's, if open, else the file on disk.
    fn text_of(&self, uri: &str) -> Option<String> {
        if let Some(d) = self.docs.get(uri) {
            return Some(d.text.clone());
        }
        std::fs::read_to_string(text::uri_to_path(uri)?).ok()
    }
}
