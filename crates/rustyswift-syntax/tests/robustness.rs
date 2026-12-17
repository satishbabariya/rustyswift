//! Robustness: deep nesting, long chains and long junk runs give a diagnostic, in bounded
//! stack and (near) linear time (issues #81, #82, #83, #84, #86).

mod common;
use common::*;

use std::time::{Duration, Instant};

/// `prefix + before×n + middle + after×n`, like `tests/robustness/deep.sh`.
fn deep(prefix: &str, before: &str, middle: &str, after: &str, n: usize) -> String {
    format!("{prefix}{}{middle}{}", before.repeat(n), after.repeat(n))
}

/// Lex + parse (and drop the tree) on a thread with the 8 MiB stack rustc gives rustyswiftc, and
/// return the error messages. A stack overflow aborts the test binary.
fn errors_on_8mib(src: String) -> Vec<String> {
    std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(move || errors(&src))
        .unwrap()
        .join()
        .unwrap()
}

fn assert_error(src: String, what: &str, needle: &str) {
    let errs = errors_on_8mib(src);
    assert!(errs.iter().any(|e| e.contains(needle)), "{what}: expected an error containing {needle:?}, got {errs:?}");
    assert!(errs.len() <= 5, "{what}: one problem should give a few errors, got {}: {:?}", errs.len(), &errs[..errs.len().min(8)]);
}

fn assert_clean(src: String, what: &str) {
    let errs = errors_on_8mib(src);
    assert!(errs.is_empty(), "{what}: unexpected errors {:?}", &errs[..errs.len().min(8)]);
}

/// #81: every recursive production counts against MAX_DEPTH.
#[test]
fn deep_nesting_is_diagnosed() {
    let cases: &[(&str, &str, &str, &str, &str)] = &[
        ("nested struct", "", "struct A { ", "", "}"),
        ("nested enum", "", "enum A { ", "", "}"),
        ("let pattern", "let ", "(", "x", ")"),
        ("ternary", "let v = ", "x ? ", "x", " : x"),
        ("try", "let v = ", "try ", "x", ""),
        ("await", "let v = ", "await ", "x", ""),
        ("nil coalescing", "let v = ", "x ?? ", "x", ""),
        ("assignment", "var x = 1; ", "x = ", "x", ""),
        ("some", "let v: ", "some ", "P", ""),
        ("any", "let v: ", "any ", "P", ""),
        ("parens", "let v = ", "(", "1", ")"),
        ("closures", "let v = ", "{ ", "1", " }"),
        ("prefix minus", "let v = ", "-(", "1", ")"),
        ("if", "", "if x { ", "", "}"),
        ("arrays", "let v = ", "[", "1", "]"),
        ("generic types", "let v: ", "Array<", "Int", ">"),
        ("var accessors", "", "var v: Int { ", "1", " }"),
        ("switch in a case body", "", "switch x { case 1: ", "f()", " }"),
    ];
    for &(what, prefix, before, middle, after) in cases {
        assert_error(deep(prefix, before, middle, after, 20_000), what, "nested too deeply");
    }
}

/// #81: right below the limit everything still parses.
#[test]
fn nesting_below_the_limit_parses() {
    let cases: &[(&str, &str, &str, &str, &str)] = &[
        ("parens", "let v = ", "(", "1", ")"),
        ("ternary", "let v = ", "x ? ", "x", " : x"),
        ("try", "let v = ", "try ", "x", ""),
        ("nil coalescing", "let v = ", "x ?? ", "x", ""),
        ("some", "let v: ", "some ", "P", ""),
        ("nested struct", "", "struct A { ", "", "}"),
        ("if", "", "if x { ", "", "}"),
    ];
    for &(what, prefix, before, middle, after) in cases {
        assert_clean(deep(prefix, before, middle, after, 100), what);
    }
}

/// The fuzzer's `let{let{let{…`: garbage, but diagnosed without overflowing.
#[test]
fn nested_let_braces() {
    let errs = errors_on_8mib(deep("", "let{", "", "", 20_000));
    assert!(errs.iter().any(|e| e.contains("nested too deeply")), "{:?}", &errs[..errs.len().min(4)]);
}

