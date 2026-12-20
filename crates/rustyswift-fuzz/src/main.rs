//! `rustyswift-fuzz`: a dependency-free ("fuzz-lite") fuzzer for the rustyswift front end.
//!
//! ```text
//! rustyswift-fuzz parse [--time SECS] [--seed N] [--corpus DIR]... [--out DIR] [--minimize] [--max-len BYTES]
//!     Supervisor. Spawns a worker process that lexes + parses generated and mutated inputs on an
//!     8 MiB stack (the size rustc gives rustyswiftc's parser). Every input is a pure function of
//!     (seed, iteration), so when the worker dies (panic, stack overflow, hang) the supervisor
//!     regenerates the input, classifies it, saves it to --out and restarts the worker after it.
//!     Inputs slower than 1s per 10 KB are reported as `slow`. Exits 1 if anything was found.
//! rustyswift-fuzz ice --rustyswiftc PATH [--time SECS] [--seed N] [--corpus DIR]... [--out DIR] [--minimize]
//!     Runs rustyswiftc on generated and mutated programs and reports internal compiler errors
//!     (rustc ICE, rustyswiftc panic, death by signal, hang).
//! rustyswift-fuzz mutate --rustyswiftc PATH [--seed N] [--execs N] [--jobs N] [--time SECS] [--corpus DIR]... [--out DIR] [--oracle SWIFTC] [--examples N]
//!     Mutation driver (`drive.rs`): structured edits of real programs (tokens, statements,
//!     types, identifiers, literals), each compiled with rustyswiftc; reports ICEs, rustc errors
//!     that name generated code (`ts_`, `__`, `rustyswift_rt::`) and hangs (`--time` is the
//!     per-program limit). tests/robustness/mutate.sh runs it with a fixed seed. With
//!     `--oracle SWIFTC`, every mutant is also type-checked by swiftc (`-swift-version 6`) and
//!     the verdicts and first errors compared (tests/robustness/oracle.sh). `--examples N`
//!     writes up to N mutants of each signature (default 1).
//! rustyswift-fuzz check FILE...        lex + parse each file in-process (used for minimization)
//! rustyswift-fuzz minimize FILE [--rustyswiftc PATH]   shrink a crashing input, keeping its signature
//! rustyswift-fuzz gen --count N --out DIR [--seed N] [--corpus DIR]...
//!     write N generated/mutated programs that parse cleanly (no-ICE corpus material)
//! ```
//!
//! `--execs N` stops `parse` after N inputs (deterministic for a given seed and corpus, used by
//! CI). `--known FILE` reads `sig: <substring>` lines (tests/robustness/known.txt): findings
//! whose signature contains one are reported as known and do not fail the run.
//! Overflow, slow and hang findings carry no location, so they are told apart by the input's
//! most repeated unit, e.g. `stack overflow (repeats "\"\\(")`.

mod drive;
mod grammar;
mod mutate;
mod rng;

use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use grammar::Gen;
use rng::Rng;

/// Stack size of the parsing thread. rustc runs rustyswiftc's callbacks on an 8 MiB thread.
const STACK: usize = 8 << 20;
/// An input is slow if it takes longer than this per 10 KB (minimum one unit).
const SLOW_PER_10KB: Duration = Duration::from_secs(1);
const HANG: Duration = Duration::from_secs(20);
/// Marks an output directory, which corpus collection skips.
const OUT_MARKER: &str = ".rustyswift-fuzz-out";
/// Examples kept per location-less signature (see `Findings::key`).
const SAMPLES: usize = 3;

const ICE_MARKERS: &[&str] = &[
    "internal compiler error",
    "panicked at",
    "unexpected panic",
    "the compiler unexpectedly panicked",
    "overflowed its stack",
    "fatal runtime error",
];

struct Opts {
    time: u64,
    seed: u64,
    corpus: Vec<PathBuf>,
    out: PathBuf,
    minimize: bool,
    max_len: usize,
    rustyswiftc: Option<PathBuf>,
    start: u64,
    execs: Option<u64>,
    known: Vec<String>,
    count: u64,
    files: Vec<PathBuf>,
    jobs: usize,
    /// `mutate --oracle SWIFTC`: compare with swiftc's verdict and first error (`drive.rs`)
    oracle: Option<PathBuf>,
    /// `mutate --examples N`: mutants written per signature (default 1)
    examples: usize,
}

