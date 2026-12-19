//! Conditional compilation (`#if os(Linux)`, `#if DEBUG`): the build configuration that the
//! conditions of `#if` / `#elseif` are evaluated against.
//!
//! The parser evaluates every condition as it parses (`parser/ifconfig.rs`): the declarations,
//! statements and switch cases of the active branch are kept in the tree as if the directives were
//! not there, and the other branches are parsed (so their syntax errors are reported, as in Swift)
//! and dropped. Nothing after the parser sees an inactive branch. See
//! `docs/design/decisions/if-config.md`.
//!
//! The configuration comes from the compiler driver, which reads the target of the rustc session
//! (`with_build_config`); without one (tests, the editor's outline) it is the host's.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

/// The Swift language version `swift(>=…)` compares with: RustySwift follows Swift's 5 language
/// mode (the default of Swift 6 compilers: no strict-concurrency checking), at its latest version.
pub const SWIFT_VERSION: &[u32] = &[5, 10];

/// The compiler version `compiler(>=…)` compares with: the Swift compiler release whose language
/// RustySwift implements (typed throws, `~Copyable`, `consume`/`borrowing`, `if`/`switch`
/// expressions).
pub const COMPILER_VERSION: &[u32] = &[6, 0];

/// The operating system names `os(…)` knows (Swift's list).
pub const KNOWN_OS: &[&str] =
    &["macOS", "OSX", "iOS", "tvOS", "watchOS", "visionOS", "Linux", "Windows", "Android", "FreeBSD", "OpenBSD", "PS4", "Cygwin", "Haiku", "WASI", "none"];

/// The architecture names `arch(…)` knows (Swift's list).
pub const KNOWN_ARCH: &[&str] =
    &["arm", "arm64", "arm64e", "arm64_32", "i386", "x86_64", "powerpc", "powerpc64", "powerpc64le", "s390x", "wasm32", "riscv32", "riscv64", "avr"];

/// The target environments `targetEnvironment(…)` knows.
pub const KNOWN_ENV: &[&str] = &["simulator", "macCatalyst"];

/// The Swift attributes RustySwift accepts, for `hasAttribute(…)` (`lower/attr.rs` handles them).
pub const SWIFT_ATTRIBUTES: &[&str] = &[
    "available",
    "autoclosure",
    "discardableResult",
    "dynamicMemberLookup",
    "escaping",
    "frozen",
    "inlinable",
    "inline",
    "main",
    "MainActor",
    "nonobjc",
    "objc",
    "objcMembers",
    "preconcurrency",
    "propertyWrapper",
    "Sendable",
    "testable",
    "unknown",
    "usableFromInline",
    "warn_unqualified_access",
    "_implementationOnly",
    "_silgen_name",
    "_spi",
];

/// What the conditions of `#if` are evaluated against.
#[derive(Clone)]
pub struct BuildConfig {
    /// the target's operating system, as rustc names it (`linux`, `macos`, `windows`)
    pub os: String,
    /// the target's architecture, as rustc names it (`x86_64`, `aarch64`)
    pub arch: String,
    /// the target's ABI, as rustc names it (`sim` for an Apple simulator, `macabi` for Mac Catalyst)
    pub abi: String,
    pub little_endian: bool,
    pub pointer_width: u32,
    /// the custom conditions that are set (`-D NAME`, and `DEBUG` in a debug build)
    pub flags: HashSet<String>,
    /// can the module (a path: `std.collections`, `serde_json`, `Geometry`) be imported?
    pub can_import: Rc<dyn Fn(&[String]) -> bool>,
}

impl std::fmt::Debug for BuildConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuildConfig").field("os", &self.os).field("arch", &self.arch).field("abi", &self.abi).field("flags", &self.flags).finish()
    }
}

/// The modules every program can import: Rust's standard crates (and any path in them) and
/// `Swift`, the standard library's module name.
pub fn always_importable(path: &[String]) -> bool {
    matches!(path.first().map(String::as_str), Some("std" | "core" | "alloc" | "Swift"))
}

impl BuildConfig {
    /// The machine the compiler runs on, no custom conditions, and only [`always_importable`]
    /// modules.
    pub fn host() -> BuildConfig {
        BuildConfig {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            abi: String::new(),
            little_endian: cfg!(target_endian = "little"),
            pointer_width: usize::BITS,
            flags: HashSet::new(),
            can_import: Rc::new(always_importable),
        }
    }

