//! `rustyswift-fuzz mutate`: a mutation driver over real programs.
//!
//! Each iteration takes one program of the corpus (tests/run, tests/conformance, tests/apps),
//! applies one or two structured edits (delete or swap tokens, delete, swap or duplicate
//! statements, swap types, identifiers or literals) and compiles the result with rustyswiftc.
//! An invalid program must end in a Swift-style diagnostic, so a run is classified as:
//! - `ice`: rustyswiftc or rustc panicked or crashed (a `rustc-ice-*.txt` file counts too; it
//!   is deleted);
//! - `leak`: a rustc error that names the lowering's generated code (`ts_…`, `__…`,
//!   `rustyswift_rt::…`) instead of the Swift program;
//! - `hang`: no result within the time limit.
//!
//! Every mutant is a pure function of (seed, iteration) and the corpus, so a run with the same
//! `--seed` and `--execs` is reproducible; findings are grouped by signature and one example of
//! each is written to `--out`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::mutate::tokens;
use crate::rng::Rng;
use crate::{die, run_timeout, signature, Opts, RunResult};

/// A corpus program: its path (for the report) and text.
struct Seed {
    path: String,
    src: String,
    /// `// flags: …` of the program's suite (`-swift-version 6`)
    flags: Vec<String>,
}

fn corpus(dirs: &[PathBuf]) -> Vec<Seed> {
    let mut files = vec![];
    for d in dirs {
        if d.is_file() {
            files.push(d.clone());
        } else {
            crate::collect_rustyswift(d, &mut files);
        }
    }
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let src = std::fs::read_to_string(&p).ok()?;
            let flags = src.lines().find_map(|l| l.strip_prefix("// flags:")).map(|f| f.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
            Some(Seed { path: p.display().to_string(), src, flags })
        })
        .collect()
}

const TYPES: &[&str] = &["Int", "String", "Double", "Bool", "[Int]", "Int?", "[String: Int]", "Character", "Void", "Any", "(Int, Int)", "Float", "UInt8", "Never"];
const KEYWORDS: &[&str] = &[
    "let", "var", "func", "return", "if", "else", "guard", "for", "in", "while", "switch", "case", "default", "struct", "class", "enum", "protocol", "extension", "init", "self", "Self", "try", "await",
    "throws", "async", "inout", "static", "mutating", "nil", "true", "false", "break", "continue", "defer", "do", "catch", "throw", "where", "some", "any", "is", "as",
];

fn pick(r: &mut Rng, xs: &[usize]) -> Option<usize> {
    if xs.is_empty() { None } else { Some(*r.pick(xs)) }
}

fn is_ident(t: &str) -> bool {
    t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
}

/// The indexes of the tokens that are not whitespace or inside a comment / string.
fn code_tokens(t: &[&str]) -> Vec<usize> {
    let mut out = vec![];
    let mut in_str = false;
    let mut line_comment = false;
    for (i, tok) in t.iter().enumerate() {
        if line_comment {
            if tok.contains('\n') {
                line_comment = false;
            }
            continue;
        }
        if *tok == "\"" {
            in_str = !in_str;
            continue;
        }
        if in_str {
            continue;
        }
        if *tok == "/" && t.get(i + 1) == Some(&"/") {
            line_comment = true;
            continue;
        }
        if !tok.trim().is_empty() {
            out.push(i);
        }
    }
    out
}

