//! Packages: a directory with a `rustyswift.toml` manifest.
//!
//! ```toml
//! [package]
//! name = "App"              # the module name (`import App`); letters, digits and `_`
//! type = "bin"              # "bin" (default) or "lib"
//!
//! [dependencies]
//! Geometry = { path = "../Geometry" }   # another rustyswift package (a library)
//!
//! [rust]
//! deps = "rust-deps"        # a Cargo package whose [dependencies] the module can import (`--deps`)
//!
//! [async]
//! threads = 4               # the threaded executor with 4 workers (or "auto"); see `--threads`
//! ```
//!
//! The module is every `.swift` file under `src/`; test programs live in `tests/`. Builds go to
//! `.build/debug` or `.build/release` in the root package: `<name>` for a program,
//! `lib<name>.rlib` plus its interface `lib<name>.rustyswiftmodule` for a library. Dependencies are
//! built first, into the same directory, so `-L dependency=.build/<profile>` finds every
//! library of the graph.
//!
//! The manifest is read by a small reader for the subset of TOML above (the CLI has no
//! dependencies): `[section]` headers, `key = "string"`, `key = 123` and
//! `key = { key = "string", … }`.
//!
//! `[async] threads` is the root package's: every module of the build (its dependencies too) is
//! compiled for the threaded executor, since a library and its client must link the same runtime.
//! `rustyswift build|run|test --threads N` overrides it.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "rustyswift.toml";

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Bin,
    Lib,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub dir: PathBuf,
    /// the module's source directory: `src/`, `[package] path`, or a target's `path`
    pub src: PathBuf,
    pub name: String,
    pub kind: Kind,
    /// rustyswift packages: name → where it comes from
    pub deps: Vec<(String, Source)>,
    /// a Cargo package for `--deps`
    pub cargo: Option<PathBuf>,
    /// `[async] threads`: the threaded executor's worker count (`0`: one per CPU)
    pub threads: Option<usize>,
}

/// Where a dependency comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// `{ path = "../Geometry" }`: the directory
    Path(PathBuf),
    /// `{ git = "…", tag | branch | rev = "…" }` (`git.rs`)
    Git(crate::git::GitSource),
    /// another module of the same package (`[targets]`)
    Target(std::rc::Rc<Manifest>),
}

pub(crate) type Table = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Debug, Clone)]
pub(crate) enum Value {
    Str(String),
    Int(i64),
    Inline(BTreeMap<String, String>),
}

fn parse_string(s: &str) -> Option<(String, &str)> {
    let rest = s.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, &rest[i + 1..])),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    None
}

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '#' if !in_str => return &line[..i],
            _ => {}
        }
    }
    line
}

pub(crate) fn parse_toml(text: &str, file: &Path) -> Result<Table, String> {
    let mut table = Table::new();
    let mut section = String::new();
    for (n, raw) in text.lines().enumerate() {
        let err = |m: &str| format!("{}:{}: {m}", file.display(), n + 1);
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            section = name.strip_suffix(']').ok_or_else(|| err("expected `]`"))?.trim().to_string();
            table.entry(section.clone()).or_default();
            continue;
        }
        let (key, value) = line.split_once('=').ok_or_else(|| err("expected `key = value`"))?;
        let key = key.trim().trim_matches('"').to_string();
        let value = value.trim();
        let v = if value.starts_with('"') {
            let (s, rest) = parse_string(value).ok_or_else(|| err("unterminated string"))?;
            if !rest.trim().is_empty() {
                return Err(err("unexpected text after the string"));
            }
            Value::Str(s)
        } else if let Some(body) = value.strip_prefix('{') {
            let body = body.strip_suffix('}').ok_or_else(|| err("expected `}` (an inline table must fit on one line)"))?;
            let mut map = BTreeMap::new();
            let mut rest = body.trim();
            while !rest.is_empty() {
                let (k, r) = rest.split_once('=').ok_or_else(|| err("expected `key = \"value\"` in the inline table"))?;
                let (s, r) = parse_string(r.trim()).ok_or_else(|| err("expected a string value in the inline table"))?;
                map.insert(k.trim().to_string(), s);
                rest = r.trim().strip_prefix(',').unwrap_or(r).trim();
            }
            Value::Inline(map)
        } else if let Ok(n) = value.parse::<i64>() {
            Value::Int(n)
        } else {
            return Err(err("expected a string (`\"…\"`), a number or an inline table (`{ … }`)"));
        };
        table.entry(section.clone()).or_default().insert(key, v);
    }
    Ok(table)
}

