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
//! ```
//!
//! The module is every `.swift` file under `src/`; test programs live in `tests/`. Builds go to
//! `.build/debug` or `.build/release` in the root package: `<name>` for a program,
//! `lib<name>.rlib` plus its interface `lib<name>.rustyswiftmodule` for a library. Dependencies are
//! built first, into the same directory, so `-L dependency=.build/<profile>` finds every
//! library of the graph.
//!
//! The manifest is read by a small reader for the subset of TOML above (the CLI has no
//! dependencies): `[section]` headers, `key = "string"` and `key = { key = "string", … }`.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "rustyswift.toml";

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Bin,
    Lib,
}

#[derive(Debug, Clone)]
pub struct Manifest {
    pub dir: PathBuf,
    pub name: String,
    pub kind: Kind,
    /// rustyswift packages: name → directory
    pub deps: Vec<(String, PathBuf)>,
    /// a Cargo package for `--deps`
    pub cargo: Option<PathBuf>,
}

type Table = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Debug, Clone)]
enum Value {
    Str(String),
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

fn parse_toml(text: &str, file: &Path) -> Result<Table, String> {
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
        } else {
            return Err(err("expected a string (`\"…\"`) or an inline table (`{ … }`)"));
        };
        table.entry(section.clone()).or_default().insert(key, v);
    }
    Ok(table)
}

fn is_module_name(s: &str) -> bool {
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
            let Value::Inline(m) = v else {
                return Err(format!("{}: dependency `{dname}` must be `{{ path = \"…\" }}`", file.display()));
            };
            let path = m.get("path").ok_or_else(|| format!("{}: dependency `{dname}` needs a `path`", file.display()))?;
            let d = dir.join(path);
            deps.push((dname.clone(), d.canonicalize().unwrap_or(d)));
        }
        let cargo = get("rust", "deps")?.map(|p| dir.join(p));
        for sec in t.keys() {
            if !matches!(sec.as_str(), "" | "package" | "dependencies" | "rust") {
                return Err(format!("{}: unknown section [{sec}]", file.display()));
            }
        }
        Ok(Manifest { dir: dir.to_path_buf(), name, kind, deps, cargo })
    }

    pub fn sources(&self) -> Result<Vec<PathBuf>, String> {
        let src = self.dir.join("src");
        let mut out = vec![];
        collect(&src, &mut out).map_err(|e| format!("cannot read {}: {e}", src.display()))?;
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
    visit(root, &out_dir, cargo_flags, &mut steps, &mut done, &mut stack)?;
    Ok(steps)
}

fn visit(
    m: &Manifest,
    out_dir: &Path,
    cargo_flags: &mut dyn FnMut(&Path) -> Result<Vec<OsString>, String>,
    steps: &mut Vec<Step>,
    done: &mut HashSet<PathBuf>,
    stack: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let key = m.dir.canonicalize().unwrap_or_else(|_| m.dir.clone());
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
    for (name, dir) in &m.deps {
        let dm = Manifest::load(dir).map_err(|e| format!("dependency `{name}`: {e}"))?;
        if dm.kind != Kind::Lib {
            return Err(format!("dependency `{name}` ({}) is not a library; set `type = \"lib\"` in its {MANIFEST}", dir.display()));
        }
        if dm.name != *name {
            return Err(format!("dependency `{name}` ({}) is named `{}` in its {MANIFEST}", dir.display(), dm.name));
        }
        visit(&dm, out_dir, cargo_flags, steps, done, stack)?;
        let lib = lib_file(out_dir, name);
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
    done.insert(key);
    steps.push(Step { manifest: m.clone(), out, flags, inputs });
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
    fn rejects_other_toml() {
        assert!(parse_toml("[package]\nname = App\n", Path::new("t")).is_err());
        assert!(parse_toml("[package\n", Path::new("t")).is_err());
        assert!(parse_toml("x = { path = \"a\"\n", Path::new("t")).is_err());
    }
}
