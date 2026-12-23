//! `rustyswift lsp`: a Language Server Protocol server over stdin/stdout. The design is in
//! `docs/design/lsp.md`.
//!
//! The main thread reads messages and answers requests from in-memory state. Every message to
//! the client goes through [`Out`], so other threads can send notifications too.

mod check;
mod complete;
mod format;
pub mod json;
mod nav;
mod refs;
pub mod rpc;
mod semtok;
mod stdapi;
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
const REQUEST_FAILED: i64 = -32803;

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
    /// the workspace's folders, for `workspace/symbol`
    roots: Vec<std::path::PathBuf>,
    /// outlines of files on disk for `workspace/symbol`, by modification time
    outlines: HashMap<std::path::PathBuf, (std::time::SystemTime, Vec<WsSymbol>)>,
}

/// A declaration for `workspace/symbol`: name, kind, its name's range, the enclosing type.
#[derive(Clone)]
struct WsSymbol {
    name: String,
    kind: u32,
    range: Json,
    container: String,
}

/// Run the server until `exit` or end of input. Exit status 0 after `shutdown`, 1 otherwise.
pub fn run() -> ExitCode {
    let mut input = BufReader::new(io::stdin().lock());
    let mut server = Server { out: Out::new(io::stdout()), phase: Phase::Uninitialized, enc: Encoding::Utf16, docs: HashMap::new(), checker: None, facts: Arc::default(), roots: vec![], outlines: HashMap::new() };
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
            "textDocument/completion" | "textDocument/signatureHelp" | "textDocument/references" | "textDocument/prepareRename" | "textDocument/rename" => {
                let uri = params.at(&["textDocument", "uri"]).as_str();
                let pos = params.get("position");
                let (Some(uri), Some(line), Some(ch)) = (uri, pos.get("line").as_i64(), pos.get("character").as_i64()) else {
                    return self.out.error(id, INVALID_PARAMS, "missing textDocument.uri or position");
                };
                let (line, ch) = (line as u32, ch as u32);
                let r = match method {
                    "textDocument/completion" => self.completion(uri, line, ch),
                    "textDocument/signatureHelp" => self.signature_help(uri, line, ch),
                    "textDocument/references" => {
                        let decl = params.at(&["context", "includeDeclaration"]).as_bool().unwrap_or(true);
                        self.references(uri, line, ch, decl)
                    }
                    "textDocument/prepareRename" => self.prepare_rename(uri, line, ch),
                    _ => {
                        let new_name = params.get("newName").as_str().unwrap_or("");
                        if !refs::valid_name(new_name) {
                            return self.out.error(id, INVALID_PARAMS, &format!("`{new_name}` is not a valid name"));
                        }
                        match self.prepare_rename(uri, line, ch) {
                            Some(_) => self.rename(uri, line, ch, new_name),
                            None => return self.out.error(id, REQUEST_FAILED, "this name cannot be renamed: it is not declared in this package"),
                        }
                    }
                };
                self.out.respond(id, r.unwrap_or(Json::Null));
            }
            "textDocument/formatting" => {
                let Some(uri) = params.at(&["textDocument", "uri"]).as_str() else {
                    return self.out.error(id, INVALID_PARAMS, "missing textDocument.uri");
                };
                let opts = params.get("options");
                let tab = opts.get("tabSize").as_i64().unwrap_or(4).clamp(1, 16) as usize;
                let unit = if opts.get("insertSpaces").as_bool().unwrap_or(true) { " ".repeat(tab) } else { "\t".to_string() };
                let r = self.text_of(uri).map(|text| {
                    let ix = text::LineIndex::new(&text);
                    Json::Arr(format::format(&text, &unit).into_iter().map(|(lo, hi, t)| Json::obj([("range", ix.range(lo, hi, self.enc)), ("newText", Json::str(t))])).collect())
                });
                self.out.respond(id, r.unwrap_or(Json::Null));
            }
            "textDocument/semanticTokens/full" => {
                let Some(uri) = params.at(&["textDocument", "uri"]).as_str() else {
                    return self.out.error(id, INVALID_PARAMS, "missing textDocument.uri");
                };
                let r = match (self.text_of(uri), text::uri_to_path(uri)) {
                    (Some(text), Some(path)) => {
                        let path = path.canonicalize().unwrap_or(path);
                        Some(semtok::tokens(&text, &self.module(&path), self.enc))
                    }
                    _ => None,
                };
                self.out.respond(id, r.unwrap_or(Json::Null));
            }
            "workspace/symbol" => {
                let query = params.get("query").as_str().unwrap_or("").to_string();
                let r = self.workspace_symbols(&query);
                self.out.respond(id, r);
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
        let folders = params.get("workspaceFolders").as_arr().iter().filter_map(|f| f.get("uri").as_str()).filter_map(text::uri_to_path).collect::<Vec<_>>();
        self.roots = if !folders.is_empty() {
            folders
        } else if let Some(root) = params.get("rootUri").as_str().and_then(text::uri_to_path) {
            vec![root]
        } else {
            std::env::current_dir().into_iter().collect()
        };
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
            ("completionProvider", Json::obj([("triggerCharacters", Json::Arr(vec![Json::str(".")]))])),
            ("signatureHelpProvider", Json::obj([("triggerCharacters", Json::Arr(vec![Json::str("("), Json::str(",")]))])),
            ("referencesProvider", Json::Bool(true)),
            ("renameProvider", Json::obj([("prepareProvider", Json::Bool(true))])),
            ("workspaceSymbolProvider", Json::Bool(true)),
            ("documentFormattingProvider", Json::Bool(true)),
            ("semanticTokensProvider", Json::obj([("legend", semtok::legend()), ("full", Json::Bool(true))])),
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

    fn completion(&self, uri: &str, line: u32, ch: u32) -> Option<Json> {
        let (path, text, off) = self.position(uri, line, ch)?;
        let module = self.module(&path);
        let db = self.facts.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = complete::Ctx::new(&path, &text, off, &module, db.get(&path));
        Some(complete::complete(&ctx))
    }

    fn signature_help(&self, uri: &str, line: u32, ch: u32) -> Option<Json> {
        let (path, text, off) = self.position(uri, line, ch)?;
        let module = self.module(&path);
        let db = self.facts.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = complete::Ctx::new(&path, &text, off, &module, db.get(&path));
        complete::signature_help(&ctx)
    }

    /// The declaration named at a position, and the name's range: (definition, lo, hi, name).
    fn rename_target(&self, uri: &str, line: u32, ch: u32) -> Option<(nav::Loc, std::path::PathBuf, String, usize, usize, String)> {
        let (path, text, off) = self.position(uri, line, ch)?;
        let (lo, hi, name) = nav::ident_at(&text, off)?;
        if rustyswift_syntax::token::Keyword::from_text(name).is_some() {
            return None;
        }
        let name = name.to_string();
        let db = self.facts.lock().unwrap_or_else(|e| e.into_inner());
        let package: Vec<nav::Parsed> = refs::search_files(&path).into_iter().filter_map(|f| Some(nav::Parsed::new(f.clone(), self.text_of_path(&f)?))).collect();
        let def = refs::target(self, &db, &path, &text, lo, hi, &name, &package)?;
        Some((def, path, text, lo, hi, name))
    }

    fn references(&self, uri: &str, line: u32, ch: u32, include_decl: bool) -> Option<Json> {
        let (def, path, _, _, _, name) = self.rename_target(uri, line, ch)?;
        let db = self.facts.lock().unwrap_or_else(|e| e.into_inner());
        let locs = refs::references(self, &db, &def, &name, &path, include_decl);
        drop(db);
        Some(Json::Arr(locs.iter().filter_map(|l| Some(nav::location(l, &self.text_of_path(&l.0)?, self.enc))).collect()))
    }

    fn prepare_rename(&self, uri: &str, line: u32, ch: u32) -> Option<Json> {
        let (def, path, text, lo, hi, _) = self.rename_target(uri, line, ch)?;
        // only what this package declares
        let files = refs::search_files(&path);
        if !files.contains(&def.0) && def.0 != path {
            return None;
        }
        Some(text::LineIndex::new(&text).range(lo, hi, self.enc))
    }

    fn rename(&self, uri: &str, line: u32, ch: u32, new_name: &str) -> Option<Json> {
        let (def, path, _, _, _, name) = self.rename_target(uri, line, ch)?;
        let db = self.facts.lock().unwrap_or_else(|e| e.into_inner());
        let locs = refs::references(self, &db, &def, &name, &path, true);
        drop(db);
        let mut changes: Vec<(String, Json)> = vec![];
        for l in &locs {
            let Some(t) = self.text_of_path(&l.0) else { continue };
            let edit = Json::obj([("range", text::LineIndex::new(&t).range(l.1 as usize, l.2 as usize, self.enc)), ("newText", Json::str(new_name))]);
            let u = text::path_to_uri(&l.0);
            match changes.iter_mut().find(|(k, _)| *k == u) {
                Some((_, Json::Arr(v))) => v.push(edit),
                _ => changes.push((u, Json::Arr(vec![edit]))),
            }
        }
        Some(Json::obj([("changes", Json::Obj(changes))]))
    }

    /// `workspace/symbol`: the declarations of the `.swift` files under the workspace's folders
    /// whose names contain the query's characters in order.
    fn workspace_symbols(&mut self, query: &str) -> Json {
        let mut files = vec![];
        for root in self.roots.clone() {
            let mut stack = vec![root];
            while let Some(d) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                    if name.starts_with('.') || name == "node_modules" || name == "target" {
                        continue;
                    }
                    if p.is_dir() {
                        stack.push(p);
                    } else if name.ends_with(".swift") && files.len() < 5000 {
                        files.push(p.canonicalize().unwrap_or(p));
                    }
                }
            }
        }
        files.sort();
        let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
        let matches = |name: &str| {
            let mut it = name.chars().flat_map(char::to_lowercase);
            q.iter().all(|c| it.any(|x| x == *c))
        };
        let mut out = vec![];
        for f in files {
            let uri = text::path_to_uri(&f);
            let syms = if let Some(d) = self.docs.get(&uri) {
                ws_symbols(&d.text, self.enc)
            } else {
                let Some(mtime) = std::fs::metadata(&f).and_then(|m| m.modified()).ok() else { continue };
                match self.outlines.get(&f) {
                    Some((t, v)) if *t == mtime => v.clone(),
                    _ => {
                        let v = std::fs::read_to_string(&f).map(|t| ws_symbols(&t, self.enc)).unwrap_or_default();
                        self.outlines.insert(f.clone(), (mtime, v.clone()));
                        v
                    }
                }
            };
            for s in syms.into_iter().filter(|s| matches(&s.name)) {
                let mut fields = vec![
                    ("name", Json::str(s.name)),
                    ("kind", Json::from(s.kind)),
                    ("location", Json::obj([("uri", Json::str(uri.clone())), ("range", s.range)])),
                ];
                if !s.container.is_empty() {
                    fields.push(("containerName", Json::str(s.container)));
                }
                out.push(Json::obj(fields));
                if out.len() >= 1000 {
                    return Json::Arr(out);
                }
            }
        }
        Json::Arr(out)
    }

    /// The text of `uri`: the editor's, if open, else the file on disk.
    fn text_of(&self, uri: &str) -> Option<String> {
        if let Some(d) = self.docs.get(uri) {
            return Some(d.text.clone());
        }
        std::fs::read_to_string(text::uri_to_path(uri)?).ok()
    }
}

impl refs::Source for Server {
    fn text(&self, path: &std::path::Path) -> Option<String> {
        self.text_of_path(path)
    }
}

/// A file's declarations for `workspace/symbol`, flattened, with their enclosing type.
fn ws_symbols(src: &str, enc: text::Encoding) -> Vec<WsSymbol> {
    let ix = text::LineIndex::new(src);
    let mut out = vec![];
    fn walk(syms: &[symbols::Symbol], container: &str, ix: &text::LineIndex, enc: text::Encoding, out: &mut Vec<WsSymbol>) {
        for s in syms {
            let name = s.name.strip_prefix("extension ").unwrap_or(&s.name);
            if !s.name.starts_with("extension ") {
                out.push(WsSymbol { name: s.name.clone(), kind: s.kind, range: ix.range(s.name_span.lo as usize, s.name_span.hi as usize, enc), container: container.to_string() });
            }
            walk(&s.children, name, ix, enc, out);
        }
    }
    walk(&symbols::outline(src), "", &ix, enc, &mut out);
    out
}