    /// The Swift names of the target's operating system (`macos` is `macOS` and `OSX`).
    pub fn swift_os(&self) -> &'static [&'static str] {
        match self.os.as_str() {
            "macos" => &["macOS", "OSX"],
            "ios" => &["iOS"],
            "tvos" => &["tvOS"],
            "watchos" => &["watchOS"],
            "visionos" => &["visionOS"],
            "linux" => &["Linux"],
            "windows" => &["Windows"],
            "android" => &["Android"],
            "freebsd" => &["FreeBSD"],
            "openbsd" => &["OpenBSD"],
            "haiku" => &["Haiku"],
            "cygwin" => &["Cygwin"],
            "wasi" => &["WASI"],
            "none" => &["none"],
            _ => &[],
        }
    }

    /// The Swift name of the target's architecture (`aarch64` is `arm64`).
    pub fn swift_arch(&self) -> &str {
        match self.arch.as_str() {
            "x86" => "i386",
            "aarch64" if self.pointer_width == 32 => "arm64_32",
            "aarch64" | "arm64ec" => "arm64",
            "powerpc64" if self.little_endian => "powerpc64le",
            a => a,
        }
    }

    pub fn is_os(&self, name: &str) -> bool {
        self.swift_os().contains(&name)
    }

    pub fn is_arch(&self, name: &str) -> bool {
        self.swift_arch() == name
    }

    pub fn is_target_environment(&self, name: &str) -> bool {
        match name {
            "simulator" => self.abi == "sim",
            "macCatalyst" => self.abi == "macabi",
            _ => false,
        }
    }
}

thread_local! {
    static CONFIG: RefCell<Option<Rc<BuildConfig>>> = const { RefCell::new(None) };
}

/// Runs `f` (which parses files) with `config` as the build configuration of `#if`.
pub fn with_build_config<R>(config: BuildConfig, f: impl FnOnce() -> R) -> R {
    let saved = CONFIG.with(|c| c.borrow_mut().replace(Rc::new(config)));
    let r = f();
    CONFIG.with(|c| *c.borrow_mut() = saved);
    r
}

/// The build configuration in effect (the host's when none was set).
pub fn current() -> Rc<BuildConfig> {
    CONFIG.with(|c| c.borrow_mut().get_or_insert_with(|| Rc::new(BuildConfig::host())).clone())
}

/// Compare `version` (`[6, 0]`) with the one written in `compiler(>=6.0)` (`>=` or `<`).
pub fn compare_version(version: &[u32], op: &str, written: &[u32]) -> bool {
    let n = version.len().max(written.len());
    let get = |v: &[u32], i: usize| v.get(i).copied().unwrap_or(0);
    let ord = (0..n).map(|i| get(version, i).cmp(&get(written, i))).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal);
    if op == "<" { ord.is_lt() } else { ord.is_ge() }
}

/// The known name closest to `name` (same letters in another case, or at most two edits away).
pub fn did_you_mean<'k>(name: &str, known: &[&'k str]) -> Option<&'k str> {
    // other names of the same target (Rust's, and common ones)
    const ALIASES: &[(&str, &str)] =
        &[("amd64", "x86_64"), ("x64", "x86_64"), ("aarch64", "arm64"), ("x86", "i386"), ("i686", "i386"), ("darwin", "macOS"), ("macos", "macOS"), ("win32", "Windows")];
    if let Some(k) = ALIASES.iter().find(|(a, _)| a.eq_ignore_ascii_case(name)).and_then(|(_, k)| known.iter().find(|x| *x == k)) {
        return Some(k);
    }
    if let Some(k) = known.iter().find(|k| k.eq_ignore_ascii_case(name)) {
        return Some(k);
    }
    known.iter().map(|k| (edit_distance(&name.to_lowercase(), &k.to_lowercase()), *k)).filter(|(d, _)| *d <= 2).min_by_key(|(d, _)| *d).map(|(_, k)| k)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cur = row[j + 1];
            row[j + 1] = if ca == b[j] { prev } else { 1 + prev.min(row[j]).min(row[j + 1]) };
            prev = cur;
        }
    }
    row[b.len()]
}

/// Is `name` a valid name for `-D` (a Swift identifier)?
pub fn is_flag_name(name: &str) -> bool {
    let mut cs = name.chars();
    cs.next().is_some_and(|c| c == '_' || c.is_alphabetic()) && cs.all(|c| c == '_' || c.is_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(compare_version(&[6, 0], ">=", &[5, 9]));
        assert!(compare_version(&[6, 0], ">=", &[6]));
        assert!(!compare_version(&[6, 0], ">=", &[6, 0, 1]));
        assert!(compare_version(&[5, 10], "<", &[6]));
        assert!(!compare_version(&[5, 10], "<", &[5, 10]));
    }

    #[test]
    fn suggestions() {
        assert_eq!(did_you_mean("linux", KNOWN_OS), Some("Linux"));
        assert_eq!(did_you_mean("Linuxx", KNOWN_OS), Some("Linux"));
        assert_eq!(did_you_mean("x86", KNOWN_ARCH), Some("i386"));
        assert_eq!(did_you_mean("amd64", KNOWN_ARCH), Some("x86_64"));
        assert_eq!(did_you_mean("sparc", KNOWN_ARCH), None);
    }
}
