//! Scripted LSP sessions (`tests/lsp/<name>/session.lsp`), played against `rustyswift lsp` over its
//! stdin and stdout. The format is described in `tests/lsp/README.md`.
//!
//! Sessions marked `# needs-compiler` run only when `RUSTYSWIFTC` names a built `rustyswiftc`
//! (`tests/lsp/run.sh` sets it); `cargo test` alone skips them.

#[allow(dead_code)]
#[path = "../src/lsp/json.rs"]
mod json;
#[allow(dead_code)]
#[path = "../src/lsp/rpc.rs"]
mod rpc;

use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use json::Json;

const WAIT: Duration = Duration::from_secs(30);

fn sessions_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/lsp")
}

fn file_uri(p: &Path) -> String {
    let p = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let mut out = String::from("file://");
    for b in p.to_string_lossy().replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `$ROOT` → the session directory's URI; `$TEXT(f)` → the contents of `f`, escaped for a JSON
/// string; `$PATH` → the session directory's path, escaped likewise.
fn expand(line: &str, dir: &Path) -> String {
    let escape = |s: &str| {
        let j = Json::Str(s.to_string()).dump();
        j[1..j.len() - 1].to_string()
    };
    let mut s = line.replace("$ROOT", &file_uri(dir));
    s = s.replace("$PATH", &escape(&dir.canonicalize().unwrap().to_string_lossy()));
    while let Some(i) = s.find("$TEXT(") {
        let end = i + s[i..].find(')').expect("unclosed $TEXT(");
        let name = &s[i + 6..end];
        let text = std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("$TEXT({name}): {e}"));
        s = format!("{}{}{}", &s[..i], escape(&text), &s[end + 1..]);
    }
    s
}

fn is_notification(method: &str) -> bool {
    matches!(method, "initialized" | "exit") || method.starts_with("textDocument/did") || method.starts_with("$/") || method.starts_with("workspace/didChange")
}

/// Every field of `want` is in `got` and matches; arrays match element by element and have the
/// same length.
/// With `some` (`<~`), an array matches when its expected elements match some of its elements,
/// in order.
fn matches_in(want: &Json, got: &Json, some: bool) -> bool {
    match (want, got) {
        (Json::Obj(w), Json::Obj(_)) => w.iter().all(|(k, v)| {
            let g = got.get(k);
            if v.is_null() { matches!(got, Json::Obj(m) if m.iter().any(|(gk, gv)| gk == k && gv.is_null())) } else { matches_in(v, g, some) }
        }),
        (Json::Arr(w), Json::Arr(g)) if some => {
            let mut it = g.iter();
            w.iter().all(|a| it.any(|b| matches_in(a, b, some)))
        }
        (Json::Arr(w), Json::Arr(g)) => w.len() == g.len() && w.iter().zip(g).all(|(a, b)| matches_in(a, b, some)),
        _ => want == got,
    }
}

struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<Json>,
    next_id: i64,
    seen: Vec<String>,
}

impl Session {
    fn start(dir: &Path, env: &[(String, String)]) -> Session {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rustyswift"));
        cmd.env("RUSTYSWIFT_CACHE_DIR", dir.join(".cache"));
        for (k, v) in env {
            // a relative path is relative to the session directory
            let v = if v.starts_with("./") { dir.join(v).to_string_lossy().into_owned() } else { v.clone() };
            let v = v.replace("$RUSTYSWIFTC", &std::env::var("RUSTYSWIFTC").unwrap_or_default());
            cmd.env(k, v);
        }
        let mut child = cmd
            .arg("lsp")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("cannot start rustyswift lsp");
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut r = BufReader::new(stdout);
            while let Ok(Some(body)) = rpc::read_message(&mut r) {
                let v = Json::parse(&body).unwrap_or_else(|e| panic!("the server sent invalid JSON ({e}): {body}"));
                if tx.send(v).is_err() {
                    break;
                }
            }
        });
        let stdin = child.stdin.take();
        Session { child, stdin, rx, next_id: 1, seen: vec![] }
    }

    fn send(&mut self, mut msg: Json) {
        let Json::Obj(fields) = &mut msg else { panic!("`->` needs an object") };
        let method = fields.iter().find(|(k, _)| k == "method").and_then(|(_, v)| v.as_str()).map(str::to_string);
        if !fields.iter().any(|(k, _)| k == "id") && method.as_deref().is_some_and(|m| !is_notification(m)) {
            fields.insert(0, ("id".into(), Json::from(self.next_id)));
            self.next_id += 1;
        }
        fields.insert(0, ("jsonrpc".into(), Json::str("2.0")));
        let w = self.stdin.as_mut().expect("stdin already closed");
        rpc::write_message(w, &msg.dump()).expect("cannot write to the server");
    }

    /// Wait for a message matching `want`. Notifications that don't match are skipped; a
    /// response that doesn't match fails.
    fn expect(&mut self, want: &Json, some: bool) -> Result<(), String> {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let got = match self.rx.recv_timeout(left) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => return Err(format!("timed out waiting for {}", want.dump())),
                Err(RecvTimeoutError::Disconnected) => return Err(format!("the server closed its output; wanted {}", want.dump())),
            };
            self.seen.push(got.dump());
            if matches_in(want, &got, some) {
                return Ok(());
            }
            if got.get("method").is_null() {
                return Err(format!("wanted {}\n     got {}", want.dump(), got.dump()));
            }
        }
    }

    fn expect_exit(&mut self, code: i32) -> Result<(), String> {
        drop(self.stdin.take());
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(st) = self.child.try_wait().map_err(|e| e.to_string())? {
                return if st.code() == Some(code) { Ok(()) } else { Err(format!("exit status {st}, wanted {code}")) };
            }
            if Instant::now() > deadline {
                return Err("the server did not exit".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Copy the session directory to a scratch directory, so a session can change its files.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
            #[cfg(unix)]
            {
                // keep the executable bit of scripts
                let perm = std::fs::metadata(&p).unwrap().permissions();
                std::fs::set_permissions(to.join(e.file_name()), perm).unwrap();
            }
        }
    }
}

