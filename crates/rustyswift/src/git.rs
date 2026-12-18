//! Git dependencies and the lock file.
//!
//! ```toml
//! [dependencies]
//! Json = { git = "https://github.com/acme/json.git", tag = "v1.2.0" }
//! Log  = { git = "https://github.com/acme/log.git", branch = "main" }
//! Util = { git = "../util", rev = "4f1c2a…" }   # a commit; a local repository works too
//! ```
//!
//! The first build resolves each git dependency to a commit and records it in
//! `rustyswift.lock`, next to the root package's manifest. Later builds use the recorded commit
//! (even when the branch moves), so a build is reproducible; `rustyswift update` resolves the
//! dependencies again. A dependency whose `git` or reference changes in a manifest is resolved
//! again on the next build. `--locked` makes a build fail instead of changing the lock file.
//!
//! Each commit is checked out once into the cache (`<cache>/git/checkouts/<name>-<url hash>/<commit>`),
//! shared by every package on the machine; a build with every commit already checked out needs
//! no network.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};

pub const LOCK: &str = "rustyswift.lock";

/// How the lock file may change: [`set_mode`] from the command line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// resolve what the lock file does not cover, and record it
    Normal,
    /// `--locked`: the lock file must already cover every git dependency
    Locked,
    /// `rustyswift update`: resolve every git dependency again
    Update,
}

static MODE: AtomicU8 = AtomicU8::new(0);

pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Ordering::Relaxed);
}

fn mode() -> Mode {
    match MODE.load(Ordering::Relaxed) {
        1 => Mode::Locked,
        2 => Mode::Update,
        _ => Mode::Normal,
    }
}

/// What a git dependency asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reference {
    Tag(String),
    Branch(String),
    Rev(String),
    /// the repository's default branch
    Head,
}

