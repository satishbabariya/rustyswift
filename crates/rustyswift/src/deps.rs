//! `--deps <Cargo.toml>`: build Rust crates with Cargo and hand them to `rustyswiftc`.
//!
//! rustyswift has no package manager of its own yet. In the meantime a program uses Rust crates
//! through an ordinary Cargo package that lists them as `[dependencies]`:
//!
//! 1. `cargo metadata` names the package's direct dependencies (their crate names, after renames).
//! 2. `cargo build --message-format=json`, run with the toolchain rustyswiftc was built with (crates
//!    must come from the same rustc), builds them and reports every artifact.
//! 3. Each direct dependency becomes `--extern name=<file>` (both the `.rlib` and, where Cargo
//!    splits it out, the `.rmeta`), and every artifact directory becomes `-L dependency=<dir>`,
//!    so rustc finds transitive dependencies and proc-macro crates such as `serde_derive`.
//!
//! The CLI deliberately has no dependencies, so this file carries a minimal JSON reader.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The `rustyswiftc` flags for the dependencies of the Cargo package at `manifest`
/// (a `Cargo.toml`, or a directory holding one).
pub fn flags(manifest: &Path, toolchain: &str, release: bool) -> Result<Vec<OsString>, String> {
    let manifest = if manifest.is_dir() { manifest.join("Cargo.toml") } else { manifest.to_path_buf() };
    if !manifest.is_file() {
        return Err(format!("--deps: no Cargo.toml at {}", manifest.display()));
    }

    // 1. direct dependencies: package id → crate name
    let out = cargo(toolchain)
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(&manifest)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(format!("`cargo metadata` failed for {}", manifest.display()));
    }
    let meta = Json::parse(&String::from_utf8_lossy(&out.stdout)).ok_or("cannot read `cargo metadata` output")?;
    let resolve = meta.get("resolve").ok_or("`cargo metadata` has no dependency graph")?;
    let root = resolve.get("root").and_then(Json::str).ok_or("--deps: the manifest must be a package, not a virtual workspace")?;
    let mut direct: HashMap<&str, &str> = HashMap::new();
    for node in resolve.get("nodes").and_then(Json::array).unwrap_or(&[]) {
        if node.get("id").and_then(Json::str) == Some(root) {
            for d in node.get("deps").and_then(Json::array).unwrap_or(&[]) {
                if let (Some(name), Some(pkg)) = (d.get("name").and_then(Json::str), d.get("pkg").and_then(Json::str)) {
                    direct.insert(pkg, name);
                }
            }
        }
    }

    // 2. build
    let mut cmd = cargo(toolchain);
    cmd.args(["build", "--message-format=json-render-diagnostics", "--manifest-path"]).arg(&manifest);
    if release {
        cmd.arg("--release");
    }
    let out = run_filtered(&mut cmd)?;
    if !out.status.success() {
        return Err(format!("building the Rust dependencies in {} failed", manifest.display()));
    }

    // 3. flags
    let mut dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut externs: Vec<(String, String)> = vec![];
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some(msg) = Json::parse(line) else { continue };
        if msg.get("reason").and_then(Json::str) != Some("compiler-artifact") {
            continue;
        }
        let kinds: Vec<&str> =
            msg.get("target").and_then(|t| t.get("kind")).and_then(Json::array).unwrap_or(&[]).iter().filter_map(Json::str).collect();
        if !kinds.iter().any(|k| matches!(*k, "lib" | "rlib" | "proc-macro")) {
            continue; // build scripts, binaries
        }
        let name = msg.get("package_id").and_then(Json::str).and_then(|id| direct.get(id).copied());
        for f in msg.get("filenames").and_then(Json::array).unwrap_or(&[]).iter().filter_map(Json::str) {
            let path = Path::new(f);
            if let Some(dir) = path.parent() {
                dirs.insert(dir.to_path_buf());
            }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if let Some(name) = name
                && matches!(ext, "rlib" | "rmeta" | "so" | "dylib" | "dll")
            {
                externs.push((name.to_string(), f.to_string()));
            }
        }
    }
    let mut flags: Vec<OsString> = vec![];
    for d in dirs {
        let mut a = OsString::from("dependency=");
        a.push(d);
        flags.push("-L".into());
        flags.push(a);
    }
    for (name, file) in externs {
        flags.push("--extern".into());
        flags.push(format!("{name}={file}").into());
    }
    Ok(flags)
}

