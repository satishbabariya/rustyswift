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
    /// `version = "^1.2"`: the newest tag (`v1.4.0`, `1.4.0`) the requirement allows
    Version(String),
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
            Reference::Version(v) => format!("version={v}"),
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
    /// version requirements merged from several packages: kept across passes
    pins: BTreeMap<String, Locked>,
    /// a pin changed: the plan must be made again with it (`package::plan`)
    pub restart: bool,
}

/// The version requirements of a `version=…` reference key, one per comma-separated part.
/// The requirements of a `version=` key: one per package that asked, separated by `;`
/// (`version=^1.2; >=1.0, <3`), each kept whole so that its own pre-release rule applies.
fn version_parts(key: &str) -> Option<Vec<String>> {
    Some(key.strip_prefix("version=")?.split(';').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect())
}

/// Does a resolution for reference `have` also satisfy reference `want`?
/// `have` may list several references that name its commit, separated by ` | `
/// (`tag=v1 | tag=v1.0`): two packages that asked for the same commit differently.
fn covers(have: &str, want: &str) -> bool {
    have.split(" | ").any(|have| have == want || matches!((version_parts(have), version_parts(want)), (Some(h), Some(w)) if w.iter().all(|p| h.contains(p))))
}

impl Resolver {
    pub fn new(root: &Path) -> Result<Resolver, String> {
        let lock_path = root.join(LOCK);
        let old = match std::fs::read_to_string(&lock_path) {
            Ok(text) => parse_lock(&text, &lock_path)?,
            Err(_) => BTreeMap::new(),
        };
        Ok(Resolver { lock_path, old, new: BTreeMap::new(), mode: mode(), pins: BTreeMap::new(), restart: false })
    }

    /// Start a pass over the dependency graph (again, after a `restart`).
    pub fn begin_pass(&mut self) {
        self.new.clear();
        self.restart = false;
    }