pub(crate) fn is_module_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

impl Manifest {
    pub fn load(dir: &Path) -> Result<Manifest, String> {
        let file = dir.join(MANIFEST);
        let text = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        let t = parse_toml(&text, &file)?;
        let get = |sec: &str, key: &str| match t.get(sec).and_then(|s| s.get(key)) {
            Some(Value::Str(s)) => Ok(Some(s.clone())),
            None => Ok(None),
            Some(_) => Err(format!("{}: `{key}` in [{sec}] must be a string", file.display())),
        };
        let name = get("package", "name")?.ok_or_else(|| format!("{}: [package] needs a `name`", file.display()))?;
        if !is_module_name(&name) {
            return Err(format!("{}: the package name `{name}` must be a module name (letters, digits and `_`)", file.display()));
        }
        let kind = match get("package", "type")?.as_deref() {
            None | Some("bin") => Kind::Bin,
            Some("lib") => Kind::Lib,
            Some(other) => return Err(format!("{}: `type` must be \"bin\" or \"lib\", not \"{other}\"", file.display())),
        };
        let mut deps = vec![];
        for (dname, v) in t.get("dependencies").into_iter().flatten() {
            // (the name becomes a path component of the checkout)
            if !is_module_name(dname) {
                return Err(format!("{}: the dependency name `{dname}` must be a module name (letters, digits and `_`)", file.display()));
            }
            let Value::Inline(m) = v else {
                return Err(format!("{}: dependency `{dname}` must be `{{ path = \"…\" }}` or `{{ git = \"…\", tag = \"…\" }}`", file.display()));
            };
            for k in m.keys() {
                if !matches!(k.as_str(), "path" | "git" | "tag" | "branch" | "rev" | "version") {
                    return Err(format!("{}: dependency `{dname}`: unknown key `{k}` (expected `path`, or `git` with `version`, `tag`, `branch` or `rev`)", file.display()));
                }
            }
            let src = match (m.get("path"), m.get("git")) {
                (Some(path), None) => {
                    if let Some(k) = ["tag", "branch", "rev", "version"].into_iter().find(|k| m.contains_key(*k)) {
                        return Err(format!("{}: dependency `{dname}`: `{k}` needs a `git` dependency; a `path` dependency builds the directory as it is", file.display()));
                    }
                    let d = dir.join(path);
                    Source::Path(d.canonicalize().unwrap_or(d))
                }
                (None, Some(url)) => {
                    use crate::git::Reference;
                    if url.starts_with('-') {
                        return Err(format!("{}: dependency `{dname}`: the git URL `{url}` must not start with `-`", file.display()));
                    }
                    if crate::git::has_credentials(url) {
                        return Err(format!(
                            "{}: dependency `{dname}`: the git URL holds credentials, which would be printed and written to the lock file; remove them and let git supply them (a credential helper or an SSH key)",
                            file.display()
                        ));
                    }
                    let refs: Vec<Reference> = [
                        m.get("tag").map(|t| Reference::Tag(t.clone())),
                        m.get("branch").map(|b| Reference::Branch(b.clone())),
                        m.get("rev").map(|r| Reference::Rev(r.clone())),
                        m.get("version").map(|v| Reference::Version(v.clone())),
                    ]
                    .into_iter()
                    .flatten()
                    .collect();
                    if refs.len() > 1 {
                        return Err(format!("{}: dependency `{dname}`: give only one of `version`, `tag`, `branch` and `rev`", file.display()));
                    }
                    Source::Git(crate::git::GitSource { url: url.clone(), reference: refs.into_iter().next().unwrap_or(Reference::Head) })
                }
                (Some(_), Some(_)) => return Err(format!("{}: dependency `{dname}` has both `path` and `git`", file.display())),
                (None, None) => return Err(format!("{}: dependency `{dname}` needs a `path` or a `git`", file.display())),
            };
            deps.push((dname.clone(), src));
        }
        let cargo = get("rust", "deps")?.map(|p| dir.join(p));
        let threads = match t.get("async").and_then(|a| a.get("threads")) {
            None => None,
            Some(Value::Int(n)) if *n > 0 => Some(*n as usize),
            Some(Value::Str(s)) if s == "auto" => Some(0),
            Some(_) => return Err(format!("{}: `threads` in [async] must be a positive number of worker threads or \"auto\"", file.display())),
        };
        for k in t.get("async").into_iter().flat_map(|p| p.keys()) {
            if k != "threads" {
                return Err(format!("{}: unknown key `{k}` in [async] (expected `threads`)", file.display()));
            }
        }
        for sec in t.keys() {
            if !matches!(sec.as_str(), "" | "package" | "dependencies" | "rust" | "targets" | "async") {
                return Err(format!("{}: unknown section [{sec}]", file.display()));
            }
        }
        for k in t.get("package").into_iter().flat_map(|p| p.keys()) {
            if !matches!(k.as_str(), "name" | "type" | "path") {
                return Err(format!("{}: unknown key `{k}` in [package] (expected `name`, `type` or `path`)", file.display()));
            }
        }
        let src = dir.join(get("package", "path")?.unwrap_or_else(|| "src".into()));
        let targets = Self::targets(&t, dir, &file, &name, &deps, &cargo)?;
        // every two modules' source directories (the package's and its targets'), resolved
        // through links where they exist
        let abs = |p: &Path| norm(&std::env::current_dir().map(|c| c.join(p)).unwrap_or_else(|_| p.to_path_buf()));
        let real_dir = dir.canonicalize().unwrap_or_else(|_| abs(dir));
        // (a path that does not exist yet keeps its place under the package directory)
        let real = |p: &Path| match p.canonicalize() {
            Ok(r) => r,
            Err(_) => match abs(p).strip_prefix(abs(dir)) {
                Ok(rest) => real_dir.join(rest),
                Err(_) => abs(p),
            },
        };
        let mut modules: Vec<(&str, &Path)> = vec![(name.as_str(), src.as_path())];
        modules.extend(targets.iter().map(|tm| (tm.name.as_str(), tm.src.as_path())));
        // (an editor finds a file's package by looking up from the file)
        for (n, p) in &modules {
            if !real(p).starts_with(&real_dir) {
                return Err(format!("{}: the sources of `{n}` ({}) are outside the package directory; a module's sources must be inside it", file.display(), p.display()));
            }
        }
        for (i, (n1, p1)) in modules.iter().enumerate() {
            for (n2, p2) in &modules[i + 1..] {
                let (a, b) = (real(p1), real(p2));
                if a.starts_with(&b) || b.starts_with(&a) {
                    let hint = if *n1 == name { format!(" (`[package] path` moves `{name}`'s)") } else { String::new() };
                    return Err(format!(
                        "{}: the sources of `{n2}` ({}) and `{n1}` ({}) overlap; give each module its own directory{hint}",
                        file.display(),
                        p2.display(),
                        p1.display()
                    ));
                }
            }
        }
        // the package's own module can import each of its targets
        deps.extend(targets.into_iter().map(|tm| (tm.name.clone(), Source::Target(tm))));
        Ok(Manifest { dir: dir.to_path_buf(), src, name, kind, deps, cargo, threads })
    }

