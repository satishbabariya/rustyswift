//! The part of the standard library written in RustySwift: the crate `rustyswift_core`, compiled
//! from `stdlib/*.swift` by this compiler (docs/design/proposals/stdlib-in-rustyswift.md).
//!
//! The sources are embedded in `rustyswiftc` (`build.rs`). The first time a program needs the
//! core, `rustyswiftc` compiles it with itself, in core mode (`--rustyswift-core`), against the
//! runtime it links programs with, into `<runtime dir>/core-<key>/` (or, if that directory is
//! not writable, the user's cache directory). The key changes with the compiler, the runtime and
//! the sources, so a stale core is never used. Every program then gets
//! `--extern rustyswift_core=…` and `use ::rustyswift_core::*;`, next to the runtime's prelude.
//!
//! The core is built like the runtime: `-C opt-level=2`, overflow checks on.
//! `RUSTYSWIFT_CORE_DIR` names a directory holding a prebuilt `librustyswift_core.rlib` instead.

use std::path::{Path, PathBuf};
use std::process::Command;

include!(concat!(env!("OUT_DIR"), "/core_sources.rs"));

/// The core's protocols that the program's own types conform to as they do to a library's
/// protocol (the lowering sees them as declared by the library `rustyswift_core`).
pub const SHARED_PROTOCOLS: &[&str] = &["Identifiable", "LosslessStringConvertible"];

/// The core's crate name.
pub const CRATE: &str = "rustyswift_core";
/// The compiler flag that compiles the core itself (internal).
pub const CORE_FLAG: &str = "--rustyswift-core";
/// The compiler flag that builds the core if needed and prints where it is.
pub const BUILD_FLAG: &str = "--build-core";
/// Identifies the compiler, the runtime and the core's sources (`build.rs`).
const KEY: &str = env!("RUSTYSWIFT_CORE_KEY");

fn rlib_name() -> String {
    format!("lib{CRATE}.rlib")
}

/// The name of the core's directory: `core-<key>`, `core-mt-<key>` for the threaded runtime
/// (`--threads N`), so that the two can share the cache directory.
fn dir_name(threaded: bool) -> String {
    if threaded { format!("{MT_PREFIX}{KEY}") } else { format!("{PREFIX}{KEY}") }
}

const PREFIX: &str = "core-";
const MT_PREFIX: &str = "core-mt-";