/// One structured edit; `None` when it does not apply to this program.
fn edit(r: &mut Rng, src: &str) -> Option<(String, &'static str)> {
    let t = tokens(src);
    let code = code_tokens(&t);
    let lines: Vec<&str> = src.split('\n').collect();
    // statement lines: not blank, not a comment, not a lone brace
    let stmts: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            let l = lines[i].trim();
            !l.is_empty() && !l.starts_with("//") && l != "}" && l != "{"
        })
        .collect();
    let join_tokens = |t: &[&str]| t.concat();
    match r.below(12) {
        0 | 1 => {
            // delete a token
            let i = pick(r, &code)?;
            let mut t2 = t.clone();
            t2.remove(i);
            Some((join_tokens(&t2), "delete token"))
        }
        2 => {
            // swap two neighbouring tokens
            if code.len() < 2 {
                return None;
            }
            let k = r.below(code.len() as u64 - 1) as usize;
            let mut t2 = t.clone();
            t2.swap(code[k], code[k + 1]);
            Some((join_tokens(&t2), "swap tokens"))
        }
        3 | 4 => {
            // delete a statement
            let i = pick(r, &stmts)?;
            let mut l2 = lines.clone();
            l2.remove(i);
            Some((l2.join("\n"), "delete statement"))
        }
        5 => {
            // swap two statements (nearby, so they are often in one scope)
            if stmts.len() < 2 {
                return None;
            }
            let k = r.below(stmts.len() as u64 - 1) as usize;
            let j = (k + 1 + r.below(3) as usize).min(stmts.len() - 1);
            let mut l2 = lines.clone();
            l2.swap(stmts[k], stmts[j]);
            Some((l2.join("\n"), "swap statements"))
        }
        6 => {
            // duplicate a statement
            let i = pick(r, &stmts)?;
            let mut l2 = lines.clone();
            l2.insert(i, lines[i]);
            Some((l2.join("\n"), "duplicate statement"))
        }
        7 | 8 => {
            // swap a type: a capitalized name (or a builtin type) for another type
            let tys: Vec<usize> = code.iter().copied().filter(|&i| t[i].chars().next().is_some_and(|c| c.is_uppercase())).collect();
            let i = pick(r, &tys)?;
            let names: Vec<&str> = tys.iter().map(|&j| t[j]).filter(|n| *n != t[i]).collect();
            let to = if !names.is_empty() && r.chance(1, 2) { *r.pick(&names) } else { *r.pick(TYPES) };
            let mut t2 = t.clone();
            t2[i] = to;
            Some((join_tokens(&t2), "swap type"))
        }
        9 => {
            // swap an identifier for another of the program's (or a keyword)
            let ids: Vec<usize> = code.iter().copied().filter(|&i| is_ident(t[i])).collect();
            let i = pick(r, &ids)?;
            let to = if r.chance(1, 4) {
                *r.pick(KEYWORDS)
            } else {
                let &j = r.pick(&ids);
                t[j]
            };
            let mut t2 = t.clone();
            t2[i] = to;
            Some((join_tokens(&t2), "swap identifier"))
        }
        10 => {
            // swap a literal for one of another type
            let lits: Vec<usize> = code.iter().copied().filter(|&i| t[i].chars().all(|c| c.is_ascii_digit()) || matches!(t[i], "true" | "false" | "nil")).collect();
            let i = pick(r, &lits)?;
            let to = *r.pick(&["\"s\"", "nil", "1.5", "true", "[]", "[:]", "0", "-1", "(1, 2)", "{ 1 }"]);
            let mut t2 = t.clone();
            t2[i] = to;
            Some((join_tokens(&t2), "swap literal"))
        }
        _ => {
            // swap two neighbouring arguments / list elements: `a, b` → `b, a`
            let commas: Vec<usize> = code.iter().enumerate().filter(|(_, i)| t[**i] == ",").map(|(k, _)| k).collect();
            let k = pick(r, &commas)?;
            if k == 0 || k + 1 >= code.len() {
                return None;
            }
            let mut t2 = t.clone();
            t2.swap(code[k - 1], code[k + 1]);
            Some((join_tokens(&t2), "swap arguments"))
        }
    }
}

/// The mutant for one iteration: a corpus program with one or two edits.
fn mutant(seeds: &[Seed], seed: u64, iter: u64) -> (usize, String, Vec<&'static str>) {
    let mut r = Rng::for_iter(seed, iter);
    let s = r.below(seeds.len() as u64) as usize;
    let mut src = seeds[s].src.clone();
    let mut what = vec![];
    let n = 1 + r.below(2);
    let mut tries = 0;
    while (what.len() as u64) < n && tries < 20 {
        tries += 1;
        if let Some((m, w)) = edit(&mut r, &src)
            && m != src
        {
            src = m;
            what.push(w);
        }
    }
    (s, src, what)
}

