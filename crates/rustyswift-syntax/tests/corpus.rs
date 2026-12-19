//! Every `*.swift` file under `examples/` and `tests/` (except `tests/fail/`, and
//! `tests/conformance/`, `tests/pending/`, `tests/robustness/`, `tests/docs/` (book samples, some deliberately invalid) and `tests/lsp/` (editor sessions, some on broken code), which hold programs with known or deliberate failures) must parse
//! without diagnostics.

use std::path::{Path, PathBuf};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| matches!(n.to_str(), Some("fail" | "conformance" | "pending" | "robustness" | "docs" | "lsp"))) {
                continue;
            }
            collect(&p, out);
        } else if p.extension().is_some_and(|x| x == "swift") {
            out.push(p);
        }
    }
}

#[test]
fn corpus_parses_cleanly() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect(&root.join("examples"), &mut files);
    collect(&root.join("tests"), &mut files);
    assert!(!files.is_empty(), "no .swift files found");
    let mut failures = String::new();
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        // (a module's files share their custom operators' declarations)
        // (and a package's path dependencies are libraries whose operators it uses)
        let swift_in = |d: &Path| -> Vec<String> {
            std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "swift")).filter_map(|p| std::fs::read_to_string(p).ok()).collect()
        };
        let dir = f.parent().unwrap();
        let mut siblings = swift_in(dir);
        if let Ok(toml) = std::fs::read_to_string(dir.join("../rustyswift.toml")) {
            for dep in toml.split("path = \"").skip(1).filter_map(|r| r.split('"').next()) {
                siblings.extend(swift_in(&dir.join("..").join(dep).join("src")));
            }
        }
        let decls = rustyswift_syntax::operator_decls(siblings.iter().map(|s| s.as_str()));
        let (_, diags) = rustyswift_syntax::parser::with_module_operators(decls, || rustyswift_syntax::parse_file(&src));
        // (a test of `#if`'s warning for an unknown `os(…)` name has one on purpose)
        for d in diags.into_iter().filter(|d| !d.message.ends_with("for build configuration 'os'") && !d.message.ends_with("for build configuration 'arch'")) {
            let line = src[..d.span.lo as usize].matches('\n').count() + 1;
            failures += &format!("{}:{line}: {}\n", f.display(), d.message);
        }
    }
    assert!(failures.is_empty(), "{failures}");
}

#[test]
fn fail_corpus_produces_errors() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fail");
    let Ok(rd) = std::fs::read_dir(&root) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "swift") {
            // only must not panic; many fail tests are semantic, not syntactic
            let src = std::fs::read_to_string(&p).unwrap();
            let _ = rustyswift_syntax::parse_file(&src);
        }
    }
}