fn parse_opts(args: &[String]) -> Opts {
    let mut o = Opts {
        time: 60,
        seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs()),
        corpus: vec![],
        out: PathBuf::from("fuzz-out"),
        minimize: false,
        max_len: 64 << 10,
        rustyswiftc: None,
        start: 0,
        execs: None,
        known: vec![],
        count: 50,
        files: vec![],
        jobs: std::thread::available_parallelism().map_or(1, |n| n.get()),
        oracle: None,
        examples: 1,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().unwrap_or_else(|| die(&format!("{a} needs a value")));
        match a.as_str() {
            "--time" => o.time = val().parse().unwrap_or_else(|_| die("bad --time")),
            "--seed" => o.seed = val().parse().unwrap_or_else(|_| die("bad --seed")),
            "--corpus" => o.corpus.push(val().into()),
            "--out" => o.out = val().into(),
            "--max-len" => o.max_len = val().parse().unwrap_or_else(|_| die("bad --max-len")),
            "--rustyswiftc" => o.rustyswiftc = Some(val().into()),
            "--start" => o.start = val().parse().unwrap_or_else(|_| die("bad --start")),
            "--execs" => o.execs = Some(val().parse().unwrap_or_else(|_| die("bad --execs"))),
            "--oracle" => o.oracle = Some(val().into()),
            "--examples" => o.examples = val().parse().unwrap_or_else(|_| die("bad --examples")),
            "--jobs" => o.jobs = val().parse().unwrap_or_else(|_| die("bad --jobs")),
            "--count" => o.count = val().parse().unwrap_or_else(|_| die("bad --count")),
            "--known" => {
                let f = val();
                let text = std::fs::read_to_string(&f).unwrap_or_else(|e| die(&format!("{f}: {e}")));
                // `sig: <substring of a signature>   # issue` lines; everything else is ignored
                for l in text.lines() {
                    if let Some(rest) = l.trim().strip_prefix("sig:") {
                        let pat = rest.split(" #").next().unwrap_or("").trim();
                        if !pat.is_empty() {
                            o.known.push(pat.to_string());
                        }
                    }
                }
            }
            "--minimize" => o.minimize = true,
            _ if a.starts_with("--") => die(&format!("unknown option {a}")),
            _ => o.files.push(a.into()),
        }
    }
    o
}

fn die(msg: &str) -> ! {
    eprintln!("rustyswift-fuzz: {msg}");
    std::process::exit(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let Some(cmd) = args.get(1) else {
        eprintln!("usage: rustyswift-fuzz parse|ice|check|minimize [options] (see the crate docs)");
        return ExitCode::from(2);
    };
    let o = parse_opts(&args[2..]);
    match cmd.as_str() {
        "parse" => supervise(&o),
        "worker" => worker(&o),
        "check" => check(&o),
        "ice" => ice(&o),
        "minimize" => minimize_cmd(&o),
        "gen" => gen_cmd(&o),
        "mutate" => drive::mutate_cmd(&o),
        _ => die(&format!("unknown command {cmd}")),
    }
}

// ───────────────────────────────────────────────────────── corpus and input generation

fn collect_rustyswift(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            // never read our own findings back as seeds: the worker would see a different
            // corpus than the supervisor that regenerates its inputs
            if p.join(OUT_MARKER).exists() {
                continue;
            }
            if !matches!(name, "target" | ".git" | "node_modules" | "fuzz-out") && !name.starts_with('.') {
                collect_rustyswift(&p, out);
            }
        } else if name.ends_with(".swift") {
            out.push(p);
        }
    }
}

fn load_corpus(dirs: &[PathBuf]) -> Vec<String> {
    let mut files = vec![];
    for d in dirs {
        if d.is_file() {
            files.push(d.clone());
        } else {
            collect_rustyswift(d, &mut files);
        }
    }
    let mut seeds: Vec<String> = files.iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect();
    if seeds.is_empty() {
        seeds.push("let x = 1\nprint(x)\n".into());
    }
    seeds
}

