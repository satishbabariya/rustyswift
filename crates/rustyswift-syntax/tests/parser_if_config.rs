//! Conditional compilation: `#if` blocks keep the active branch (see `crate::ifconfig`).

mod common;
use common::*;
use rustyswift_syntax::ifconfig::{BuildConfig, with_build_config};

/// A Linux x86_64 target with `flags` set.
fn linux(flags: &[&str]) -> BuildConfig {
    let mut c = BuildConfig::host();
    c.os = "linux".into();
    c.arch = "x86_64".into();
    c.little_endian = true;
    c.pointer_width = 64;
    c.flags = flags.iter().map(|f| f.to_string()).collect();
    c
}

fn sexp_with(config: BuildConfig, src: &str) -> String {
    with_build_config(config, || sexp(src))
}

fn errors_with(config: BuildConfig, src: &str) -> Vec<String> {
    with_build_config(config, || errors(src))
}

#[test]
fn branches_at_top_level() {
    let src = "#if os(Linux)\nlet a = 1\n#elseif os(macOS)\nlet a = 2\n#else\nlet a = 3\n#endif\nf(a)";
    assert_eq!(sexp_with(linux(&[]), src), "(let a = 1)\n(call f a)");
    let mut mac = linux(&[]);
    mac.os = "macos".into();
    mac.arch = "aarch64".into();
    assert_eq!(sexp_with(mac.clone(), src), "(let a = 2)\n(call f a)");
    mac.os = "windows".into();
    assert_eq!(sexp_with(mac, src), "(let a = 3)\n(call f a)");
    // no branch active: nothing
    assert_eq!(sexp_with(linux(&[]), "#if FOO\nf()\n#endif\ng()"), "(call g)");
}

#[test]
fn conditions() {
    let check = |cond: &str, flags: &[&str]| sexp_with(linux(flags), &format!("#if {cond}\nyes()\n#else\nno()\n#endif")) == "(call yes)";
    assert!(check("DEBUG", &["DEBUG"]));
    assert!(!check("DEBUG", &[]));
    assert!(check("!DEBUG", &[]));
    assert!(check("A && B", &["A", "B"]));
    assert!(!check("A && B", &["A"]));
    assert!(check("A || B", &["B"]));
    assert!(check("A || B && C", &["A"]), "&& binds tighter");
    assert!(!check("(A || B) && C", &["A"]));
    assert!(check("true", &[]));
    assert!(!check("false", &[]));
    assert!(check("arch(x86_64) && !arch(arm64)", &[]));
    assert!(check("os(Linux) && !os(macOS) && !os(OSX)", &[]));
    assert!(check("canImport(std) && canImport(core.mem) && canImport(Swift) && !canImport(Foundation)", &[]));
    assert!(check("compiler(>=6.0) && compiler(>=5.9) && !compiler(>=6.1) && compiler(<7)", &[]));
    assert!(check("swift(>=5.10) && swift(<6) && !swift(>=6.0)", &[]));
    assert!(check("_endian(little) && !_endian(big) && _pointerBitWidth(_64) && !_pointerBitWidth(_32)", &[]));
    assert!(check("!targetEnvironment(simulator) && !targetEnvironment(macCatalyst)", &[]));
    assert!(check("hasAttribute(discardableResult) && !hasAttribute(nonsense) && !hasFeature(StrictConcurrency)", &[]));
    assert!(check("_runtime(_Native) && !_runtime(_ObjC) && _hasAtomicBitWidth(_64)", &[]));
}

#[test]
fn nested_blocks() {
    let src = "#if A\n#if B\nab()\n#else\na()\n#endif\n#else\n#if B\nb()\n#endif\n#endif";
    assert_eq!(sexp_with(linux(&["A", "B"]), src), "(call ab)");
    assert_eq!(sexp_with(linux(&["A"]), src), "(call a)");
    assert_eq!(sexp_with(linux(&["B"]), src), "(call b)");
    assert_eq!(sexp_with(linux(&[]), src), "");
}

#[test]
fn in_type_bodies_and_cases() {
    let src = "struct S {\n  var a: Int\n  #if X\n  var b: Int\n  #else\n  var c: Int\n  #endif\n}";
    assert_eq!(sexp_with(linux(&["X"]), src), "(struct S [(var a: Int) (var b: Int)])");
    assert_eq!(sexp_with(linux(&[]), src), "(struct S [(var a: Int) (var c: Int)])");
    let e = "enum E {\n  case a\n  #if X\n  case b\n  #endif\n  func f() {}\n}";
    assert_eq!(sexp_with(linux(&["X"]), e), "(enum E [(case a) (case b)] [(func f () {})])");
    assert_eq!(sexp_with(linux(&[]), e), "(enum E [(case a)] [(func f () {})])");
    let p = "protocol P {\n  #if X\n  func f()\n  #endif\n}\nextension S {\n  #if !X\n  func g() {}\n  #endif\n}";
    assert_eq!(sexp_with(linux(&["X"]), p), "(protocol P [(func f ())])\n(extension S [])");
}

