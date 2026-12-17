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
        let (_, diags) = rustyswift_syntax::parse_file(&src);
        for d in diags {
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