/// Run a cargo build, showing only its progress lines (`Compiling serde …`) as they come; its
/// warnings (such as "unused dependency", which every `cargo new --lib` package gets) are shown
/// only if the build fails, together with everything else it printed.
fn run_filtered(cmd: &mut Command) -> Result<std::process::Output, String> {
    use std::io::{BufRead, Write};
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("cannot run cargo: {e}"))?;
    let stderr = child.stderr.take().expect("piped stderr");
    let reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        for line in std::io::BufReader::new(stderr).lines().map_while(Result::ok) {
            let word = line.trim_start().split(' ').next().unwrap_or("");
            if matches!(word, "Compiling" | "Downloading" | "Downloaded" | "Updating" | "Locking" | "Adding") {
                eprintln!("{line}");
            }
            all.push(line);
        }
        all
    });
    let mut out = child.wait_with_output().map_err(|e| format!("cannot run cargo: {e}"))?;
    let lines = reader.join().unwrap_or_default();
    if !out.status.success() {
        let mut err = std::io::stderr().lock();
        for l in &lines {
            writeln!(err, "{l}").ok();
        }
    }
    out.stderr = lines.join("\n").into_bytes();
    Ok(out)
}

/// `cargo` from the toolchain rustyswiftc was built with.
fn cargo(toolchain: &str) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.env("RUSTUP_TOOLCHAIN", toolchain).stdin(Stdio::null());
    cmd
}

/// Just enough JSON for Cargo's output.
#[derive(Debug)]
pub enum Json {
    Null,
    Bool,
    Num,
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(s: &str) -> Option<Json> {
        let mut p = JsonParser { b: s.as_bytes(), i: 0 };
        let v = p.value()?;
        p.ws();
        (p.i == p.b.len()).then_some(v)
    }
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(kv) => kv.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(a) => Some(a),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl JsonParser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn value(&mut self) -> Option<Json> {
        self.ws();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut kv = vec![];
                if self.eat(b'}') {
                    return Some(Json::Object(kv));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    kv.push((k, self.value()?));
                    if self.eat(b',') {
                        continue;
                    }
                    return self.eat(b'}').then_some(Json::Object(kv));
                }
            }
            b'[' => {
                self.i += 1;
                let mut a = vec![];
                if self.eat(b']') {
                    return Some(Json::Array(a));
                }
                loop {
                    a.push(self.value()?);
                    if self.eat(b',') {
                        continue;
                    }
                    return self.eat(b']').then_some(Json::Array(a));
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.word("true", Json::Bool),
            b'f' => self.word("false", Json::Bool),
            b'n' => self.word("null", Json::Null),
            _ => {
                let start = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                (self.i > start).then_some(Json::Num)
            }
        }
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        if self.b[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Some(v)
        } else {
            None
        }
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'u' => {
                            let hex = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
                            self.i += 4;
                            let mut cp = u32::from_str_radix(hex, 16).ok()?;
                            // a surrogate pair
                            if (0xD800..0xDC00).contains(&cp) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                let lo = u32::from_str_radix(std::str::from_utf8(self.b.get(self.i + 2..self.i + 6)?).ok()?, 16).ok()?;
                                self.i += 6;
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                            }
                            let ch = char::from_u32(cp).unwrap_or('\u{FFFD}');
                            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        other => out.push(other), // `\"`, `\\`, `\/`
                    }
                }
                _ => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Json;

    #[test]
    fn parses_cargo_messages() {
        let j = Json::parse(r#"{"reason":"compiler-artifact","package_id":"registry+https://x#serde@1.0.0","target":{"kind":["lib"],"name":"serde"},"filenames":["/a\\b/libserde.rlib","/cé.rmeta"],"fresh":true,"n":-1.5e3,"x":null}"#).unwrap();
        assert_eq!(j.get("reason").and_then(Json::str), Some("compiler-artifact"));
        let files: Vec<&str> = j.get("filenames").and_then(Json::array).unwrap().iter().filter_map(Json::str).collect();
        assert_eq!(files, ["/a\\b/libserde.rlib", "/c\u{e9}.rmeta"]);
        assert_eq!(j.get("target").and_then(|t| t.get("name")).and_then(Json::str), Some("serde"));
        assert!(Json::parse("{\"a\":}").is_none());
        assert!(Json::parse("[1, 2] x").is_none());
    }
}
