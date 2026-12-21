//! Diagnostics on open and save: a check-only `rustyswiftc` run (`--emit=metadata
//! --error-format=json`) on a worker thread, mapped to `textDocument/publishDiagnostics`
//! (`docs/design/lsp.md`, section 2).
//!
//! One check runs at a time. A save of a module whose check is running kills that check; a
//! queued check of the same module is replaced. Every check writes into its own directory under
//! `<cache>/lsp/`, removed when the check ends however it ends.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::Out;
use super::json::Json;
use super::nav::{FactsDb, parse_facts};
use super::text::{Encoding, LineIndex, path_to_uri};
use crate::package;

/// A check that runs longer than this is stopped and reported.
const TIMEOUT: Duration = Duration::from_secs(60);

/// What one check compiles.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// identifies the module: a package's `src/`, or a single file
    pub key: PathBuf,
    /// the `.swift` files or directory given to rustyswiftc
    pub inputs: Vec<PathBuf>,
    /// the package whose dependencies must be built first, and whether this is its test
    /// program (which also sees a library package itself)
    pub package: Option<(PathBuf, bool)>,
}

/// The module `file` belongs to, as `rustyswift build` and `rustyswift test` see it.
pub fn target_of(file: &Path) -> Target {
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let single = |package| Target { key: file.clone(), inputs: vec![file.clone()], package };
    let mut dir = file.parent().map(Path::to_path_buf);
    while let Some(d) = dir {
        if d.join(package::MANIFEST).is_file() {
            // the package's module, or one of its `[targets]`
            let srcs: Vec<PathBuf> = match package::Manifest::load(&d) {
                Ok(m) => std::iter::once(m.src.clone())
                    .chain(m.deps.iter().filter_map(|(_, s)| match s {
                        package::Source::Target(t) => Some(t.src.clone()),
                        _ => None,
                    }))
                    .collect(),
                Err(_) => vec![d.join("src")],
            };
            for src in srcs {
                let src = src.canonicalize().unwrap_or(src);
                if file.starts_with(&src) {
                    return Target { key: src.clone(), inputs: vec![src], package: Some((d, false)) };
                }
            }
            if file.starts_with(d.join("tests")) {
                return single(Some((d, true)));
            }
            return single(None);
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    single(None)
}

#[derive(Default)]
struct Queue {
    /// waiting checks, oldest first: (target, the file whose save asked for it)
    waiting: Vec<Target>,
    /// the running check's module and its cancel flag
    running: Option<(PathBuf, Arc<AtomicBool>)>,
    stop: bool,
}

/// The diagnostics side of the server: a queue and the worker thread that drains it.
pub struct Checker {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Checker {
    pub fn start(out: Out, enc: Encoding, facts: Arc<Mutex<FactsDb>>) -> Checker {
        let queue: Arc<(Mutex<Queue>, Condvar)> = Arc::default();
        let q = queue.clone();
        let worker = std::thread::spawn(move || Worker::new(out, enc, facts).run(&q));
        Checker { queue, worker: Some(worker) }
    }

    /// Check the module of `file` (after an open or a save).
    pub fn request(&self, file: &Path) {
        let t = target_of(file);
        let (lock, cv) = &*self.queue;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((key, cancel)) = &q.running
            && *key == t.key
        {
            cancel.store(true, Ordering::SeqCst);
        }
        q.waiting.retain(|w| w.key != t.key);
        q.waiting.push(t);
        cv.notify_one();
    }

    /// Stop the running check (and its compiler) and the worker.
    pub fn stop(&mut self) {
        {
            let (lock, cv) = &*self.queue;
            let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
            q.stop = true;
            q.waiting.clear();
            if let Some((_, cancel)) = &q.running {
                cancel.store(true, Ordering::SeqCst);
            }
            cv.notify_one();
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

impl Drop for Checker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How a check ended.
enum Outcome {
    /// the diagnostics, by file, and the facts for navigation (no facts when the module had
    /// errors: rustc stops before the analysis is complete)
    Done(HashMap<PathBuf, Vec<Json>>, Option<FactsDb>),
    Cancelled,
}

struct Worker {
    out: Out,
    enc: Encoding,
    facts: Arc<Mutex<FactsDb>>,
    /// the files each module's last publish covered, to clear the ones that become clean
    published: HashMap<PathBuf, HashSet<PathBuf>>,
    /// `rustyswiftc` with its environment, found on the first check
    compiler: Option<Result<(crate::Install, Command), String>>,
    scratch: PathBuf,
    next: AtomicU64,
}

impl Worker {
    fn new(out: Out, enc: Encoding, facts: Arc<Mutex<FactsDb>>) -> Worker {
        let scratch = crate::cache_dir().join("lsp");
        remove_abandoned(&scratch);
        Worker { out, enc, facts, published: HashMap::new(), compiler: None, scratch, next: AtomicU64::new(0) }
    }

    fn run(&mut self, queue: &(Mutex<Queue>, Condvar)) {
        let (lock, cv) = queue;
        loop {
            let (target, cancel) = {
                let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if q.stop {
                        return;
                    }
                    if !q.waiting.is_empty() {
                        break;
                    }
                    q = cv.wait(q).unwrap_or_else(|e| e.into_inner());
                }
                let t = q.waiting.remove(0);
                let cancel = Arc::new(AtomicBool::new(false));
                q.running = Some((t.key.clone(), cancel.clone()));
                (t, cancel)
            };
            let outcome = self.check(&target, &cancel);
            lock.lock().unwrap_or_else(|e| e.into_inner()).running = None;
            if let Outcome::Done(diags, facts) = outcome {
                if let Some(f) = facts {
                    let mut db = self.facts.lock().unwrap_or_else(|e| e.into_inner());
                    db.extend(f);
                }
                self.publish(&target, diags);
            }
        }
    }

    fn log(&self, msg: &str) {
        self.out.notify("window/logMessage", Json::obj([("type", Json::from(3i64)), ("message", Json::str(msg))]));
    }

    fn compiler(&mut self) -> Result<Command, String> {
        let c = self.compiler.get_or_insert_with(|| {
            let inst = crate::locate()?;
            let cmd = crate::rustyswiftc(&inst)?;
            Ok((inst, cmd))
        });
        let (_, template) = c.as_ref().map_err(Clone::clone)?;
        let mut cmd = Command::new(template.get_program());
        for (k, v) in template.get_envs() {
            match v {
                Some(v) => cmd.env(k, v),
                None => cmd.env_remove(k),
            };
        }
        Ok(cmd)
    }

    /// The rustyswiftc flags of `t`, building the package's dependencies first if they are stale.
    fn package_flags(&mut self, t: &Target) -> Result<Vec<OsString>, String> {
        let Some((dir, is_test)) = &t.package else { return Ok(vec![]) };
        self.compiler()?;
        let Some(Ok((inst, _))) = &self.compiler else { unreachable!() };
        let m = package::Manifest::load(dir)?;
        let toolchain = inst.toolchain.clone();
        let mut steps = package::plan(&m, false, &mut |c: &Path| crate::deps::flags(c, &toolchain, false))?;
        // a file of one of the package's `[targets]` is checked as that module
        if !*is_test
            && let Some(i) = steps.iter().position(|s| s.manifest.src.canonicalize().is_ok_and(|p| p == t.key))
        {
            // only that module's prerequisites, in plan order (an unrelated target that does
            // not build does not stop it)
            let mut need = vec![false; i + 1];
            need[i] = true;
            for k in (0..=i).rev() {
                if need[k] {
                    for &d in &steps[k].deps {
                        need[d] = true;
                    }
                }
            }
            let mut k = 0;
            steps.truncate(i + 1);
            steps.retain(|_| {
                k += 1;
                need[k - 1]
            });
        }
        let root = steps.pop().ok_or("empty build plan")?;
        // a test program also sees the package itself, if it is a library: build it too
        if *is_test && m.kind == package::Kind::Lib {
            steps.push(root);
            let root = steps.last().unwrap();
            self.build_steps(&steps)?;
            let mut flags = vec![];
            let mut w = root.flags.iter();
            while let Some(f) = w.next() {
                if f == "--crate-name" || f == "--crate-type" {
                    w.next();
                    continue;
                }
                flags.push(f.clone());
            }
            flags.push("--extern".into());
            flags.push(format!("{}={}", m.name, root.out.display()).into());
            return Ok(flags);
        }
        self.build_steps(&steps)?;
        let mut flags = root.flags;
        if *is_test {
            // a test program of a program package: not a library, whatever the package is
            let mut out = vec![];
            let mut w = flags.iter();
            while let Some(f) = w.next() {
                if f == "--crate-name" || f == "--crate-type" {
                    w.next();
                    continue;
                }
                out.push(f.clone());
            }
            flags = out;
        }
        Ok(flags)
    }

    /// Build (with codegen) the dependency packages that are stale.
    fn build_steps(&mut self, steps: &[package::Step]) -> Result<(), String> {
        let Some(Ok((inst, _))) = &self.compiler else { return Err("no compiler".into()) };
        let inst = inst.clone();
        // (as a command-line build does: not interleaved with another build of these outputs)
        let _locks = crate::lock_outputs(steps.iter().map(|s| s.out.as_path()))?;
        for s in steps {
            let mut inputs = s.inputs.clone();
            inputs.push(inst.rustyswiftc.clone());
            // as the command line decides: a dependency can move to an older checkout (`git.rs`)
            let stamp = crate::fingerprint(&inputs, &s.flags);
            let stamp_file = crate::fingerprint_file(&s.out);
            if crate::is_fresh(&s.out, &inputs) && std::fs::read_to_string(&stamp_file).is_ok_and(|x| x == stamp) {
                continue;
            }
            let _ = std::fs::remove_file(&stamp_file);
            self.log(&format!("Compiling {} ({})", s.manifest.name, s.manifest.location().display()));
            if !crate::compile(&inst, std::slice::from_ref(&s.manifest.src), &s.out, false, &s.flags)? {
                return Err(format!("the package `{}` does not build; run `rustyswift build` in {}", s.manifest.name, s.manifest.dir.display()));
            }
            let _ = std::fs::write(&stamp_file, stamp);
        }
        Ok(())
    }

    fn check(&mut self, t: &Target, cancel: &AtomicBool) -> Outcome {
        let started = Instant::now();
        let first = t.inputs[0].clone();
        let report = |msg: String| {
            let mut m = HashMap::new();
            m.insert(if first.is_dir() { first.join("main.swift") } else { first.clone() }, vec![failure(&msg)]);
            Outcome::Done(m, None)
        };
        let flags = match self.package_flags(t) {
            Ok(f) => f,
            Err(e) => return report(e),
        };
        let mut cmd = match self.compiler() {
            Ok(c) => c,
            Err(e) => return report(e),
        };
        let n = self.next.fetch_add(1, Ordering::SeqCst);
        let dir = self.scratch.join(format!("{}-{n}", std::process::id()));
        let _guard = RemoveOnDrop(dir.clone());
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return report(format!("cannot create {}: {e}", dir.display()));
        }
        // the module's files as checked, for byte offset → position
        let files = module_files(t);
        // the texts as checked: facts are valid only while a document still has this text
        let checked: HashMap<PathBuf, String> = files.iter().filter_map(|f| Some((f.clone(), std::fs::read_to_string(f).ok()?))).collect();
        let facts_file = dir.join("facts.jsonl");
        cmd.args(&t.inputs).arg("--emit=metadata").arg("--error-format=json").arg("--out-dir").arg(&dir).arg("--ide-facts").arg(&facts_file).args(&flags);
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return report(format!("cannot run the compiler: {e}")),
        };
        let mut stderr = child.stderr.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = stderr.read_to_string(&mut s);
            s
        });
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) => {}
                Err(_) => break None,
            }
            if cancel.load(Ordering::SeqCst) || started.elapsed() > TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                if cancel.load(Ordering::SeqCst) {
                    return Outcome::Cancelled;
                }
                return report(format!("the compiler did not finish within {} s", TIMEOUT.as_secs()));
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let text = reader.join().unwrap_or_default();
        super::log(&format!("check of {} took {} ms", t.key.display(), started.elapsed().as_millis()));
        let mut by_file: HashMap<PathBuf, Vec<Json>> = files.into_iter().map(|f| (f, vec![])).collect();
        let mut texts: HashMap<PathBuf, Option<String>> = HashMap::new();
        let mut other = vec![];
        let mut errors = 0;
        for line in text.lines() {
            let Ok(d) = Json::parse(line) else {
                if !line.trim().is_empty() {
                    other.push(line.to_string());
                }
                continue;
            };
            if d.get("$message_type").as_str().is_some_and(|t| t != "diagnostic") {
                continue;
            }
            if d.get("level").as_str() == Some("error") {
                errors += 1;
            }
            if let Some((file, diag)) = self.convert(&d, &mut texts) {
                by_file.entry(file).or_default().push(diag);
            } else if d.get("level").as_str() == Some("error") {
                let msg = d.get("message").as_str().unwrap_or("");
                if !msg.starts_with("aborting due to") {
                    other.push(format!("error: {msg}"));
                } else {
                    errors -= 1;
                }
            }
        }
        let failed = !status.is_some_and(|s| s.success());
        if failed && errors == 0 || !other.is_empty() && failed {
            let detail: Vec<&str> = other.iter().map(String::as_str).take(20).collect();
            let msg = if detail.is_empty() { "the compiler failed".to_string() } else { format!("the compiler failed:\n{}", detail.join("\n")) };
            let key = by_file.keys().min().cloned().unwrap_or(first);
            by_file.entry(key).or_default().insert(0, failure(&msg));
        }
        // no facts file (errors): the previous facts stay. They belong to the text that was
        // checked then, so definition and hover use them only where a file still has that text;
        // completion maps them through the edits since (`nav::map_span`)
        let facts = std::fs::read_to_string(&facts_file).ok().map(|f| parse_facts(&f, &checked));
        Outcome::Done(by_file, facts)
    }

    /// One rustc JSON diagnostic as an LSP `Diagnostic`, with the file of its primary span.
    fn convert(&self, d: &Json, texts: &mut HashMap<PathBuf, Option<String>>) -> Option<(PathBuf, Json)> {
        let spans = d.get("spans").as_arr();
        let primary = spans.iter().find(|s| s.get("is_primary").as_bool() == Some(true)).or(spans.first())?;
        let (file, range) = self.location(primary, texts)?;
        let mut message = d.get("message").as_str().unwrap_or("").to_string();
        if let Some(label) = primary.get("label").as_str().filter(|l| !l.is_empty()) {
            message.push('\n');
            message.push_str(label);
        }
        let mut related = vec![];
        for s in spans {
            if std::ptr::eq(s, primary) {
                continue;
            }
            if let (Some(label), Some((f, r))) = (s.get("label").as_str(), self.location(s, texts)) {
                related.push(Json::obj([("location", Json::obj([("uri", Json::str(path_to_uri(&f))), ("range", r)])), ("message", Json::str(label))]));
            }
        }
        for c in d.get("children").as_arr() {
            let level = c.get("level").as_str().unwrap_or("note");
            let msg = c.get("message").as_str().unwrap_or("");
            let located = c.get("spans").as_arr().iter().find_map(|s| {
                let (f, r) = self.location(s, texts)?;
                let text = match s.get("suggested_replacement").as_str() {
                    Some(rep) => format!("{level}: {msg}: `{rep}`"),
                    None => format!("{level}: {msg}"),
                };
                Some(Json::obj([("location", Json::obj([("uri", Json::str(path_to_uri(&f))), ("range", r)])), ("message", Json::str(text))]))
            });
            match located {
                Some(r) => related.push(r),
                None => {
                    message.push_str(&format!("\n{level}: {msg}"));
                }
            }
        }
        let severity = match d.get("level").as_str() {
            Some("error") | Some("error: internal compiler error") => 1,
            Some("warning") => 2,
            Some("help") => 4,
            _ => 3,
        };
        let mut fields = vec![("range", range), ("severity", Json::from(severity as i64)), ("source", Json::str("rustyswift")), ("message", Json::str(message))];
        if let Some(code) = d.at(&["code", "code"]).as_str() {
            fields.push(("code", Json::str(code)));
        }
        if !related.is_empty() {
            fields.push(("relatedInformation", Json::Arr(related)));
        }
        Some((file, Json::obj(fields)))
    }

    /// The file and LSP range of a JSON span, if it is in a `.swift` file that exists.
    fn location(&self, s: &Json, texts: &mut HashMap<PathBuf, Option<String>>) -> Option<(PathBuf, Json)> {
        let name = s.get("file_name").as_str()?;
        let path = Path::new(name);
        if path.extension().is_none_or(|e| e != "swift") {
            return None;
        }
        let path = path.canonicalize().ok()?;
        let text = texts.entry(path.clone()).or_insert_with(|| std::fs::read_to_string(&path).ok()).as_deref()?;
        let lo = s.get("byte_start").as_i64()? as usize;
        let hi = s.get("byte_end").as_i64()? as usize;
        Some((path, LineIndex::new(text).range(lo, hi, self.enc)))
    }

    fn publish(&mut self, t: &Target, mut by_file: HashMap<PathBuf, Vec<Json>>) {
        let before = self.published.remove(&t.key).unwrap_or_default();
        for f in &before {
            by_file.entry(f.clone()).or_default();
        }
        let mut files: Vec<_> = by_file.into_iter().collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut now = HashSet::new();
        for (f, diags) in files {
            if !diags.is_empty() {
                now.insert(f.clone());
            }
            self.out.notify("textDocument/publishDiagnostics", Json::obj([("uri", Json::str(path_to_uri(&f))), ("diagnostics", Json::Arr(diags))]));
        }
        self.published.insert(t.key.clone(), now);
    }
}