/// The core's rlib for programs linked against the runtime in `rt_dir` (the threaded one when
/// `threaded`): built now if needed.
pub fn rlib(rt_dir: &Path, threaded: bool) -> Result<PathBuf, String> {
    if let Ok(d) = std::env::var("RUSTYSWIFT_CORE_DIR") {
        let p = PathBuf::from(d).join(rlib_name());
        return if p.is_file() { Ok(p) } else { Err(format!("RUSTYSWIFT_CORE_DIR has no {}", rlib_name())) };
    }
    let mut dirs = vec![rt_dir.to_path_buf()];
    if let Some(c) = cache_dir() {
        dirs.push(c);
    }
    for d in &dirs {
        let p = d.join(dir_name(threaded)).join(rlib_name());
        if p.is_file() {
            return Ok(p);
        }
    }
    let mut last = String::new();
    for d in &dirs {
        match build(d, rt_dir, threaded) {
            Ok(p) => return Ok(p),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// `$XDG_CACHE_HOME/rustyswift`, `~/.cache/rustyswift` (`%LOCALAPPDATA%` on Windows).
fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("rustyswift"))
}

/// Compile the core into `<parent>/core-<key>/`: into a private directory first, renamed into
/// place when complete, so concurrent compilers never see half a core.
fn build(parent: &Path, rt_dir: &Path, threaded: bool) -> Result<PathBuf, String> {
    let own = dir_name(threaded);
    let fin = parent.join(&own);
    let tmp = parent.join(format!(".{own}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let src = tmp.join("src");
    std::fs::create_dir_all(&src).map_err(|e| format!("cannot create {}: {e}", src.display()))?;
    let mut inputs = vec![];
    for (name, text) in SOURCES {
        let p = src.join(name);
        std::fs::write(&p, text).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
        inputs.push(p);
    }
    let exe = std::env::current_exe().map_err(|e| format!("cannot find rustyswiftc: {e}"))?;
    let out = Command::new(exe)
        .arg(CORE_FLAG)
        .args(&inputs)
        .args(["--crate-type", "rlib", "--crate-name", CRATE, "-C", "opt-level=2", "-o"])
        .arg(tmp.join(rlib_name()))
        // the paths it records (for diagnostics and go-to-definition) are where it ends up
        .arg("--remap-path-prefix")
        .arg(format!("{}={}", tmp.display(), fin.display()))
        .env("RUSTYSWIFT_RT_DIR", rt_dir)
        .output()
        .map_err(|e| format!("cannot run rustyswiftc to build the standard library: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(format!("building the standard library (`{CRATE}`) failed:\n{}", String::from_utf8_lossy(&out.stderr)));
    }
    // another compiler may have finished first: theirs is as good as ours
    if std::fs::rename(&tmp, &fin).is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    let p = fin.join(rlib_name());
    if !p.is_file() {
        return Err(format!("building the standard library did not produce {}", p.display()));
    }
    // cores of earlier compilers
    if let Ok(rd) = std::fs::read_dir(parent) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            // (only this kind: a cache directory can hold both kinds)
            let kind = if threaded { n.starts_with(MT_PREFIX) } else { n.starts_with(PREFIX) && !n.starts_with(MT_PREFIX) };
            if kind && n != own {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    Ok(p)
}

/// `@_silgen_name("ts_min_3")` on a top-level function of the core, on a method or computed
/// property of one of its extensions (`@_silgen_name("ts_rounded_1")`), or on a requirement of one
/// of its protocols, gives it that Rust name (the name the call lowering uses), as Swift's
/// standard library binds declarations to fixed symbols. A requirement and its witnesses take the
/// same name: `@_silgen_name("ts_max") static var max: Self { get }` in `protocol BinaryInteger`,
/// and the same attribute on `static var max: Int` in `extension Int: BinaryInteger`. Returns the
/// diagnostics for one anywhere else, or outside the core.
///
/// Without the attribute, a method or requirement of the core that the call lowering renames by
/// its number of arguments (`ARITY_RENAMES`: `dropFirst(_:)` is `ts_dropFirst_1`) takes that name.
pub fn apply_silgen_names(file: &mut rustyswift_syntax::ast::File, core: bool) -> Vec<rustyswift_syntax::Diagnostic> {
    let mut diags = vec![];
    apply_silgen_names_in(&mut file.items, core, true, &mut diags);
    diags
}

fn apply_silgen_names_in(items: &mut [rustyswift_syntax::ast::Item], core: bool, top: bool, diags: &mut Vec<rustyswift_syntax::Diagnostic>) {
    use rustyswift_syntax::ast::{AttrArg, AttrLitKind, ItemKind, PatternKind};
    for it in items {
        match &mut it.kind {
            ItemKind::Extension(e) if top => {
                apply_silgen_names_in(&mut e.members, core, false, diags);
                // `@_arrayLike extension Sequence`: the standard library's extension for the
                // array-like receivers only (`lower::item::foreign_extension`, #470)
                if let Some(i) = it.attrs.iter().position(|a| a.path.len() == 1 && a.name.name == "_arrayLike") {
                    let seq = matches!(&e.ty.kind, rustyswift_syntax::ast::TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Sequence");
                    if !core {
                        diags.push(rustyswift_syntax::Diagnostic::error(it.attrs[i].span, "`@_arrayLike` is only for the standard library"));
                        it.attrs.remove(i);
                    } else if !seq {
                        diags.push(rustyswift_syntax::Diagnostic::error(it.attrs[i].span, "`@_arrayLike` goes on an `extension Sequence`"));
                    }
                }
                continue;
            }
            ItemKind::Protocol(p) if top => {
                apply_silgen_names_in(&mut p.members, core, false, diags);
                continue;
            }
            _ => {}
        }
        let Some(i) = it.attrs.iter().position(|a| a.path.len() == 1 && a.name.name == "_silgen_name") else {
            // an arity overload of an extension's method or a protocol's requirement takes the
            // name the call lowering gives it (`dropFirst(_:)` is `ts_dropFirst_1`), so that
            // `dropFirst()` and `dropFirst(_:)` can both be declared (#470)
            if core
                && !top
                && let ItemKind::Func(f) = &mut it.kind
                && let mangled = crate::index::mangle(&f.name.name, &crate::index::param_labels(&f.params))
                && let Some((_, _, r)) = crate::lower::ARITY_RENAMES.iter().find(|(n, a, _)| *n == mangled && *a == f.params.len())
            {
                f.name.name = r.to_string();
            }
            continue;
        };
        let a = it.attrs.remove(i);
        let name = match a.meta.as_deref() {
            Some([AttrArg::Lit(l)]) => match &l.kind {
                AttrLitKind::Str(s) => Some(s.trim_matches('"').to_string()),
                _ => None,
            },
            _ => None,
        };
        match (&mut it.kind, name) {
            (ItemKind::Func(f), Some(n)) if core => f.name.name = n,
            // a computed property, or a property requirement (`static var max: Self { get }`)
            (ItemKind::Var(v), Some(n)) if core && !top && v.init.is_none() && matches!(v.pattern.kind, PatternKind::Ident(_)) => {
                if let PatternKind::Ident(id) = &mut v.pattern.kind {
                    id.name = n;
                }
            }
            _ if !core => diags.push(rustyswift_syntax::Diagnostic::error(a.span, "`@_silgen_name` is only for the standard library")),
            _ => diags.push(rustyswift_syntax::Diagnostic::error(
                a.span,
                "`@_silgen_name(\"name\")` goes on a top-level function, an extension's method or computed property, or a protocol's requirement",
            )),
        }
    }
}