    /// The checkout of dependency `name` from `src` (`base`: the manifest's directory, for a
    /// relative `git` path). Two packages that require one dependency by version share the
    /// newest version both allow.
    pub fn resolve(&mut self, name: &str, src: &GitSource, base: &Path) -> Result<PathBuf, String> {
        let url = normalize_url(&src.url, base);
        let reference = src.reference.key();
        if let Some(prev) = self.new.get(name).cloned() {
            if prev.url != url {
                return Err(format!("two packages depend on `{name}` from different repositories: {} and {url}", prev.url));
            }
            if covers(&prev.reference, &reference) {
                return checkout(name, &url, &prev.rev);
            }
            if let (Some(mut parts), Some(more)) = (version_parts(&prev.reference), version_parts(&reference)) {
                for p in more {
                    if !parts.contains(&p) {
                        parts.push(p);
                    }
                }
                let both = parts.join("; ");
                let rev = match self.old.get(name).filter(|l| l.url == url && covers(&l.reference, &format!("version={both}")) && self.mode != Mode::Update) {
                    Some(l) => l.rev.clone(),
                    None if self.mode == Mode::Locked => {
                        return Err(format!("{} needs an update for `{name}` ({url} version {both}), and `--locked` was given", self.lock_path.display()));
                    }
                    None => resolve_rev(&url, &Reference::Version(both.clone()))
                        .map_err(|_| format!("no version of `{name}` satisfies every requirement on it: {both}"))?,
                };
                let pin = Locked { url: url.clone(), reference: format!("version={both}"), rev: rev.clone() };
                self.pins.insert(name.to_string(), pin.clone());
                self.new.insert(name.to_string(), pin);
                self.restart = true;
                return checkout(name, &url, &rev);
            }
            if self.mode == Mode::Locked {
                return Err(format!("{} needs an update for `{name}` ({url} {reference}), and `--locked` was given", self.lock_path.display()));
            }
            let rev = resolve_rev(&url, &src.reference)?;
            if rev != prev.rev {
                return Err(format!("`{name}` is required at {} and at {reference}, which are different commits", prev.reference));
            }
            // both references are recorded, so a `--locked` build needs neither
            let pin = Locked { reference: format!("{} | {reference}", prev.reference), ..prev };
            self.new.insert(name.to_string(), pin);
            return checkout(name, &url, &rev);
        }
        if let Some(pin) = self.pins.get(name).filter(|p| p.url == url && covers(&p.reference, &reference)).cloned() {
            self.new.insert(name.to_string(), pin.clone());
            return checkout(name, &url, &pin.rev);
        }
        let locked = self.old.get(name).filter(|l| l.url == url && covers(&l.reference, &reference) && self.mode != Mode::Update).cloned();
        let (reference, rev) = match locked {
            Some(l) => (l.reference, l.rev),
            None if self.mode == Mode::Locked => {
                return Err(format!("{} needs an update for `{name}` ({url} {reference}), and `--locked` was given", self.lock_path.display()));
            }
            None => {
                eprintln!("    Updating {name} ({url} {reference})");
                let rev = resolve_rev(&url, &src.reference)?;
                (reference, rev)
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
        // written beside it and renamed over it, so a concurrent build reads the old file or the new one
        let tmp = self.lock_path.with_extension(format!("lock.{}.tmp", std::process::id()));
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &self.lock_path)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("cannot write {}: {e}", self.lock_path.display())
        })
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
        // (the name and the commit become path components of the checkout)
        if !crate::package::is_module_name(name) {
            return Err(format!("{}: `{name}` is not a dependency name", path.display()));
        }
        let rev = field("rev")?;
        if !is_full_sha(&rev) {
            return Err(format!("{}: `{name}`: `{rev}` is not a full commit id", path.display()));
        }
        let url = field("git")?;
        // (a URL git would read as an option)
        if url.starts_with('-') {
            return Err(format!("{}: `{name}`: the git URL `{url}` must not start with `-`", path.display()));
        }
        out.insert(name.clone(), Locked { url, reference: field("ref")?, rev });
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

/// Does `url` carry credentials (`https://token@host/…`, `ssh://user:password@host/…`)? An SSH
/// user name alone (`git@host:…`, `ssh://git@host/…`) is not one.
pub fn has_credentials(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let Some((user, _)) = authority.rsplit_once('@') else { return false };
    user.contains(':') || !scheme.eq_ignore_ascii_case("ssh") && !scheme.eq_ignore_ascii_case("git+ssh")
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
        Reference::Version(req) => {
            let req = VersionReq::parse(req)?;
            let listing = git(&["ls-remote", "--tags", "--", url], None)?;
            let mut best: Option<(Version, String)> = None;
            let mut peeled: BTreeMap<String, String> = BTreeMap::new();
            for line in listing.lines() {
                let Some((sha, r)) = line.split_once('\t') else { continue };
                let Some(tag) = r.strip_prefix("refs/tags/") else { continue };
                match tag.strip_suffix("^{}") {
                    Some(t) => {
                        peeled.insert(t.to_string(), sha.to_string());
                    }
                    None => {
                        peeled.entry(tag.to_string()).or_insert_with(|| sha.to_string());
                    }
                }
            }
            for (tag, sha) in peeled {
                if let Some(v) = Version::parse(tag.strip_prefix('v').unwrap_or(&tag))
                    && req.matches(&v)
                    && best.as_ref().is_none_or(|(b, _)| v > *b)
                {
                    best = Some((v, sha));
                }
            }
            return best.map(|(_, sha)| sha).ok_or_else(|| format!("{url} has no tag that matches version `{}`", req.text));
        }
        Reference::Tag(t) => vec![format!("refs/tags/{t}^{{}}"), format!("refs/tags/{t}")],
        Reference::Branch(b) => vec![format!("refs/heads/{b}")],
        Reference::Head => vec!["HEAD".to_string()],
    };
    let listing = git(&["ls-remote", "--", url], None)?;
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
        git(&["fetch", "--quiet", "--force", "--tags", "--", url, "+refs/heads/*:refs/heads/*"], Some(&dir))?;
    } else {
        let parent = dir.parent().ok_or("bad cache directory")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        let tmp = parent.join(format!("{}.tmp{}", url_hash(url), std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        git(&["clone", "--quiet", "--bare", "--", url, &tmp.display().to_string()], None)?;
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
    git(&["clone", "--quiet", "--no-checkout", "--", &db.display().to_string(), &tmp.display().to_string()], None)?;
    git(&["checkout", "--quiet", "--detach", rev], Some(&tmp))?;
    let _ = std::fs::write(tmp.join(".rustyswift-ok"), "");
    if std::fs::rename(&tmp, &dir).is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    Ok(dir)
}

/// A release version: `1.4.2`, `1.4.2-beta.1`; the tags `v1.4.2` and `1.4` count too.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    /// a pre-release sorts before its release (`None`)
    pre: Option<PreRelease>,
}

/// A pre-release's text: dot-separated identifiers, numbers compared as numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PreRelease(String);

impl PartialOrd for PreRelease {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for PreRelease {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        // dot-separated identifiers: numeric ones compare as numbers and sort first
        let (a, b): (Vec<&str>, Vec<&str>) = (self.0.split('.').collect(), o.0.split('.').collect());
        for (x, y) in a.iter().zip(&b) {
            let c = match (x.parse::<u64>(), y.parse::<u64>()) {
                (Ok(m), Ok(n)) => m.cmp(&n),
                (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                _ => x.cmp(y),
            };
            if c != std::cmp::Ordering::Equal {
                return c;
            }
        }
        a.len().cmp(&b.len())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Version {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.major, self.minor, self.patch).cmp(&(o.major, o.minor, o.patch)).then_with(|| match (&self.pre, &o.pre) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(_), None) => std::cmp::Ordering::Less,
            (Some(a), Some(b)) => a.cmp(b),
        })
    }
}