#[test]
fn in_statements_and_switch_cases() {
    let src = "func f() {\n  #if X\n  let v = 1\n  #else\n  let v = 2\n  #endif\n  g(v)\n}";
    assert_eq!(sexp_with(linux(&["X"]), src), "(func f () {(let v = 1) (call g v)})");
    let sw = "switch x {\ncase 1:\n  a()\n#if X\ncase 2:\n  b()\n#endif\ndefault:\n  #if X\n  c()\n  #endif\n  d()\n}";
    assert_eq!(sexp_with(linux(&["X"]), sw), "(switch x [case (lit 1): (call a)] [case (lit 2): (call b)] [default: (call c) (call d)])");
    assert_eq!(sexp_with(linux(&[]), sw), "(switch x [case (lit 1): (call a)] [default: (call d)])");
}

#[test]
fn postfix_members() {
    let src = "let v = xs\n  #if X\n  .sorted()\n  #elseif Y\n  .reversed()\n  #endif\n  .count";
    assert_eq!(sexp_with(linux(&["X"]), src), "(let v = (. (call (. xs sorted)) count))");
    assert_eq!(sexp_with(linux(&["Y"]), src), "(let v = (. (call (. xs reversed)) count))");
    assert_eq!(sexp_with(linux(&[]), src), "(let v = (. xs count))");
}

#[test]
fn inactive_branches_are_parsed() {
    // a syntax error in an inactive branch is still an error, as in Swift
    assert!(!errors_with(linux(&[]), "#if X\nlet = \n#endif").is_empty());
    // but its names and types are not checked: the parser keeps nothing of it
    assert!(errors_with(linux(&[]), "#if X\nlet a: Nonsense = undefined(1)\n#endif").is_empty());
    // the directives and the inactive branch are recorded, as whole lines
    let src = "let a = 1\n#if X\nlet b = 2\n#else\nlet c = 3\n#endif\n";
    let (file, _) = with_build_config(linux(&[]), || parse(src));
    let kept: String = {
        let mut out = String::new();
        let mut at = 0;
        for r in &file.inactive {
            out.push_str(&src[at..r.lo as usize]);
            at = r.hi as usize;
        }
        out + &src[at..]
    };
    assert_eq!(kept, "let a = 1\nlet c = 3\n");
}

#[test]
fn diagnostics() {
    let first = |src: &str| errors_with(linux(&[]), src).first().cloned().unwrap_or_default();
    assert_eq!(first("#if foo(bar)\n#endif"), "invalid conditional compilation expression");
    assert_eq!(first("#if 1\n#endif"), "invalid conditional compilation expression");
    assert_eq!(first("#if A == B\n#endif"), "expected '&&' or '||' expression");
    assert_eq!(first("#if A\nf()"), "expected #else or #endif at end of conditional compilation block");
    assert_eq!(first("#if A\n#else\n#elseif B\n#endif"), "further conditions after #else are unreachable");
    assert_eq!(first("#if A\n#else\n#else\n#endif"), "further conditions after #else are unreachable");
    assert_eq!(first("#endif"), "unexpected conditional compilation block terminator");
    assert_eq!(first("#if\n#endif"), "incomplete condition in conditional compilation directive");
    assert_eq!(first("#if A let x = 1\n#endif"), "extra tokens following conditional compilation directive");
    assert_eq!(first("#if os(Linux, macOS)\n#endif"), "'os' requires a single unlabeled argument for the operating system");
    assert_eq!(first("#if canImport(1)\n#endif"), "'canImport' requires a module name");
    assert_eq!(first("#if swift(6)\n#endif"), "'swift' requires a single unlabeled argument for the version comparison (>= or < a version)");
    // an unknown name is a warning
    let (_, d) = with_build_config(linux(&[]), || parse("#if os(Linx) || arch(aarch64)\n#endif"));
    let msgs: Vec<String> = d.iter().map(|d| d.message.clone()).collect();
    assert_eq!(msgs, ["unknown operating system for build configuration 'os'", "unknown architecture for build configuration 'arch'"]);
    assert!(d.iter().all(|d| d.level == rustyswift_syntax::diag::Level::Warning));
    assert_eq!(d[1].suggestion.as_ref().map(|s| s.1.as_str()), Some("arm64"));
}