    /// The modules of `[targets]`: libraries with their own source directories, each able to
    /// import the package's dependencies and the targets its `deps` names. Returned in
    /// dependency order.
    fn targets(
        t: &Table,
        dir: &Path,
        file: &Path,
        pkg: &str,
        pkg_deps: &[(String, Source)],
        cargo: &Option<PathBuf>,
    ) -> Result<Vec<std::rc::Rc<Manifest>>, String> {
        let Some(sec) = t.get("targets") else { return Ok(vec![]) };
        let mut decl: BTreeMap<&str, (PathBuf, Vec<String>)> = BTreeMap::new();
        for (tname, v) in sec {
            let Value::Inline(m) = v else {
                return Err(format!("{}: target `{tname}` must be `{{ path = \"…\", deps = \"A B\" }}`", file.display()));
            };
            for k in m.keys() {
                if !matches!(k.as_str(), "path" | "deps") {
                    return Err(format!("{}: target `{tname}`: unknown key `{k}` (expected `path` or `deps`)", file.display()));
                }
            }
            if !is_module_name(tname) {
                return Err(format!("{}: the target name `{tname}` must be a module name (letters, digits and `_`)", file.display()));
            }
            if tname == pkg || pkg_deps.iter().any(|(d, _)| d == tname) {
                return Err(format!("{}: the target name `{tname}` is already the name of the package or a dependency", file.display()));
            }
            let path = dir.join(m.get("path").map(String::as_str).unwrap_or(tname));
            let tdeps: Vec<String> =
                m.get("deps").map(|d| d.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default();
            for d in &tdeps {
                if !sec.contains_key(d) {
                    return Err(format!("{}: target `{tname}` depends on `{d}`, which is not a target of this package", file.display()));
                }
            }
            decl.insert(tname, (path, tdeps));
        }
        // depth-first, dependencies first, with cycle detection
        let mut built: BTreeMap<&str, std::rc::Rc<Manifest>> = BTreeMap::new();
        let mut order = vec![];
        fn go<'a>(
            n: &'a str,
            decl: &'a BTreeMap<&'a str, (PathBuf, Vec<String>)>,
            built: &mut BTreeMap<&'a str, std::rc::Rc<Manifest>>,
            order: &mut Vec<std::rc::Rc<Manifest>>,
            stack: &mut Vec<&'a str>,
            mk: &dyn Fn(&str, &Path, Vec<(String, Source)>) -> Manifest,
        ) -> Result<(), String> {
            if built.contains_key(n) {
                return Ok(());
            }
            if stack.contains(&n) {
                return Err(format!("the targets depend on each other in a cycle through `{n}`"));
            }
            stack.push(n);
            let (path, tdeps) = &decl[n];
            let mut deps = vec![];
            for d in tdeps {
                let (k, _) = decl.get_key_value(d.as_str()).unwrap();
                go(k, decl, built, order, stack, mk)?;
                deps.push((d.clone(), Source::Target(built[k].clone())));
            }
            stack.pop();
            let m = std::rc::Rc::new(mk(n, path, deps));
            built.insert(n, m.clone());
            order.push(m);
            Ok(())
        }
        let mk = |n: &str, path: &Path, tdeps: Vec<(String, Source)>| {
            let mut deps = pkg_deps.to_vec();
            deps.extend(tdeps);
            Manifest { dir: dir.to_path_buf(), src: path.to_path_buf(), name: n.to_string(), kind: Kind::Lib, deps, cargo: cargo.clone(), threads: None }
        };
        for n in decl.keys() {
            go(n, &decl, &mut built, &mut order, &mut vec![], &mk).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        Ok(order)
    }

    /// Where the module is, for messages: the package directory, or a module's own directory
    /// when it is not the package's `src/`
    pub fn location(&self) -> &Path {
        if self.src == self.dir.join("src") { &self.dir } else { &self.src }
    }

    pub fn sources(&self) -> Result<Vec<PathBuf>, String> {
        let src = &self.src;
        let mut out = vec![];
        collect(src, &mut out).map_err(|e| format!("cannot read {}: {e}", src.display()))?;
        if out.is_empty() {
            return Err(format!("no `.swift` files in {}", src.display()));
        }
        Ok(out)
    }

    pub fn tests(&self) -> Vec<PathBuf> {
        let mut out = vec![];
        let _ = collect(&self.dir.join("tests"), &mut out);
        out
    }
}

/// `path` without `.` and `..` components (it need not exist)
fn norm(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for e in entries {
        if e.is_dir() {
            collect(&e, out)?;
        } else if e.extension().is_some_and(|x| x == "swift") {
            out.push(e);
        }
    }
    Ok(())
}

/// Find the package: `--package-path`, else the current directory or one of its parents.
pub fn find(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(p.to_path_buf());
    }
    let mut dir = std::env::current_dir().ok()?;
    loop {
        if dir.join(MANIFEST).is_file() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// One package to compile, in dependency order.
pub struct Step {
    pub manifest: Manifest,
    /// the compiled output
    pub out: PathBuf,
    /// rustyswiftc flags: `--crate-type`, `--crate-name`, `--extern` for its direct dependencies
    pub flags: Vec<OsString>,
    /// the files whose change makes the output stale
    pub inputs: Vec<PathBuf>,
    /// the steps of its direct dependencies (indices into the plan; always earlier steps)
    pub deps: Vec<usize>,
}

pub fn build_dir(root: &Path, release: bool) -> PathBuf {
    root.join(".build").join(if release { "release" } else { "debug" })
}

pub fn lib_file(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("lib{name}.rlib"))
}

/// The packages to build (dependencies first). `cargo_flags` builds a Cargo `--deps` package.
pub fn plan(
    root: &Manifest,
    release: bool,
    cargo_flags: &mut dyn FnMut(&Path) -> Result<Vec<OsString>, String>,
) -> Result<Vec<Step>, String> {
    let out_dir = build_dir(&root.dir, release);
    let mut steps: Vec<Step> = vec![];
    let mut done: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<PathBuf> = vec![];
    let mut git = crate::git::Resolver::new(&root.dir)?;
    // two packages' version requirements on one git dependency merge into one, which can change
    // a commit an earlier part of the graph used: plan again until nothing changes
    for _ in 0..16 {
        git.begin_pass();
        steps.clear();
        done.clear();
        visit(root, &out_dir, cargo_flags, &mut git, &mut steps, &mut done, &mut stack)?;
        if !git.restart {
            break;
        }
    }
    git.finish()?;
    // the root's executor, for every module: they all link one runtime
    if let Some(n) = root.threads {
        for s in &mut steps {
            s.flags.push("--threads".into());
            s.flags.push(threads_arg(n).into());
        }
    }
    Ok(steps)
}

/// `--threads`' value for a worker count (`0`: `auto`).
pub fn threads_arg(n: usize) -> String {
    if n == 0 { "auto".into() } else { n.to_string() }
}

/// `--threads N` (`auto`) on the command line of `build`, `run` and `test`.
pub fn parse_threads(v: Option<&std::ffi::OsStr>) -> Result<usize, String> {
    match v.and_then(|v| v.to_str()) {
        Some("auto") => Ok(0),
        Some(v) => match v.parse::<usize>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err(format!("`--threads` takes a positive number of worker threads or `auto`, not `{v}`")),
        },
        None => Err("`--threads` needs a number of worker threads (or `auto`)".into()),
    }
}