impl Reference {
    /// As recorded in the lock file (`tag=v1.0`), to notice a changed manifest.
    fn key(&self) -> String {
        match self {
            Reference::Tag(t) => format!("tag={t}"),
            Reference::Branch(b) => format!("branch={b}"),
            Reference::Rev(r) => format!("rev={r}"),
            Reference::Head => "head".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitSource {
    pub url: String,
    pub reference: Reference,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Locked {
    url: String,
    reference: String,
    rev: String,
}

/// Resolves git dependencies for one build plan, and keeps its lock file.
pub struct Resolver {
    lock_path: PathBuf,
    old: BTreeMap<String, Locked>,
    new: BTreeMap<String, Locked>,
    mode: Mode,
}

impl Resolver {
    pub fn new(root: &Path) -> Result<Resolver, String> {
        let lock_path = root.join(LOCK);
        let old = match std::fs::read_to_string(&lock_path) {
            Ok(text) => parse_lock(&text, &lock_path)?,
            Err(_) => BTreeMap::new(),
        };
        Ok(Resolver { lock_path, old, new: BTreeMap::new(), mode: mode() })
    }

    /// The checkout of dependency `name` from `src` (`base`: the manifest's directory, for a
    /// relative `git` path).
    pub fn resolve(&mut self, name: &str, src: &GitSource, base: &Path) -> Result<PathBuf, String> {
        let url = normalize_url(&src.url, base);
        let reference = src.reference.key();
        if let Some(prev) = self.new.get(name) {
            if prev.url != url {
                return Err(format!("two packages depend on `{name}` from different repositories: {} and {url}", prev.url));
            }
            return checkout(name, &url, &prev.rev);
        }
        let locked = self.old.get(name).filter(|l| l.url == url && l.reference == reference && self.mode != Mode::Update).cloned();
        let rev = match locked {
            Some(l) => l.rev,
            None if self.mode == Mode::Locked => {
                return Err(format!("{} needs an update for `{name}` ({url} {reference}), and `--locked` was given", self.lock_path.display()));
            }
            None => {
                eprintln!("    Updating {name} ({url} {reference})");
                resolve_rev(&url, &src.reference)?
            }
        };
        self.new.insert(name.to_string(), Locked { url: url.clone(), reference, rev: rev.clone() });
        checkout(name, &url, &rev)
    }

    /// Write the lock file if the resolution differs from it (entries no longer used are dropped).
    pub fn finish(self) -> Result<(), String> {
        if self.new == self.old {
            return Ok(());
        }
        if self.new.is_empty() && !self.lock_path.exists() {
            return Ok(());
        }
        if self.mode == Mode::Locked {
            return Err(format!("{} is out of date, and `--locked` was given", self.lock_path.display()));
        }
        let mut text = String::from("# Written by rustyswift: the commit of each git dependency. Commit this file.\n[git]\n");
        for (name, l) in &self.new {
            text.push_str(&format!("{name} = {{ git = {}, ref = {}, rev = {} }}\n", quote(&l.url), quote(&l.reference), quote(&l.rev)));
        }
        std::fs::write(&self.lock_path, text).map_err(|e| format!("cannot write {}: {e}", self.lock_path.display()))
    }
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn parse_lock(text: &str, path: &Path) -> Result<BTreeMap<String, Locked>, String> {
    let t = crate::package::parse_toml(text, path)?;
    let mut out = BTreeMap::new();
    for (name, v) in t.get("git").into_iter().flatten() {
        let crate::package::Value::Inline(m) = v else {
            return Err(format!("{}: `{name}` must be an inline table", path.display()));
        };
        let field = |k: &str| m.get(k).cloned().ok_or_else(|| format!("{}: `{name}` needs `{k}`", path.display()));
        out.insert(name.clone(), Locked { url: field("git")?, reference: field("ref")?, rev: field("rev")? });
    }
    Ok(out)
}

/// A relative local path is relative to the manifest that names it; it is recorded absolute.
fn normalize_url(url: &str, base: &Path) -> String {
    let remote = url.contains("://") || url.starts_with("git@") || url.contains(':') && !url.starts_with('.') && !url.starts_with('/');
    if remote {
        return url.to_string();
    }
    let p = base.join(url);
    p.canonicalize().unwrap_or(p).display().to_string()
}

fn git(args: &[&str], dir: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new("git");
    if let Some(d) = dir {
        cmd.arg("-C").arg(d);
    }
    cmd.args(args).stdin(Stdio::null()).env("GIT_TERMINAL_PROMPT", "0");
    let out = cmd.output().map_err(|e| format!("cannot run git (is it installed?): {e}"))?;
    if !out.status.success() {
        return Err(format!("`git {}` failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn is_full_sha(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// The commit `reference` names in the repository at `url`.
fn resolve_rev(url: &str, reference: &Reference) -> Result<String, String> {
    let want = match reference {
        Reference::Rev(r) if is_full_sha(r) => return Ok(r.to_lowercase()),
        Reference::Rev(r) => {
            // an abbreviated commit: only a clone can expand it
            let dir = db(url)?;
            return git(&["rev-parse", "--verify", &format!("{r}^{{commit}}")], Some(&dir)).map_err(|_| format!("no commit `{r}` in {url}"));
        }
        Reference::Tag(t) => vec![format!("refs/tags/{t}^{{}}"), format!("refs/tags/{t}")],
        Reference::Branch(b) => vec![format!("refs/heads/{b}")],
        Reference::Head => vec!["HEAD".to_string()],
    };
    let listing = git(&["ls-remote", url], None)?;
    for w in &want {
        for line in listing.lines() {
            if let Some((sha, r)) = line.split_once('\t')
                && r == w
            {
                return Ok(sha.to_string());
            }
        }
    }
    Err(format!("{url} has no {}", reference.key().replace('=', " ")))
}

fn url_hash(url: &str) -> String {
    // FNV-1a: stable across Rust versions, unlike `DefaultHasher`
    let mut h: u64 = 0xcbf29ce484222325;
    for b in url.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// A bare clone of `url` in the cache, fetched up to date: commits are checked out from it.
fn db(url: &str) -> Result<PathBuf, String> {
    let dir = crate::cache_dir().join("git").join("db").join(url_hash(url));
    if dir.join("HEAD").is_file() {
        git(&["fetch", "--quiet", "--force", "--tags", url, "+refs/heads/*:refs/heads/*"], Some(&dir))?;
    } else {
        let parent = dir.parent().ok_or("bad cache directory")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        let tmp = parent.join(format!("{}.tmp{}", url_hash(url), std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        git(&["clone", "--quiet", "--bare", url, &tmp.display().to_string()], None)?;
        if std::fs::rename(&tmp, &dir).is_err() {
            let _ = std::fs::remove_dir_all(&tmp); // another build won the race
        }
    }
    Ok(dir)
}

/// The checkout of commit `rev` of `url` (made once, then reused).
fn checkout(name: &str, url: &str, rev: &str) -> Result<PathBuf, String> {
    let dir = crate::cache_dir().join("git").join("checkouts").join(format!("{name}-{}", url_hash(url))).join(rev);
    if dir.join(".rustyswift-ok").is_file() {
        return Ok(dir);
    }
    let db = db(url)?;
    if git(&["cat-file", "-e", &format!("{rev}^{{commit}}")], Some(&db)).is_err() {
        return Err(format!("commit {rev} of `{name}` is not in {url}; run `rustyswift update`"));
    }
    let parent = dir.parent().ok_or("bad cache directory")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    let tmp = parent.join(format!("{rev}.tmp{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    git(&["clone", "--quiet", "--no-checkout", &db.display().to_string(), &tmp.display().to_string()], None)?;
    git(&["checkout", "--quiet", "--detach", rev], Some(&tmp))?;
    let _ = std::fs::write(tmp.join(".rustyswift-ok"), "");
    if std::fs::rename(&tmp, &dir).is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_its_own_lock_file() {
        let text = "[git]\nJson = { git = \"https://x/json.git\", ref = \"tag=v1\", rev = \"abc\" }\n";
        let l = parse_lock(text, Path::new("rustyswift.lock")).unwrap();
        assert_eq!(l["Json"], Locked { url: "https://x/json.git".into(), reference: "tag=v1".into(), rev: "abc".into() });
    }

    #[test]
    fn local_paths_are_made_absolute() {
        assert_eq!(normalize_url("https://github.com/a/b.git", Path::new("/x")), "https://github.com/a/b.git");
        assert_eq!(normalize_url("git@github.com:a/b.git", Path::new("/x")), "git@github.com:a/b.git");
        assert_eq!(normalize_url("../repo", Path::new("/nonexistent/app")), "/nonexistent/app/../repo");
    }
}