/// `let let let x`: one error, no recursion.
#[test]
fn nested_binding_keywords_give_one_error() {
    let errs = errors_on_8mib(deep("let ", "let ", "x = 1", "", 20_000));
    assert_eq!(errs.len(), 1, "{:?}", &errs[..errs.len().min(4)]);
}

/// #81: `else if` chains are parsed with a loop; past MAX_CHAIN they are an error.
#[test]
fn else_if_chains() {
    assert_clean(deep("", "if x {} else ", "{}", "", 4000), "else if ×4000");
    assert_error(deep("", "if x {} else ", "{}", "", 20_000), "else if ×20000", "too many `else if` branches");
    // the loop folds back into the nested tree (spans too: each `if` runs to the end)
    assert_eq!(ex("if a { } else if b { } else if c { } else { }"), "(if a {} else (if b {} else (if c {} else {})))");
}

/// #84: long left-deep chains are bounded (the tree is as deep as the chain is long).
#[test]
fn long_chains() {
    // (what, prefix, link, postfix operations per link)
    let chains: &[(&str, &str, &str, usize)] = &[
        ("binary", "let v = 1", " + 1", 1),
        ("string concatenation", "let v = \"a\"", " + \"a\"", 1),
        ("member", "let v = x", ".y", 1),
        ("subscript", "let v = x", "[0]", 1),
        ("force unwrap", "let v = x", "!", 1),
        ("call", "let v = f", "()", 1),
        ("mixed postfix", "let v = x", "?.f()[0]!", 5),
    ];
    for &(what, prefix, link, per) in chains {
        assert_clean(deep(prefix, "", "", link, 4096 / per), what);
        assert_error(deep(prefix, "", "", link, 20_000), what, "expression is too long");
    }
}

/// #82: string interpolation nesting is bounded in the lexer, closed or not.
#[test]
fn deep_interpolation() {
    assert_clean(deep("let v = ", "\"\\(", "1", ")\"", 60), "interpolation ×60");
    assert_error(deep("let v = ", "\"\\(", "1", ")\"", 20_000), "interpolation ×20000", "string interpolation is nested too deeply");
    // unclosed: the lexer still stops recursing; each open string is then unterminated
    let errs = errors_on_8mib(deep("let v = ", "\"\\(", "", "", 20_000));
    assert_eq!(errs.iter().filter(|e| e.contains("nested too deeply")).count(), 1, "{:?}", &errs[..errs.len().min(4)]);
    assert!(errs.len() < 100, "{} errors", errs.len());
}

/// #83: recovering from a long invalid operator run is linear, and reports it once.
#[test]
fn long_invalid_operator_runs() {
    for unit in ["-", "+-*/%", "&", "<", ">", ".", "!", "?", "="] {
        let src = format!("let v = 1 {} 1", unit.repeat(200_000 / unit.len()));
        let t = Instant::now();
        let errs = errors_on_8mib(src);
        assert!(t.elapsed() < Duration::from_secs(10), "{unit:?} run took {:?}", t.elapsed());
        assert!(errs.len() <= 3, "{unit:?}: {} errors: {:?}", errs.len(), &errs[..errs.len().min(4)]);
        assert!(errs[0].contains("is not a valid operator") && errs[0].len() < 120, "{unit:?}: {:?}", errs[0]);
    }
    // short runs are still split into known operators for recovery
    assert!(errors("let v = 1 +-+ 1").iter().any(|e| e.contains("`+-+` is not a valid operator")));
}

/// #86: function types nested past 16 levels are an error (rustc is exponential in them).
#[test]
fn nested_function_types() {
    assert_clean(deep("let t: ", "(", "Int", ") -> Int", 16), "16 levels");
    assert_error(deep("let t: ", "(", "Int", ") -> Int", 17), "17 levels", "function type is nested too deeply");
    assert_error(deep("let t: ", "(", "Int", ") -> Int", 100), "100 levels", "function type is nested too deeply");
}