/// The input for one iteration: a pure function of `(seed, iter)` and the corpus.
fn make_input(seeds: &[String], seed: u64, iter: u64, max_len: usize, for_ice: bool) -> String {
    let mut r = Rng::for_iter(seed, iter);
    let kind = r.below(100);
    let s1 = r.below(seeds.len() as u64) as usize;
    let s2 = r.below(seeds.len() as u64) as usize;
    let mut g = Gen::new(&mut r, if for_ice { 5 } else { 7 });
    let s = if for_ice {
        match kind {
            0..=39 => g.program(),
            40..=49 => {
                let p = g.program();
                mutate::mutate(&mut g, &p, &seeds[s2], max_len)
            }
            50..=54 => g.pathological(),
            _ => {
                // small mutations keep real programs close to valid
                let n = 1 + g.r.below(3);
                let mut s = seeds[s1].clone();
                for _ in 0..n {
                    let t = mutate::mutate_once(&mut g, &s, &seeds[s2]);
                    if t.len() <= max_len {
                        s = t;
                    }
                }
                s
            }
        }
    } else {
        match kind {
            0..=39 => mutate::mutate(&mut g, &seeds[s1], &seeds[s2], max_len),
            40..=64 => g.program(),
            65..=74 => {
                let p = g.program();
                mutate::mutate(&mut g, &p, &seeds[s2], max_len)
            }
            75..=84 => g.soup(),
            85..=94 => g.pathological(),
            _ => {
                // a big input: many seeds and programs glued together (slowness check)
                let mut s = String::new();
                while s.len() < 10 << 10 {
                    if g.r.chance(1, 2) {
                        s += &seeds[g.r.below(seeds.len() as u64) as usize];
                    } else {
                        s += &g.program();
                    }
                }
                mutate::mutate(&mut g, &s, &seeds[s2], max_len)
            }
        }
    };
    if s.len() > max_len {
        let mut end = max_len;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s[..end].to_string()
    } else {
        s
    }
}

fn is_slow(len: usize, t: Duration) -> bool {
    let units = (len / (10 << 10)).max(1) as u32;
    t > SLOW_PER_10KB * units
}

/// Lex and parse; also lex separately (the lexer is a public entry point too).
fn parse_one(src: &str) {
    let (toks, _) = rustyswift_syntax::lexer::lex(src);
    std::hint::black_box(toks);
    let (file, diags) = rustyswift_syntax::parse_file(src);
    std::hint::black_box((file, diags));
}

fn on_big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> std::thread::Result<T> {
    std::thread::Builder::new().name("parse".into()).stack_size(STACK).spawn(f).expect("spawn").join()
}

// ───────────────────────────────────────────────────────── worker / check

/// Protocol on stdout: `I` + u64 LE before each input, `S` + u64 iter + u64 micros for slow inputs.
fn worker(o: &Opts) -> ExitCode {
    let seeds = load_corpus(&o.corpus);
    let (seed, start, max_len) = (o.seed, o.start, o.max_len);
    let end = o.execs.map_or(u64::MAX, |n| start.saturating_add(n));
    let res = on_big_stack(move || {
        let mut out = std::io::stdout().lock();
        for iter in start..end {
            let input = make_input(&seeds, seed, iter, max_len, false);
            let mut rec = [0u8; 9];
            rec[0] = b'I';
            rec[1..].copy_from_slice(&iter.to_le_bytes());
            if out.write_all(&rec).and_then(|_| out.flush()).is_err() {
                return; // supervisor went away
            }
            let t = Instant::now();
            parse_one(&input);
            let el = t.elapsed();
            if is_slow(input.len(), el) {
                let mut rec = [0u8; 17];
                rec[0] = b'S';
                rec[1..9].copy_from_slice(&iter.to_le_bytes());
                rec[9..].copy_from_slice(&(el.as_micros() as u64).to_le_bytes());
                let _ = out.write_all(&rec).and_then(|_| out.flush());
            }
        }
    });
    if res.is_err() { ExitCode::from(101) } else { ExitCode::SUCCESS }
}

fn check(o: &Opts) -> ExitCode {
    let mut worst = ExitCode::SUCCESS;
    for f in &o.files {
        let src = match std::fs::read(f) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) => die(&format!("{}: {e}", f.display())),
        };
        let len = src.len();
        let res = on_big_stack(move || {
            let t = Instant::now();
            parse_one(&src);
            t.elapsed()
        });
        match res {
            Ok(el) if is_slow(len, el) => {
                println!("{}: SLOW {} ms for {} bytes", f.display(), el.as_millis(), len);
                worst = ExitCode::from(3);
            }
            Ok(el) => println!("{}: ok {} us", f.display(), el.as_micros()),
            Err(_) => return ExitCode::from(101),
        }
    }
    worst
}