impl Version {
    fn parse(s: &str) -> Option<Version> {
        let s = s.split('+').next()?; // build metadata does not count
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(PreRelease(p.to_string()))),
            None => (s, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().map_or(Some(0), |p| p.parse().ok())?;
        let patch = parts.next().map_or(Some(0), |p| p.parse().ok())?;
        if parts.next().is_some() {
            return None;
        }
        Some(Version { major, minor, patch, pre })
    }
}

/// `^1.2` (the default: `1.2` means `^1.2`), `~1.2.3`, `=1.2.3`, `>=1.2, <2`, `*`; several
/// packages' requirements joined by `;` must all hold.
#[derive(Debug)]
struct VersionReq {
    text: String,
    /// every comparator of every group must hold; a group is one package's requirement
    groups: Vec<Vec<(Op, Version, usize)>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Caret,
    Tilde,
    Exact,
    Ge,
    Gt,
    Le,
    Lt,
}

impl VersionReq {
    fn parse(text: &str) -> Result<VersionReq, String> {
        let mut groups = vec![];
        for group in text.split(';') {
            groups.push(Self::parse_group(group, text)?);
        }
        Ok(VersionReq { text: text.to_string(), groups })
    }

    fn parse_group(group: &str, text: &str) -> Result<Vec<(Op, Version, usize)>, String> {
        let mut all = vec![];
        for part in group.split(',').map(str::trim).filter(|p| !p.is_empty() && *p != "*") {
            let (op, rest) = [(">=", Op::Ge), ("<=", Op::Le), (">", Op::Gt), ("<", Op::Lt), ("=", Op::Exact), ("^", Op::Caret), ("~", Op::Tilde)]
                .iter()
                .find_map(|(p, op)| part.strip_prefix(p).map(|r| (*op, r.trim())))
                .unwrap_or((Op::Caret, part));
            let rest = rest.strip_prefix('v').unwrap_or(rest);
            let v = Version::parse(rest).ok_or_else(|| format!("`{text}` is not a version requirement (such as \"^1.2\")"))?;
            all.push((op, v, rest.split('-').next().unwrap_or(rest).split('.').count()));
        }
        Ok(all)
    }

    fn matches(&self, v: &Version) -> bool {
        self.groups.iter().all(|all| Self::group_matches(all, v))
    }