/// A diagnostic at the start of a file, for a check that could not run or crashed.
fn failure(msg: &str) -> Json {
    let zero = Json::obj([("line", Json::from(0i64)), ("character", Json::from(0i64))]);
    Json::obj([
        ("range", Json::obj([("start", zero.clone()), ("end", zero)])),
        ("severity", Json::from(1i64)),
        ("source", Json::str("rustyswift")),
        ("message", Json::str(msg)),
    ])
}

/// The `.swift` files of a target, canonical.
pub fn module_files(t: &Target) -> Vec<PathBuf> {
    let mut out = vec![];
    for i in &t.inputs {
        if i.is_dir() {
            let mut found = vec![];
            if crate::collect_sources(i, &mut found).is_ok() {
                out.extend(found.into_iter().map(|f| f.canonicalize().unwrap_or(f)));
            }
        } else {
            out.push(i.clone());
        }
    }
    out
}

/// Removes a check's directory when the check ends, however it ends.
struct RemoveOnDrop(PathBuf);
impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Remove the check directories (`<pid>-<n>`) of servers that are no longer running.
fn remove_abandoned(scratch: &Path) {
    let Ok(entries) = std::fs::read_dir(scratch) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.split('-').next().and_then(|p| p.parse::<u32>().ok()) else { continue };
        if pid != std::process::id() && !process_alive(pid, &e.path()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn process_alive(pid: u32, dir: &Path) -> bool {
    if cfg!(target_os = "linux") {
        return Path::new(&format!("/proc/{pid}")).exists();
    }
    // elsewhere: a directory untouched for a day is abandoned
    std::fs::metadata(dir).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|age| age < Duration::from_secs(86400))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_module_of_a_file() {
        let root = std::env::temp_dir().join(format!("rustyswift-lsp-target-{}", std::process::id()));
        let _g = RemoveOnDrop(root.clone());
        for d in ["pkg/src", "pkg/tests", "pkg/other", "loose"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("pkg/rustyswift.toml"), "[package]\nname = \"P\"\n").unwrap();
        for f in ["pkg/src/main.swift", "pkg/src/a.swift", "pkg/tests/t.swift", "pkg/other/x.swift", "loose/y.swift"] {
            std::fs::write(root.join(f), "").unwrap();
        }
        let root = root.canonicalize().unwrap();
        let a = target_of(&root.join("pkg/src/a.swift"));
        assert_eq!(a.key, root.join("pkg/src"));
        assert_eq!(a.package, Some((root.join("pkg"), false)));
        assert_eq!(target_of(&root.join("pkg/src/main.swift")).key, a.key);
        let t = target_of(&root.join("pkg/tests/t.swift"));
        assert_eq!((t.inputs, t.package), (vec![root.join("pkg/tests/t.swift")], Some((root.join("pkg"), true))));
        assert_eq!(target_of(&root.join("pkg/other/x.swift")).package, None);
        let y = target_of(&root.join("loose/y.swift"));
        assert_eq!((y.key.clone(), y.inputs, y.package), (root.join("loose/y.swift"), vec![root.join("loose/y.swift")], None));
    }

    #[test]
    fn finds_the_target_of_a_file() {
        let root = std::env::temp_dir().join(format!("rustyswift-lsp-targets-{}", std::process::id()));
        let _g = RemoveOnDrop(root.clone());
        for d in ["pkg/Sources/App", "pkg/Sources/Core"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let manifest = "[package]\nname = \"App\"\npath = \"Sources/App\"\n[targets]\nCore = { path = \"Sources/Core\" }\n";
        std::fs::write(root.join("pkg/rustyswift.toml"), manifest).unwrap();
        for f in ["pkg/Sources/App/main.swift", "pkg/Sources/Core/c.swift"] {
            std::fs::write(root.join(f), "").unwrap();
        }
        let root = root.canonicalize().unwrap();
        let c = target_of(&root.join("pkg/Sources/Core/c.swift"));
        assert_eq!((c.key, c.package), (root.join("pkg/Sources/Core"), Some((root.join("pkg"), false))));
        assert_eq!(target_of(&root.join("pkg/Sources/App/main.swift")).key, root.join("pkg/Sources/App"));
    }
}