// ───────────────────────────────────────────────────────── subprocesses and classification

struct RunResult {
    code: Option<i32>,
    signal: Option<i32>,
    stdout: Vec<u8>,
    stderr: String,
    timed_out: bool,
}

fn pipe_reader(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = r.read_to_end(&mut v);
        v
    })
}

fn run_timeout(mut cmd: Command, timeout: Duration) -> RunResult {
    let t = Instant::now();
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap_or_else(|e| die(&format!("spawn: {e}")));
    let so = pipe_reader(child.stdout.take().unwrap());
    let se = pipe_reader(child.stderr.take().unwrap());
    let mut timed_out = false;
    let status = loop {
        if let Some(st) = child.try_wait().expect("wait") {
            break st;
        }
        if t.elapsed() > timeout {
            timed_out = true;
            let _ = child.kill();
            break child.wait().expect("wait");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    use std::os::unix::process::ExitStatusExt;
    RunResult {
        code: status.code(),
        signal: status.signal(),
        stdout: so.join().unwrap_or_default(),
        stderr: String::from_utf8_lossy(&se.join().unwrap_or_default()).into_owned(),
        timed_out,
    }
}

/// A short, stable signature for a failure: the panic location plus the first line of the
/// message with digits erased, or the kind of abnormal exit.
fn signature(r: &RunResult) -> Option<String> {
    if r.timed_out {
        return Some("hang".into());
    }
    let err = &r.stderr;
    if err.contains("overflowed its stack") {
        return Some("stack overflow".into());
    }
    if let Some(i) = err.find("panicked at ") {
        let rest = &err[i + "panicked at ".len()..];
        let loc = rest.lines().next().unwrap_or("").trim_end_matches(':');
        let msg = rest.lines().nth(1).unwrap_or("");
        let msg: String = msg.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).take(120).collect();
        return Some(format!("panic at {loc}: {msg}"));
    }
    for m in ICE_MARKERS {
        if err.contains(m) {
            return Some(format!("ice: {m}"));
        }
    }
    if let Some(s) = r.signal {
        return Some(format!("signal {s}"));
    }
    if r.code == Some(101) {
        return Some("exit 101".into());
    }
    None
}

fn self_exe() -> PathBuf {
    std::env::current_exe().expect("current_exe")
}

fn scratch_file(dir: &Path, name: &str, src: &str) -> PathBuf {
    std::fs::create_dir_all(dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, src).expect("write");
    p
}

/// Classify a parser input by running `check` in a fresh process.
fn classify_parse(src: &str, tmp: &Path) -> Option<String> {
    let p = scratch_file(tmp, "classify.swift", src);
    let mut cmd = Command::new(self_exe());
    cmd.arg("check").arg(&p);
    let r = run_timeout(cmd, HANG);
    if let Some(s) = signature(&r) {
        return Some(s);
    }
    if r.code == Some(3) || String::from_utf8_lossy(&r.stdout).contains("SLOW") {
        return Some("slow".into());
    }
    None
}

/// Classify a program by compiling it with rustyswiftc in a scratch directory.
fn classify_ice(rustyswiftc: &Path, src: &str, tmp: &Path) -> (Option<String>, RunResult) {
    let p = scratch_file(tmp, "prog.swift", src);
    let mut cmd = Command::new(rustyswiftc);
    cmd.arg(&p).arg("-o").arg(tmp.join("prog.bin")).current_dir(tmp);
    let r = run_timeout(cmd, Duration::from_secs(60));
    (signature(&r), r)
}

/// The unit (1..=8 bytes, trimmed to a char boundary) with the longest run of consecutive
/// repetitions in `src`, e.g. `"\\("` for nested interpolations.
fn repeated_unit(src: &str) -> String {
    let b = src.as_bytes();
    // (repetitions, start, unit length)
    let mut best = (0usize, 0usize, 1usize);
    for l in 1..=8usize {
        if b.len() < 2 * l {
            break;
        }
        let mut run = 0; // consecutive i with b[i] == b[i + l]
        for i in 0..b.len() - l {
            if b[i] == b[i + l] {
                run += 1;
                let start = i + 1 - run;
                let reps = (run + l) / l;
                if reps > best.0 && !b[start..start + l].iter().all(u8::is_ascii_whitespace) {
                    best = (reps, start, l);
                }
            } else {
                run = 0;
            }
        }
    }
    let (_, mut lo, l) = best;
    lo = lo.min(b.len());
    while !src.is_char_boundary(lo) {
        lo -= 1;
    }
    let mut hi = (lo + l).min(b.len());
    while !src.is_char_boundary(hi) {
        hi += 1;
    }
    src[lo..hi].to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn repeated_unit() {
        assert_eq!(super::repeated_unit("let v = \"\\(\"\\(\"\\(\"\\(1"), "\"\\(");
        assert_eq!(super::repeated_unit("let v = x ? x ? x ? x ? x ? 1"), " x ?");
        assert_eq!(super::repeated_unit("f()))))))))))"), ")");
        assert_eq!(super::repeated_unit(""), "");
        assert_eq!(super::repeated_unit("é"), "é");
    }
}

fn hash(s: &str) -> String {
    // FNV-1a, enough for file names
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{:012x}", h & 0xffff_ffff_ffff)
}

// ───────────────────────────────────────────────────────── minimization

/// Greedy delta debugging: remove chunks of lines, then of crude tokens, then of chars,
/// keeping every candidate for which `keep` holds. Stops at `deadline`.
fn minimize(src: &str, deadline: Instant, keep: &mut dyn FnMut(&str) -> bool) -> String {
    let mut cur = src.to_string();
    let split_lines = |s: &str| s.split_inclusive('\n').map(str::to_string).collect::<Vec<_>>();
    let split_chars = |s: &str| s.chars().map(String::from).collect::<Vec<_>>();
    loop {
        let before = cur.len();
        for granularity in 0..3 {
            let mut parts = match granularity {
                0 => split_lines(&cur),
                1 => mutate::tokens(&cur).into_iter().map(str::to_string).collect(),
                _ => split_chars(&cur),
            };
            if granularity == 2 && parts.len() > 4000 {
                break;
            }
            let mut chunk = (parts.len() / 2).max(1);
            while chunk >= 1 {
                let mut i = 0;
                while i < parts.len() {
                    if Instant::now() > deadline {
                        return cur;
                    }
                    let end = (i + chunk).min(parts.len());
                    let cand: String = parts[..i].concat() + &parts[end..].concat();
                    if cand.len() < cur.len() && keep(&cand) {
                        parts.drain(i..end);
                        cur = cand;
                    } else {
                        i += chunk;
                    }
                }
                if chunk == 1 {
                    break;
                }
                chunk /= 2;
            }
        }
        if cur.len() >= before {
            return cur;
        }
    }
}

fn minimize_parse(src: &str, sig: &str, tmp: &Path, budget: Duration) -> String {
    let deadline = Instant::now() + budget;
    let sig = sig.to_string();
    minimize(src, deadline, &mut |c| classify_parse(c, tmp).as_deref() == Some(sig.as_str()))
}

fn minimize_ice(rustyswiftc: &Path, src: &str, sig: &str, tmp: &Path, budget: Duration) -> String {
    let deadline = Instant::now() + budget;
    let sig = sig.to_string();
    minimize(src, deadline, &mut |c| classify_ice(rustyswiftc, c, tmp).0.as_deref() == Some(sig.as_str()))
}

fn minimize_cmd(o: &Opts) -> ExitCode {
    let Some(f) = o.files.first() else { die("minimize needs a FILE") };
    let src = std::fs::read_to_string(f).unwrap_or_else(|e| die(&e.to_string()));
    let tmp = std::env::temp_dir().join(format!("rustyswift-fuzz-min-{}", std::process::id()));
    let (sig, min) = match &o.rustyswiftc {
        Some(tc) => {
            let Some(sig) = classify_ice(tc, &src, &tmp).0 else { die("input does not ICE") };
            let m = minimize_ice(tc, &src, &sig, &tmp, Duration::from_secs(o.time.max(60)));
            (sig, m)
        }
        None => {
            let Some(sig) = classify_parse(&src, &tmp) else { die("input does not crash the parser") };
            let m = minimize_parse(&src, &sig, &tmp, Duration::from_secs(o.time.max(60)));
            (sig, m)
        }
    };
    let _ = std::fs::remove_dir_all(&tmp);
    eprintln!("signature: {sig}\nminimized {} -> {} bytes", src.len(), min.len());
    print!("{min}");
    ExitCode::SUCCESS
}

// ───────────────────────────────────────────────────────── findings

struct Findings {
    out: PathBuf,
    seen: BTreeMap<String, (usize, PathBuf)>,
    /// Signature substrings of known, already-filed issues (`--known`).
    known: Vec<String>,
}

impl Findings {
    fn new(out: &Path) -> Findings {
        std::fs::create_dir_all(out).expect("mkdir --out");
        std::fs::write(out.join(OUT_MARKER), "").expect("write --out marker");
        Findings { out: out.to_path_buf(), seen: BTreeMap::new(), known: vec![] }
    }
    /// Record a finding; returns true if the signature is new.
    fn add(&mut self, kind: &str, sig: &str, src: &str, extra: &str) -> bool {
        if let Some((n, _)) = self.seen.get_mut(sig) {
            *n += 1;
            return false;
        }
        let name = format!("{kind}-{}", hash(&format!("{sig}{}", hash(src))));
        let p = self.out.join(format!("{name}.swift"));
        std::fs::write(&p, src).expect("write finding");
        std::fs::write(self.out.join(format!("{name}.txt")), format!("signature: {sig}\n{extra}")).expect("write finding");
        let tag = if self.is_known(sig) { "known" } else { "NEW" };
        eprintln!("{tag} {kind}: {sig}  -> {}", p.display());
        self.seen.insert(sig.to_string(), (1, p));
        true
    }
    /// Signatures without a location (stack overflow, slow, hang) may have several root
    /// causes. They are told apart by the input's most repeated unit (deep nesting and long
    /// runs are what cause them), and up to `SAMPLES` examples of each are kept.
    fn key(&self, sig: &str, src: &str) -> String {
        if sig.starts_with("panic at") {
            return sig.to_string();
        }
        let sig = format!("{sig} (repeats {:?})", repeated_unit(src));
        let k = self.seen.keys().filter(|s| s.starts_with(&sig)).count();
        if k < SAMPLES { format!("{sig} #{k}") } else { format!("{sig} #{}", SAMPLES - 1) }
    }

    fn replace(&mut self, sig: &str, src: &str) {
        if let Some((_, p)) = self.seen.get(sig) {
            std::fs::write(p, src).expect("write finding");
        }
    }
    fn is_known(&self, sig: &str) -> bool {
        self.known.iter().any(|k| sig.contains(k.as_str()))
    }

    fn summary(&self) {
        for (sig, (n, p)) in &self.seen {
            let tag = if self.is_known(sig) { "known" } else { "NEW" };
            eprintln!("  {n:6} x  {tag:5}  {sig}  ({})", p.display());
        }
    }

    /// Exit status: failure only for findings not covered by `--known`.
    fn status(&self) -> ExitCode {
        if self.seen.keys().all(|s| self.is_known(s)) { ExitCode::SUCCESS } else { ExitCode::from(1) }
    }
}

// ───────────────────────────────────────────────────────── parser fuzzing supervisor

fn supervise(o: &Opts) -> ExitCode {
    let mut findings = Findings::new(&o.out);
    let seeds = load_corpus(&o.corpus);
    eprintln!("rustyswift-fuzz parse: seed {} corpus {} files, budget {}s", o.seed, seeds.len(), o.time);
    let tmp = o.out.join("tmp");
    findings.known = o.known.clone();
    let t0 = Instant::now();
    let budget = Duration::from_secs(o.time);
    let mut next = o.start;
    let mut execs: u64 = 0;
    let mut slow_seen: HashSet<u64> = HashSet::new();
    let mut last_report = Instant::now();
    'outer: while t0.elapsed() < budget {
        let mut cmd = Command::new(self_exe());
        cmd.arg("worker").args(["--seed", &o.seed.to_string(), "--start", &next.to_string(), "--max-len", &o.max_len.to_string()]);
        if let Some(n) = o.execs {
            let end = o.start + n;
            if next >= end {
                break;
            }
            cmd.args(["--execs", &(end - next).to_string()]);
        }
        for c in &o.corpus {
            cmd.arg("--corpus").arg(c);
        }
        let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("spawn worker");
        let state = Arc::new(Mutex::new((None::<u64>, Instant::now(), Vec::<(u64, u64)>::new())));
        let st2 = state.clone();
        let mut so = child.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut tag = [0u8; 1];
            let mut buf = [0u8; 16];
            while so.read_exact(&mut tag).is_ok() {
                match tag[0] {
                    b'I' => {
                        if so.read_exact(&mut buf[..8]).is_err() {
                            break;
                        }
                        let mut s = st2.lock().unwrap();
                        s.0 = Some(u64::from_le_bytes(buf[..8].try_into().unwrap()));
                        s.1 = Instant::now();
                    }
                    b'S' => {
                        if so.read_exact(&mut buf).is_err() {
                            break;
                        }
                        let it = u64::from_le_bytes(buf[..8].try_into().unwrap());
                        let us = u64::from_le_bytes(buf[8..].try_into().unwrap());
                        st2.lock().unwrap().2.push((it, us));
                    }
                    _ => break,
                }
            }
        });
        let se = pipe_reader(child.stderr.take().unwrap());
        let mut hung = false;
        let status = loop {
            if let Some(st) = child.try_wait().expect("wait") {
                break Some(st);
            }
            let (last_t, over) = {
                let s = state.lock().unwrap();
                (s.1, t0.elapsed() >= budget)
            };
            if last_t.elapsed() > HANG {
                hung = true;
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            if over {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            if last_report.elapsed() > Duration::from_secs(60) {
                let s = state.lock().unwrap();
                let done = s.0.map_or(0, |i| i + 1 - next);
                eprintln!("[{:>5}s] execs {} ({}/s) findings {}", t0.elapsed().as_secs(), execs + done, (execs + done) / t0.elapsed().as_secs().max(1), findings.seen.len());
                last_report = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let _ = reader.join();
        let stderr = String::from_utf8_lossy(&se.join().unwrap_or_default()).into_owned();
        let (last, _, slows) = {
            let s = state.lock().unwrap();
            (s.0, s.1, s.2.clone())
        };
        let done = last.map_or(0, |i| i + 1 - next);
        execs += done;
        for (it, us) in slows {
            if !slow_seen.insert(it) {
                continue;
            }
            let input = make_input(&seeds, o.seed, it, o.max_len, false);
            let key = findings.key("slow", &input);
            let extra = format!("iteration {it} (seed {}), {} bytes, {} ms\n", o.seed, input.len(), us / 1000);
            if findings.add("slow", &key, &input, &extra) && o.minimize && key.ends_with("#0") {
                let m = minimize_parse(&input, "slow", &tmp, Duration::from_secs(120));
                eprintln!("  minimized {} -> {} bytes", input.len(), m.len());
                findings.replace(&key, &m);
            }
        }
        let crashed = hung || status.is_some_and(|s| !s.success());
        if !crashed {
            if status.is_some() {
                break 'outer;
            }
            continue; // budget over
        }
        let Some(it) = last else {
            eprintln!("worker died before its first input:\n{stderr}");
            return ExitCode::from(2);
        };
        let input = make_input(&seeds, o.seed, it, o.max_len, false);
        let sig = if hung { "hang".to_string() } else { classify_parse(&input, &tmp).unwrap_or_else(|| "flaky crash".into()) };
        let kind = match sig.as_str() {
            "hang" => "hang",
            "stack overflow" => "overflow",
            _ => "crash",
        };
        let head: String = stderr.lines().take(12).collect::<Vec<_>>().join("\n");
        let extra = format!("iteration {it} (seed {}), {} bytes\n--- worker stderr ---\n{head}\n", o.seed, input.len());
        let key = findings.key(&sig, &input);
        if findings.add(kind, &key, &input, &extra) && o.minimize {
            let m = minimize_parse(&input, &sig, &tmp, Duration::from_secs(if sig == "hang" { 120 } else { 180 }));
            eprintln!("  minimized {} -> {} bytes", input.len(), m.len());
            findings.replace(&key, &m);
        }
        next = it + 1;
    }
    let secs = t0.elapsed().as_secs_f64();
    eprintln!("rustyswift-fuzz parse: {execs} execs in {secs:.0}s ({:.0}/s), seed {}, {} distinct findings", execs as f64 / secs.max(1e-9), o.seed, findings.seen.len());
    findings.summary();
    let _ = std::fs::remove_dir_all(&tmp);
    findings.status()
}

// ───────────────────────────────────────────────────────── rustyswiftc no-ICE fuzzing

fn ice(o: &Opts) -> ExitCode {
    let Some(tc) = &o.rustyswiftc else { die("ice needs --rustyswiftc PATH") };
    let tc = std::fs::canonicalize(tc).unwrap_or_else(|e| die(&format!("{}: {e}", tc.display())));
    let mut findings = Findings::new(&o.out);
    let seeds = load_corpus(&o.corpus);
    eprintln!("rustyswift-fuzz ice: seed {} corpus {} files, budget {}s", o.seed, seeds.len(), o.time);
    let tmp = std::env::temp_dir().join(format!("rustyswift-fuzz-ice-{}", std::process::id()));
    findings.known = o.known.clone();
    let t0 = Instant::now();
    let (mut runs, mut parsed_ok, mut compiled_ok) = (0u64, 0u64, 0u64);
    let mut iter = o.start;
    let mut last_report = Instant::now();
    while t0.elapsed() < Duration::from_secs(o.time) {
        let input = make_input(&seeds, o.seed, iter, 16 << 10, true);
        iter += 1;
        // Inputs with syntax errors stop before lowering; keep a few to exercise diagnostics.
        // (on a huge stack: parser stack overflows are the `parse` command's business)
        let inp = input.clone();
        let clean = std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || !rustyswift_syntax::parse_file(&inp).1.iter().any(|d| d.level == rustyswift_syntax::diag::Level::Error))
            .expect("spawn")
            .join()
            .unwrap_or(false);
        if !clean && iter % 10 != 0 {
            continue;
        }
        parsed_ok += clean as u64;
        runs += 1;
        let (sig, r) = classify_ice(&tc, &input, &tmp);
        if r.code == Some(0) {
            compiled_ok += 1;
        }
        if let Some(sig) = sig {
            let head: String = r.stderr.lines().filter(|l| !l.trim().is_empty()).take(25).collect::<Vec<_>>().join("\n");
            let extra = format!("iteration {} (seed {}), {} bytes\n--- rustyswiftc stderr ---\n{head}\n", iter - 1, o.seed, input.len());
            let key = findings.key(&sig, &input);
            if findings.add("ice", &key, &input, &extra) && o.minimize {
                let m = minimize_ice(&tc, &input, &sig, &tmp, Duration::from_secs(240));
                eprintln!("  minimized {} -> {} bytes", input.len(), m.len());
                findings.replace(&key, &m);
            }
        }
        if last_report.elapsed() > Duration::from_secs(60) {
            eprintln!("[{:>5}s] rustyswiftc runs {runs} (parsed cleanly {parsed_ok}, compiled {compiled_ok}) findings {}", t0.elapsed().as_secs(), findings.seen.len());
            last_report = Instant::now();
        }
    }
    eprintln!(
        "rustyswift-fuzz ice: {runs} rustyswiftc runs in {:.0}s (parsed cleanly {parsed_ok}, compiled {compiled_ok}), seed {}, {} distinct findings",
        t0.elapsed().as_secs_f64(),
        o.seed,
        findings.seen.len()
    );
    findings.summary();
    let _ = std::fs::remove_dir_all(&tmp);
    findings.status()
}

// ───────────────────────────────────────────────────────── corpus generation

/// Write `--count` generated or mutated programs that parse without errors to `--out`
/// (the "mutated real programs" part of the no-ICE corpus).
fn gen_cmd(o: &Opts) -> ExitCode {
    let seeds = load_corpus(&o.corpus);
    std::fs::create_dir_all(&o.out).expect("mkdir --out");
    let (mut written, mut iter) = (0, o.start);
    while written < o.count && iter < o.start + o.count * 1000 {
        let input = make_input(&seeds, o.seed, iter, 16 << 10, true);
        iter += 1;
        let inp = input.clone();
        let clean = std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || !rustyswift_syntax::parse_file(&inp).1.iter().any(|d| d.level == rustyswift_syntax::diag::Level::Error))
            .expect("spawn")
            .join()
            .unwrap_or(false);
        if clean && input.len() < 4096 {
            std::fs::write(o.out.join(format!("gen_{}_{:05}.swift", o.seed, iter - 1)), &input).expect("write");
            written += 1;
        }
    }
    eprintln!("wrote {written} programs to {}", o.out.display());
    ExitCode::SUCCESS
}