fn play(src: &Path, script: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("rustyswift-lsp-{}-{}", src.file_name().unwrap().to_string_lossy(), std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(src, &dir);
    let r = play_in(&dir, script);
    if r.is_ok() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    r
}

fn play_in(dir: &Path, script: &str) -> Result<(), String> {
    let env: Vec<(String, String)> = script
        .lines()
        .filter_map(|l| l.trim().strip_prefix("# env "))
        .filter_map(|kv| kv.split_once('=').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
        .collect();
    let mut s = Session::start(dir, &env);
    for (n, raw) in script.lines().enumerate() {
        let line = raw.trim();
        let at = |e: String| format!("line {}: {e}", n + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("->") {
            let msg = Json::parse(&expand(rest, dir)).map_err(|e| at(format!("bad JSON: {e}")))?;
            s.send(msg);
        } else if let Some((rest, some)) = line.strip_prefix("<-").map(|r| (r, false)).or_else(|| line.strip_prefix("<~").map(|r| (r, true))) {
            let want = Json::parse(&expand(rest, dir)).map_err(|e| at(format!("bad JSON: {e}")))?;
            s.expect(&want, some).map_err(|e| at(format!("{e}\n     (received so far: {})", s.seen.join("\n       "))))?;
        } else if let Some(rest) = line.strip_prefix("copy ") {
            let (from, to) = rest.trim().split_once(' ').ok_or_else(|| at("`copy <from> <to>`".into()))?;
            std::fs::copy(dir.join(from), dir.join(to.trim())).map_err(|e| at(format!("copy: {e}")))?;
        } else if let Some(rest) = line.strip_prefix("sleep ") {
            std::thread::sleep(Duration::from_millis(rest.trim().parse().map_err(|_| at("`sleep <ms>`".into()))?));
        } else if let Some(rest) = line.strip_prefix("empty ") {
            // the directory has no entries (or does not exist)
            let d = dir.join(rest.trim());
            let left: Vec<String> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
            if !left.is_empty() {
                return Err(at(format!("{} is not empty: {left:?}", d.display())));
            }
        } else if let Some(rest) = line.strip_prefix("exit ") {
            s.expect_exit(rest.trim().parse().map_err(|_| at("bad exit status".into()))?).map_err(at)?;
        } else {
            return Err(at(format!("unknown line `{line}`")));
        }
    }
    Ok(())
}

#[test]
fn lsp_sessions() {
    let compiler = std::env::var_os("RUSTYSWIFTC").is_some();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(sessions_dir()).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("session.lsp").is_file()).collect();
    dirs.sort();
    assert!(!dirs.is_empty(), "no sessions in tests/lsp");
    let only = std::env::var("LSP_SESSION").ok();
    let mut failed = vec![];
    for dir in dirs {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        if only.as_ref().is_some_and(|o| !name.contains(o.as_str())) {
            continue;
        }
        let script = std::fs::read_to_string(dir.join("session.lsp")).unwrap();
        if script.lines().any(|l| l.trim() == "# needs-compiler") && !compiler {
            eprintln!("skip {name} (needs RUSTYSWIFTC; run tests/lsp/run.sh)");
            continue;
        }
        match play(&dir, &script) {
            Ok(()) => eprintln!("ok   {name}"),
            Err(e) => {
                eprintln!("FAIL {name}: {e}");
                failed.push(name);
            }
        }
    }
    let _ = std::io::stderr().flush();
    assert!(failed.is_empty(), "failed sessions: {failed:?}");
}