/// Does a diagnostic line (not a source line) name the lowering's generated code?
fn leaked_name(line: &str) -> Option<String> {
    // the source lines rustc shows (`12 |     let x = …`) are the Swift program's
    let l = line.trim_start();
    if l.starts_with('|') || l.split_once('|').is_some_and(|(n, _)| !n.trim().is_empty() && n.trim().chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    // a suggestion's diff lines (`8 - old`, `8 + new`)
    if l.split_once(' ').is_some_and(|(n, rest)| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() && rest.trim_start().starts_with(['-', '+', '~'])) {
        return None;
    }
    if l.starts_with("-->") || l.starts_with("= note: the full name") || l.starts_with("= note: the full type name") {
        return None;
    }
    for pat in ["rustyswift_rt::", "ts_", "__"] {
        let mut from = 0;
        while let Some(i) = l[from..].find(pat) {
            let at = from + i;
            from = at + pat.len();
            // the start of a name: not inside a longer identifier (`my_ts_x` is the user's)
            let before = l[..at].chars().next_back();
            if pat != "rustyswift_rt::" && before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let end = l[at..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).map_or(l.len(), |e| at + e);
            let name = &l[at..end];
            if name.len() > pat.len() {
                return Some(name.trim_end_matches(':').to_string());
            }
        }
    }
    None
}

/// A leak's signature: the error line (numbers and backquoted Swift names erased), and the
/// generated name it shows.
fn leak_signature(stderr: &str, src: &str) -> Option<String> {
    let mut error = None;
    for line in stderr.lines() {
        if line.starts_with("error") {
            error = Some(line);
        }
        // (a name the Swift program itself spells is the user's)
        if let Some(name) = leaked_name(line).filter(|n| !src.contains(n.as_str())) {
            let e = error.unwrap_or(line);
            let e: String = e.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).take(90).collect();
            // `ts_foo123` / `__p13`: digits are generated
            let name: String = name.chars().filter(|c| !c.is_ascii_digit()).collect();
            return Some(format!("leak {name}: {e}"));
        }
    }
    None
}

struct Outcome {
    iter: u64,
    seed_file: usize,
    edits: Vec<&'static str>,
    class: &'static str,
    sig: String,
    src: String,
    stderr: String,
}