    fn group_matches(all: &[(Op, Version, usize)], v: &Version) -> bool {
        // a pre-release matches only a requirement that names one
        if v.pre.is_some() && !all.iter().any(|(_, r, _)| r.pre.is_some() && (r.major, r.minor, r.patch) == (v.major, v.minor, v.patch)) {
            return false;
        }
        // (the upper bounds compare the fixed parts, never `major + 1`, which may overflow)
        all.iter().all(|(op, r, parts)| match op {
            Op::Exact => *v == *r || (*parts < 3 && v.major == r.major && (*parts < 2 || v.minor == r.minor)),
            Op::Ge => *v >= *r,
            Op::Gt => *v > *r,
            Op::Le => *v <= *r,
            Op::Lt => *v < *r,
            Op::Tilde => *v >= *r && v.major == r.major && (*parts == 1 || v.minor == r.minor),
            // the left-most non-zero part may not change
            Op::Caret => {
                *v >= *r
                    && if r.major > 0 || *parts == 1 {
                        v.major == r.major
                    } else if r.minor > 0 || *parts == 2 {
                        v.major == 0 && v.minor == r.minor
                    } else {
                        v.major == 0 && v.minor == 0 && v.patch == r.patch
                    }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_requirements() {
        let m = |req: &str, v: &str| VersionReq::parse(req).unwrap().matches(&Version::parse(v).unwrap());
        assert!(m("^1.2", "1.9.0") && !m("^1.2", "2.0.0") && !m("^1.2", "1.1.9"));
        assert!(m("1.2", "1.2.0"));
        assert!(m("^0.3.1", "0.3.9") && !m("^0.3.1", "0.4.0"));
        assert!(m("^0.0.3", "0.0.3") && !m("^0.0.3", "0.0.4"));
        assert!(m("~1.2.3", "1.2.9") && !m("~1.2.3", "1.3.0"));
        assert!(m(">=1.2, <2", "1.5.0") && !m(">=1.2, <2", "2.0.0"));
        assert!(m("=1.2.3", "1.2.3") && !m("=1.2.3", "1.2.4"));
        assert!(m("*", "3.0.0"));
        assert!(!m("^1.0", "1.1.0-beta.1") && m("^1.1.0-beta.1", "1.1.0-beta.2"));
        assert!(Version::parse("1.0.0-alpha").unwrap() < Version::parse("1.0.0").unwrap());
        assert!(Version::parse("1.0.0-alpha.2").unwrap() < Version::parse("1.0.0-alpha.10").unwrap());
        assert!(VersionReq::parse("one").is_err());
        assert!(m("^18446744073709551615.0.0", "18446744073709551615.2.0"));
        assert!(m("~1.2", "1.2.7") && !m("~1.2", "1.3.0") && m("~1", "1.9.0"));
        // each package's requirement keeps its own pre-release rule
        assert!(!m(">=1.0, <3; =2.0.0-beta.1", "2.0.0-beta.1"));
        assert!(m(">=1.0, <3; ^2.0", "2.1.0"));
    }

    use super::*;

    #[test]
    fn merged_requirements_cover_their_parts() {
        assert!(covers("version=^1.2; ^1.4", "version=^1.4"));
        assert!(!covers("version=^1.2, ^1.4", "version=^1.4"));
        assert!(covers("tag=v1", "tag=v1"));
        assert!(!covers("version=^1.2", "version=^1.4"));
        assert!(!covers("tag=v1", "version=^1"));
        assert!(covers("tag=v1 | tag=v1.0", "tag=v1.0") && covers("tag=v1 | version=^1.2", "version=^1.2"));
    }

    #[test]
    fn reads_its_own_lock_file() {
        let text = "[git]\nJson = { git = \"https://x/json.git\", ref = \"tag=v1\", rev = \"0123456789abcdef0123456789abcdef01234567\" }\n";
        let l = parse_lock(text, Path::new("rustyswift.lock")).unwrap();
        assert_eq!(l["Json"], Locked { url: "https://x/json.git".into(), reference: "tag=v1".into(), rev: "0123456789abcdef0123456789abcdef01234567".into() });
        assert!(parse_lock("[git]\nJson = { git = \"x\", ref = \"tag=v1\", rev = \"../../x\" }\n", Path::new("l")).is_err());
        assert!(parse_lock("[git]\nJson = { git = \"--upload-pack=x:y\", ref = \"tag=v1\", rev = \"0123456789abcdef0123456789abcdef01234567\" }\n", Path::new("l")).is_err());
        assert!(parse_lock("[git]\n\"../x\" = { git = \"x\", ref = \"tag=v1\", rev = \"0123456789abcdef0123456789abcdef01234567\" }\n", Path::new("l")).is_err());
    }

    #[test]
    fn credentials_in_urls() {
        assert!(has_credentials("https://token@github.com/a/b.git"));
        assert!(has_credentials("https://user:pw@github.com/a/b.git"));
        assert!(has_credentials("ssh://git:pw@host/a.git"));
        assert!(!has_credentials("ssh://git@host/a.git"));
        assert!(!has_credentials("git@github.com:a/b.git"));
        assert!(!has_credentials("https://github.com/a/b.git"));
        assert!(!has_credentials("https://github.com/a/b@c.git"));
    }

    #[test]
    fn local_paths_are_made_absolute() {
        assert_eq!(normalize_url("https://github.com/a/b.git", Path::new("/x")), "https://github.com/a/b.git");
        assert_eq!(normalize_url("git@github.com:a/b.git", Path::new("/x")), "git@github.com:a/b.git");
        assert_eq!(normalize_url("../repo", Path::new("/nonexistent/app")), "/nonexistent/app/../repo");
    }
}
