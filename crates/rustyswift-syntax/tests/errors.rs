//! Diagnostics quality and error recovery.

mod common;
use common::*;

fn first_error(src: &str) -> (String, String) {
    let (_, d) = parse(src);
    assert!(!d.is_empty(), "expected an error for {src:?}");
    let sp = d[0].span;
    (d[0].message.clone(), src[sp.lo as usize..sp.hi as usize].to_string())
}

#[test]
fn expected_messages() {
    assert_eq!(first_error("f(1, 2"), ("expected one of `,` or `)`, found end of file".into(), "".into()));
    assert_eq!(first_error("let x = (1 + 2]"), ("expected one of `,` or `)`, found `]`".into(), "]".into()));
    assert_eq!(first_error("func f( {}").0, "expected one of `)` or parameter name, found `{`");
    assert_eq!(first_error("struct S { var x: Int }}").0, "unexpected closing delimiter `}`");
    assert_eq!(first_error("let = 3").0, "expected one of identifier, `_`, or `(`, found `=`");
    assert_eq!(first_error("let x = ").0, "expected expression, found end of file");
    assert_eq!(first_error("guard x { }").0, "expected one of `,` or `else`, found `{`");
    assert_eq!(first_error("let x: = 1").0, "expected type, found `=`");
    assert_eq!(first_error("let if = 1").0, "expected one of identifier, `_`, or `(`, found keyword `if`");
    assert_eq!(first_error("x.").0, "expected member name following `.`");
    assert_eq!(first_error("f(1 2)"), ("expected `,` separator".into(), "2".into()));
}

#[test]
fn unclosed_delimiter_points_at_opener() {
    let src = "foo(a, b\nlet y = 2";
    let (_, d) = parse(src);
    assert_eq!(d.len(), 1, "{}", fmt_diags(src, &d));
    assert!(d[0].labels.iter().any(|(sp, l)| l.contains("unclosed `(`") && sp.lo == 3));
    // the "expected" label sits right after the previous token
    assert!(d[0].labels.iter().any(|(sp, _)| sp.lo == 8 && sp.hi == 8));
}

#[test]
fn consecutive_statements() {
    let src = "let a = 1 let b = 2";
    let (f, d) = parse(src);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].message, "consecutive statements on a line must be separated by `;`");
    assert_eq!(d[0].suggestion.as_ref().unwrap().1, ";");
    assert_eq!(d[0].suggestion.as_ref().unwrap().0.lo, 9);
    assert_eq!(f.items.len(), 2);
    assert!(errors("a = 1; b = 2").is_empty());
    assert_eq!(errors("f() g()"), vec!["consecutive statements on a line must be separated by `;`"]);
    assert_eq!(errors("struct S { var a: Int var b: Int }"), vec!["consecutive declarations on a line must be separated by `;`"]);
}

#[test]
fn friendly_hints() {
    assert_eq!(errors("fn main() {}"), vec!["unknown keyword `fn`"]);
    assert_eq!(errors("let mut x = 1"), vec!["`let mut` is not valid rustyswift"]);
    assert_eq!(errors("if x = 1 { }"), vec!["assignment cannot be used as a condition"]);
    assert_eq!(errors("if let a = b && let c = d { }"), vec!["expected `,` joining parts of a multi-clause condition"]);
    assert!(errors("final class C { weak var p: C?; unowned(unsafe) let q: C; deinit { } }").is_empty());
    assert!(errors("let f = { [weak self, unowned x] in guard let self else { return } }").is_empty());
    assert_eq!(errors("struct S { deinit { } }"), vec!["deinitializers may only be declared within a class"]);
    assert!(errors("xs.reduce(0, +)").is_empty());
    assert_eq!(errors("xs.f(0, ??)"), vec!["operator references like `??` are not supported"]);
    assert_eq!(errors("let x = .5"), vec!["floating-point literals must have a digit before the `.`"]);
    assert_eq!(errors("let x: Int!"), vec!["implicitly unwrapped optionals are not supported"]);
    assert_eq!(errors("let f: Int -> Int"), vec!["single argument function types require parentheses"]);
    assert_eq!(errors("var x: Int { set { } }"), vec!["a property with a setter must also have a getter"]);
    assert_eq!(errors("let x = 1 ..< 2 ..< 3"), vec!["range operators cannot be chained"]);
    assert_eq!(errors("for x in xs.filter { $0 > 1 } {\n}"), vec!["unexpected `{` after a block"]);
    assert_eq!(errors("x = a ? b"), vec!["expected `:`, found end of file"]);
}