fn run_one(tc: &Path, s: &Seed, src: &str, dir: &Path, timeout: Duration) -> (Option<(&'static str, String)>, RunResult) {
    std::fs::create_dir_all(dir).expect("mkdir");
    let p = dir.join("prog.swift");
    std::fs::write(&p, src).expect("write");
    let mut cmd = Command::new(tc);
    cmd.args(&s.flags).arg(&p).arg("-o").arg(dir.join("prog.bin")).current_dir(dir);
    let r = run_timeout(cmd, timeout);
    // rustc writes `rustc-ice-<date>-<pid>.txt` to the working directory on an ICE
    let mut ice_file = false;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("rustc-ice-") {
                ice_file = true;
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let class = match signature(&r) {
        Some(sig) if sig == "hang" => Some(("hang", "hang".to_string())),
        Some(sig) => Some(("ice", sig)),
        None if ice_file => Some(("ice", "rustc-ice file".to_string())),
        None if r.code != Some(0) => leak_signature(&r.stderr, src).map(|s| ("leak", s)),
        None => None,
    };
    (class, r)
}

pub fn mutate_cmd(o: &Opts) -> ExitCode {
    let Some(tc) = &o.rustyswiftc else { die("mutate needs --rustyswiftc PATH") };
    let tc = std::fs::canonicalize(tc).unwrap_or_else(|e| die(&format!("{}: {e}", tc.display())));
    let seeds = Arc::new(corpus(&o.corpus));
    if seeds.is_empty() {
        die("mutate: empty corpus");
    }
    let execs = o.execs.unwrap_or(500);
    let jobs = o.jobs.max(1);
    let timeout = Duration::from_secs(o.time.max(5));
    std::fs::create_dir_all(&o.out).expect("mkdir --out");
    std::fs::write(o.out.join(crate::OUT_MARKER), "").expect("write --out marker");
    eprintln!("rustyswift-fuzz mutate: seed {} corpus {} files, {} mutants, {} jobs, timeout {}s", o.seed, seeds.len(), execs, jobs, timeout.as_secs());
    let next = Arc::new(AtomicU64::new(o.start));
    let end = o.start + execs;
    let results: Arc<Mutex<Vec<Outcome>>> = Arc::new(Mutex::new(vec![]));
    let counts: Arc<Mutex<(u64, u64)>> = Arc::new(Mutex::new((0, 0)));
    let base = std::env::temp_dir().join(format!("rustyswift-fuzz-mutate-{}", std::process::id()));
    let seed = o.seed;
    let handles: Vec<_> = (0..jobs)
        .map(|j| {
            let (seeds, next, results, counts, tc) = (seeds.clone(), next.clone(), results.clone(), counts.clone(), tc.clone());
            let dir = base.join(format!("job{j}"));
            std::thread::spawn(move || loop {
                let iter = next.fetch_add(1, Ordering::SeqCst);
                if iter >= end {
                    break;
                }
                let (s, src, edits) = mutant(&seeds, seed, iter);
                if edits.is_empty() {
                    continue;
                }
                let (class, r) = run_one(&tc, &seeds[s], &src, &dir, timeout);
                {
                    let mut c = counts.lock().unwrap();
                    c.0 += 1;
                    c.1 += (r.code == Some(0)) as u64;
                    if c.0 % 100 == 0 {
                        eprintln!("  {} mutants compiled ({} built)", c.0, c.1);
                    }
                }
                if let Some((class, sig)) = class {
                    results.lock().unwrap().push(Outcome { iter, seed_file: s, edits, class, sig, src, stderr: r.stderr });
                }
            })
        })
        .collect();
    for h in handles {
        let _ = h.join();
    }
    let _ = std::fs::remove_dir_all(&base);
    let mut results = std::mem::take(&mut *results.lock().unwrap());
    results.sort_by_key(|r| r.iter);
    let (runs, built) = *counts.lock().unwrap();
    // group by signature; keep the first (lowest iteration) example of each
    let mut groups: BTreeMap<(&str, String), (u64, &Outcome)> = BTreeMap::new();
    for r in &results {
        groups.entry((r.class, r.sig.clone())).and_modify(|e| e.0 += 1).or_insert((1, r));
    }
    let mut by_class: BTreeMap<&str, u64> = BTreeMap::new();
    for r in &results {
        *by_class.entry(r.class).or_default() += 1;
    }
    for ((class, sig), (n, r)) in &groups {
        let name = format!("{class}-{}", crate::hash(sig));
        std::fs::write(o.out.join(format!("{name}.swift")), &r.src).expect("write finding");
        let head: String = r.stderr.lines().take(30).collect::<Vec<_>>().join("\n");
        let note = format!("signature: {sig}\nfrom: {} (iteration {}, seed {}; {})\n--- rustyswiftc stderr ---\n{head}\n", seeds[r.seed_file].path, r.iter, seed, r.edits.join(", "));
        std::fs::write(o.out.join(format!("{name}.txt")), note).expect("write finding");
        let _ = (class, n);
    }
    let mut rows: Vec<_> = groups.iter().collect();
    rows.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
    println!("rustyswift-fuzz mutate: seed {seed}, {runs} mutants, {built} built, {} ice, {} leak, {} hang ({} distinct)", by_class.get("ice").unwrap_or(&0), by_class.get("leak").unwrap_or(&0), by_class.get("hang").unwrap_or(&0), groups.len());
    for ((class, sig), (n, r)) in rows {
        println!("  {n:5} x {class:4}  {sig}   [{} #{}]", seeds[r.seed_file].path, r.iter);
    }
    if results.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