fn visit(
    m: &Manifest,
    out_dir: &Path,
    cargo_flags: &mut dyn FnMut(&Path) -> Result<Vec<OsString>, String>,
    git: &mut crate::git::Resolver,
    steps: &mut Vec<Step>,
    done: &mut HashSet<PathBuf>,
    stack: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let key = m.src.canonicalize().unwrap_or_else(|_| norm(&m.src));
    if done.contains(&key) {
        return Ok(());
    }
    if stack.contains(&key) {
        return Err(format!("the package dependencies form a cycle through `{}`", m.name));
    }
    stack.push(key.clone());
    let mut flags: Vec<OsString> = vec![];
    let mut inputs = m.sources()?;
    inputs.push(m.dir.join(MANIFEST));
    let mut deps = vec![];
    for (name, src) in &m.deps {
        let dm = match src {
            Source::Target(t) => (**t).clone(),
            Source::Path(_) | Source::Git(_) => {
                let dir = match src {
                    Source::Git(g) => git.resolve(name, g, &m.dir).map_err(|e| format!("dependency `{name}`: {e}"))?,
                    Source::Path(d) => d.clone(),
                    Source::Target(t) => t.src.clone(),
                };
                let dm = Manifest::load(&dir).map_err(|e| format!("dependency `{name}`: {e}"))?;
                if dm.kind != Kind::Lib {
                    return Err(format!("dependency `{name}` ({}) is not a library; set `type = \"lib\"` in its {MANIFEST}", dir.display()));
                }
                if dm.name != *name {
                    return Err(format!("dependency `{name}` ({}) is named `{}` in its {MANIFEST}", dir.display(), dm.name));
                }
                dm
            }
        };
        visit(&dm, out_dir, cargo_flags, git, steps, done, stack)?;
        let lib = lib_file(out_dir, name);
        if let Some(i) = steps.iter().position(|s| s.out == lib) {
            deps.push(i);
        }
        flags.push("--extern".into());
        flags.push(format!("{name}={}", lib.display()).into());
        inputs.push(lib);
    }
    // a dependency's own Cargo crates must be found too (as `-L dependency=…`)
    for s in steps.iter() {
        for w in s.flags.windows(2) {
            if w[0] == "-L" && !flags.windows(2).any(|f| f[0] == "-L" && f[1] == w[1]) {
                flags.extend([w[0].clone(), w[1].clone()]);
            }
        }
    }
    if let Some(c) = &m.cargo {
        flags.extend(cargo_flags(c)?);
    }
    flags.push("-L".into());
    flags.push(format!("dependency={}", out_dir.display()).into());
    flags.push("--crate-name".into());
    flags.push(m.name.clone().into());
    let out = match m.kind {
        Kind::Lib => {
            flags.push("--crate-type".into());
            flags.push("lib".into());
            lib_file(out_dir, &m.name)
        }
        Kind::Bin => out_dir.join(format!("{}{}", m.name, std::env::consts::EXE_SUFFIX)),
    };
    stack.pop();
    // (a pass that will be planned again can see two commits of one git dependency)
    if !git.restart
        && let Some(other) = steps.iter().find(|s| s.out == out)
    {
        return Err(format!(
            "two modules are named `{}`: {} and {}; a build can hold only one module of each name",
            m.name,
            other.manifest.src.display(),
            m.src.display()
        ));
    }
    done.insert(key);
    steps.push(Step { manifest: m.clone(), out, flags, inputs, deps });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_manifest_subset() {
        let t = parse_toml(
            "# a package\n[package]\nname = \"App\" # trailing\ntype = \"bin\"\n\n[dependencies]\nGeo = { path = \"../Geo\" }\n[rust]\ndeps = \"rust-deps\"\n",
            Path::new("rustyswift.toml"),
        )
        .unwrap();
        assert!(matches!(t["package"]["name"], Value::Str(ref s) if s == "App"));
        assert!(matches!(t["dependencies"]["Geo"], Value::Inline(ref m) if m["path"] == "../Geo"));
        assert!(matches!(t["rust"]["deps"], Value::Str(ref s) if s == "rust-deps"));
    }

    #[test]
    fn reads_the_async_section() {
        let dir = std::env::temp_dir().join(format!("rustyswift-async-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let load = |text: &str| {
            std::fs::write(dir.join(MANIFEST), text).unwrap();
            Manifest::load(&dir)
        };
        assert_eq!(load("[package]\nname = \"App\"\n").unwrap().threads, None);
        assert_eq!(load("[package]\nname = \"App\"\n[async]\nthreads = 4\n").unwrap().threads, Some(4));
        assert_eq!(load("[package]\nname = \"App\"\n[async]\nthreads = \"auto\"\n").unwrap().threads, Some(0));
        assert!(load("[package]\nname = \"App\"\n[async]\nthreads = 0\n").is_err());
        assert!(load("[package]\nname = \"App\"\n[async]\nworkers = 2\n").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_other_toml() {
        assert!(parse_toml("[package]\nname = App\n", Path::new("t")).is_err());
        assert!(parse_toml("[package\n", Path::new("t")).is_err());
        assert!(parse_toml("x = { path = \"a\"\n", Path::new("t")).is_err());
    }
}