#[test]
fn switch_errors() {
    assert_eq!(
        errors("switch x {\ncase 1:\ncase 2: break\n}"),
        vec!["`case` label in a `switch` must have at least one executable statement"]
    );
    assert_eq!(errors("switch x {\n  foo()\n  case 1: break\n}"), vec!["expected one of `case` or `default`, found `foo`"]);
}

#[test]
fn recovery_does_not_cascade() {
    let src = "\
func f(x: Int {
    let y = (1 + 2
    return y
}
let a = 1 let b = 2
struct S {
    var x: Int
    print(x)
    func g() {}
}
func h() {
    foo(1, 2
    bar()
}
let z = [1, 2
let w = 5
enum E { case a(Int, }
let ok = 1
";
    let (f, d) = parse(src);
    let lines: Vec<usize> = d.iter().map(|d| src[..d.span.lo as usize].matches('\n').count() + 1).collect();
    assert_eq!(lines, vec![1, 3, 5, 8, 12, 16, 17], "{}", fmt_diags(src, &d));
    // the last declaration survived
    let last = f.items.last().unwrap();
    assert_eq!(item(last), "(let ok = 1)");
    // struct S still has both proper members
    let s = f.items.iter().find(|i| matches!(i.kind, rustyswift_syntax::ast::ItemKind::Struct(_))).unwrap();
    assert_eq!(item(s), "(struct S [(var x: Int) (func g () {})])");
}

#[test]
fn error_expression_nodes() {
    let (f, d) = parse("let x = )\nlet y = 2");
    assert_eq!(d.len(), 1);
    assert_eq!(f.items.len(), 2);
    assert_eq!(item(&f.items[0]), "(let x = <error>)");
}

#[test]
fn no_panics_or_hangs_on_truncated_input() {
    let mut sources = Vec::new();
    for dir in ["../../examples", "../../tests/run"] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if e.path().extension().is_some_and(|x| x == "swift") {
                    sources.push(std::fs::read_to_string(e.path()).unwrap());
                }
            }
        }
    }
    sources.push("func f<T: P>(x: [T]) -> T? where T.A == Int { switch x { case .a(let y): \"\\(y)\" default: break } }".into());
    for src in &sources {
        let bytes: Vec<usize> = (0..=src.len()).filter(|&i| src.is_char_boundary(i)).collect();
        let step = (bytes.len() / 400).max(1);
        for &cut in bytes.iter().step_by(step) {
            let _ = parse(&src[..cut]);
            // also drop a slice from the middle
            let mid = cut / 2;
            if src.is_char_boundary(mid) {
                let s = format!("{}{}", &src[..mid], &src[cut..]);
                let _ = parse(&s);
            }
        }
    }
}

#[test]
fn garbage_input_terminates() {
    for src in [
        ")))]]]}}}",
        "{{{{((((([[[[",
        "@@@@ # $ ` ' \"",
        "func func func",
        "let let let = = =",
        "case default case: :",
        "struct { enum { protocol { extension",
        "a.b.c.(.).[.]",
        "if if if { else else",
        "x < < < > > >",
        "{ [ in in ( ) -> in",
        "\"\\(\"\\(\"\\(",
        "\"\"\"",
        "switch { case",
        "init? init! init(",
        "for in where {",
    ] {
        let (_, d) = parse(src);
        assert!(!d.is_empty(), "{src:?} should produce errors");
    }
    // deep nesting is diagnosed instead of overflowing the stack
    let deep = format!("let x = {}1{}", "(".repeat(5000), ")".repeat(5000));
    let (_, d) = parse(&deep);
    assert!(d.iter().any(|d| d.message.contains("nested too deeply")));
}
