//! Expression parsing: precedence, newline rules, trailing closures, generics.

mod common;
use common::*;

#[test]
fn precedence() {
    assert_eq!(ex("a + b * c"), "(+ a (* b c))");
    assert_eq!(ex("a * b + c"), "(+ (* a b) c)");
    assert_eq!(ex("a - b - c"), "(- (- a b) c)");
    assert_eq!(ex("a & b + c"), "(+ (& a b) c)"); // Swift: & is multiplicative
    assert_eq!(ex("a | b * c"), "(| a (* b c))");
    assert_eq!(ex("a << 2 + 1"), "(+ (<< a 2) 1)");
    assert_eq!(ex("a + b == c && d || e"), "(|| (&& (== (+ a b) c) d) e)");
    assert_eq!(ex("a ?? b ?? c"), "(?? a (?? b c))");
    assert_eq!(ex("a ?? b == c"), "(== (?? a b) c)");
    assert_eq!(ex("0..<n + 1"), "(..< 0 (+ n 1))");
    assert_eq!(ex("x = y = z"), "(= x (= y z))");
    assert_eq!(ex("x += a * b"), "(Add= x (* a b))");
    assert_eq!(ex("c ? a : b ? d : e"), "(? c a (? b d e))");
    assert_eq!(ex("x = c ? 1 : 2"), "(= x (? c 1 2))");
    assert_eq!(ex("a == b ? x + 1 : y"), "(? (== a b) (+ x 1) y)");
    assert_eq!(ex("x as Int + 1"), "(+ (as x Int) 1)");
    assert_eq!(ex("x as? Int ?? 0"), "(?? (as? x Int) 0)");
    assert_eq!(ex("x as! [String: Int]"), "(as! x [String: Int])");
    assert_eq!(ex("x is Foo && y"), "(&& (is x Foo) y)");
    assert_eq!(ex("-a * b"), "(* (neg a) b)");
    assert_eq!(ex("!a.b"), "(not (. a b))");
    assert_eq!(ex("-x!"), "(neg (! x))");
    assert_eq!(ex("~x & 0xFF"), "(& (bitnot x) 0xFF)");
}

#[test]
fn non_associative_chains_are_errors() {
    assert_eq!(errors("a < b < c"), vec!["comparison operators cannot be chained"]);
    assert_eq!(errors("a == b == c"), vec!["comparison operators cannot be chained"]);
    assert_eq!(errors("a ..< b ..< c"), vec!["range operators cannot be chained"]);
    assert!(errors("a < b && b < c").is_empty());
}

#[test]
fn try_await_cover_binary_expression() {
    assert_eq!(ex("try a + b"), "(try (+ a b))");
    assert_eq!(ex("x = try f() + 1"), "(= x (try (+ (call f) 1)))");
    assert_eq!(ex("try? f()"), "(try? (call f))");
    assert_eq!(ex("try! f() ?? 0"), "(try! (?? (call f) 0))");
    assert_eq!(ex("await g(x)"), "(await (call g x))");
    assert_eq!(ex("try await g()"), "(try (await (call g)))");
}

#[test]
fn ownership_operators_are_contextual() {
    assert_eq!(ex("consume x"), "(consume x)");
    assert_eq!(ex("f(copy x.y)"), "(call f (copy (. x y)))");
    assert_eq!(ex("let y = borrow xs"), "(let y = (borrow xs))");
    assert_eq!(ex("consume(x)"), "(call consume x)");
    assert_eq!(ex("copy = 1"), "(= copy 1)");
    assert_eq!(sexp("consume\nx"), "consume\nx");
    assert_eq!(ex("consume (x)"), "(consume (paren x))");
}

#[test]
fn prefix_operators() {
    assert_eq!(ex("f(&x)"), "(call f (& x))");
    assert_eq!(ex("f(&xs[0])"), "(call f (& (sub xs 0)))");
    assert_eq!(ex("+x"), "(pos x)");
    assert_eq!(ex("xs[..<3]"), "(sub xs (range..< _ 3))");
    assert_eq!(ex("xs[...3]"), "(sub xs (range... _ 3))");
    assert_eq!(ex("xs[2...]"), "(sub xs (range... 2 _))");
    assert_eq!(ex("1...5"), "(... 1 5)");
}

#[test]
fn postfix_suffixes() {
    assert_eq!(ex("a.b.c(1)[2]!"), "(! (sub (call (. (. a b) c) 1) 2))");
    assert_eq!(ex("a?.b"), "(. (?chain a) b)");
    assert_eq!(ex("t.0.1"), "(. (. t 0) 1)");
    assert_eq!(ex("x.init(y)"), "(call (. x init) y)");
    assert_eq!(ex("Self.make()"), "(call (. Self make))");
    assert_eq!(ex("self.x = 1"), "(= (. self x) 1)");
    assert_eq!(ex("Self(x: 1)"), "(call Self x: 1)");
}

#[test]
fn literals() {
    assert_eq!(ex("1_000"), "1000");
    assert_eq!(ex("0x1F"), "0x1F");
    assert_eq!(ex("2.5e3"), "2.5e3");
    assert_eq!(ex("true"), "true");
    assert_eq!(ex("nil"), "nil");
    assert_eq!(ex("'c'"), "'c'");
    assert_eq!(ex("\"hi\""), "\"hi\"");
    assert_eq!(ex("$0 + $1"), "(+ $0 $1)");
    assert_eq!(ex("_ = f()"), "(= _ (call f))");
    assert_eq!(ex(".red"), ".red");
    assert_eq!(ex("f(.some(1))"), "(call f (call .some 1))");
}

#[test]
fn string_interpolation() {
    assert_eq!(ex(r#""a\(x)b""#), r#""a\(x)b""#);
    assert_eq!(ex(r#""\(a + b) and \(f("s\(t)"))""#), r#""\((+ a b)) and \((call f "s\(t)"))""#);
    // spans inside interpolations are absolute
    let src = r#"let s = "v=\(foo.bar)""#;
    let f = parse_ok(src);
    let rustyswift_syntax::ast::ItemKind::Var(v) = &f.items[0].kind else { panic!() };
    let init = v.init.as_ref().unwrap();
    assert_eq!(&src[init.span.lo as usize..init.span.hi as usize], r#""v=\(foo.bar)""#);
    let rustyswift_syntax::ast::ExprKind::Str(parts) = &init.kind else { panic!() };
    let rustyswift_syntax::ast::StrPart::Interp(e) = &parts[1] else { panic!() };
    assert_eq!(&src[e.span.lo as usize..e.span.hi as usize], "foo.bar");
    // errors inside interpolations point into the string
    let src = r#"let s = "\(a +)""#;
    let (_, d) = parse(src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(&src[d[0].span.lo as usize..d[0].span.hi as usize], "");
    assert_eq!(d[0].span.lo as usize, src.find(")\"").unwrap());
}

#[test]
fn tuples_parens_arrays_dicts() {
    assert_eq!(ex("()"), "(tuple )");
    assert_eq!(ex("(a)"), "(paren a)");
    assert_eq!(ex("(a,)"), "(tuple a)");
    assert_eq!(ex("(a, b)"), "(tuple a b)");
    assert_eq!(ex("(x: 1, y: 2)"), "(tuple x: 1 y: 2)");
    assert_eq!(ex("[]"), "[]");
    assert_eq!(ex("[1, 2, 3,]"), "[1 2 3]");
    assert_eq!(ex("[:]"), "[:]");
    assert_eq!(ex("[\"a\": 1, \"b\": 2]"), "[\"a\": 1 \"b\": 2]");
    assert_eq!(ex("[\n  1,\n  2\n]"), "[1 2]");
}

#[test]
fn calls_with_labels() {
    assert_eq!(ex("f(x: 1, 2)"), "(call f x: 1 2)");
    assert_eq!(ex("move(from: a, to: b)"), "(call move from: a to: b)");
    assert_eq!(ex("f(in: x, for: y)"), "(call f in: x for: y)");
    assert_eq!(ex("f(\n  a,\n  b\n)"), "(call f a b)");
}

#[test]
fn rust_macros_and_pound_forms() {
    // `#name(…)` and `#path.name(…)` are calls of a macro name (#427)
    assert_eq!(ex("#vec(1, 2)"), "(call #vec 1 2)");
    assert_eq!(ex("#std.vec(1)"), "(call #std.vec 1)");
    assert_eq!(ex("#serde_json.json(x).to_string()"), "(call (. (call #serde_json.json x) to_string))");
    assert_eq!(ex("#format(\"{a}\", a: x)"), "(call #format \"{a}\" a: x)");
    assert_eq!(ex("#matches(x, case .some(1))"), "(call #matches x (case (.some (lit 1))))");
    // Swift's own forms are single names: `#line.description` is a member of `#line`
    assert_eq!(ex("#line"), "#line");
    assert_eq!(ex("#line.description"), "(. #line description)");
    assert_eq!(sexp("func greet(name: String, _ n: Int) -> String { #function }"), "(func greet ([name name: String] [_ n: Int]) -> String {#function[greet(name:_:)]})");
    assert_eq!(sexp("struct S { init(a: Int) { _ = #function } }").contains("#function[init(a:)]"), true);
    assert_eq!(sexp("func f() { _ = \"\\(#function)\" }").contains("#function[f()]"), true);
    assert!(errors("# vec(1)")[0].contains("expected a macro name directly after `#`"));
    assert!(errors("#if DEBUG\nf()\n#else\ng()\n#endif\nh()").len() == 1);
    assert!(errors("if #available(macOS 10.15, *) { f() }")[0].contains("`#available` is not available"));
}

#[test]
fn newline_rules() {
    // `(` on a new line is not a call
    assert_eq!(sexp("a\n(b)"), "a\n(paren b)");
    assert_eq!(sexp("a\n[1]"), "a\n[1]");
    // `.member` continues on the next line
    assert_eq!(sexp("x\n  .foo()\n  .bar"), "(. (call (. x foo)) bar)");
    // binary operators with whitespace on both sides continue
    assert_eq!(sexp("x\n  + y"), "(+ x y)");
    // prefix operator at line start is a new statement
    assert_eq!(sexp("x\n-y"), "x\n(neg y)");
    // return operand only on the same line
    assert_eq!(sexp("func f() {\n  return\n  x\n}"), "(func f () {(return) x})");
    assert_eq!(sexp("func f() -> Int { return x }"), "(func f () -> Int {(return x)})");
    // break label only on the same line
    assert_eq!(sexp("while true {\n break\n outer\n}"), "(while true {(break) outer})");
}

#[test]
fn trailing_closures() {
    assert_eq!(ex("xs.map { $0 * 2 }"), "(call (. xs map) (closure {(* $0 2)}))");
    assert_eq!(ex("f(1) { x }"), "(call f 1 (closure {x}))");
    assert_eq!(
        ex("f { a } onError: { b } done: { c }"),
        "(call f (closure {a}) onError: (closure {b}) done: (closure {c}))"
    );
    assert_eq!(ex("xs.reduce(0) { acc, x in acc + x }"), "(call (. xs reduce) 0 (closure (acc x) {(+ acc x)}))");
    // no trailing closure in condition positions
    assert_eq!(ex("if x { y }"), "(if x {y})");
    assert_eq!(ex("if f(x) { y }"), "(if (call f x) {y})");
    assert_eq!(ex("while a.b { c }"), "(while (. a b) {c})");
    assert_eq!(ex("for x in xs { y }"), "(for x in xs {y})");
    assert_eq!(ex("switch x { default: break }"), "(switch x [default: (break)])");
    assert_eq!(ex("guard let x = f() else { return }"), "(guard (let x = (call f)) else {(return)})");
    // ... but inside parentheses they are allowed again
    assert_eq!(ex("if xs.contains(where: { $0 > 1 }) { y }"), "(if (call (. xs contains) where: (closure {(> $0 1)})) {y})");
    assert_eq!(ex("if (xs.map { $0 }).isEmpty { y }"), "(if (. (paren (call (. xs map) (closure {$0}))) isEmpty) {y})");
    // `{` on the next line is not a trailing closure
    assert_eq!(sexp("f()\n{ x }()"), "(call f)\n(call (closure {x}))");
}

#[test]
fn closures() {
    assert_eq!(ex("{ x in x }"), "(closure (x) {x})");
    assert_eq!(ex("{ a, b in a + b }"), "(closure (a b) {(+ a b)})");
    assert_eq!(ex("{ (a: Int, b) -> Int in a }"), "(closure (a: Int b) -> Int {a})");
    assert_eq!(ex("{ (x: inout Int) in x += 1 }"), "(closure (x: inout Int) {(Add= x 1)})");
    assert_eq!(ex("{ [x, y] in x }"), "(closure [x y] {x})");
    assert_eq!(ex("{ [x] in }"), "(closure [x] {})");
    assert_eq!(ex("{ () throws -> Int in 1 }"), "(closure () throws -> Int {1})");
    assert_eq!(ex("{ _ in 0 }"), "(closure (_) {0})");
    assert_eq!(ex("{ print(x); y }"), "(closure {(call print x) y})");
    assert_eq!(ex("{ (x) }"), "(closure {(paren x)})");
    assert_eq!(ex("xs.map {\n  x in x\n}"), "(call (. xs map) (closure (x) {x}))");
}

#[test]
fn generic_args_vs_less_than() {
    assert_eq!(ex("a < b"), "(< a b)");
    assert_eq!(ex("f<Int>(x)"), "(call f<Int> x)");
    assert_eq!(ex("Array<Int>()"), "(call Array<Int>)");
    assert_eq!(ex("Dictionary<String, [Int]>()"), "(call Dictionary<String [Int]>)");
    assert_eq!(ex("Array<Array<Int>>()"), "(call Array<Array<Int>>)");
    assert_eq!(ex("Stack<Int>.make()"), "(call (. Stack<Int> make))");
    assert_eq!(ex("if a < b, c > d { }"), "(if (< a b) (> c d) {})");
    assert_eq!(ex("a < b && c > d"), "(&& (< a b) (> c d))");
    assert_eq!(ex("(a < b, c > d)"), "(tuple (< a b) (> c d))");
    assert_eq!(ex("x < y ? 1 : 2"), "(? (< x y) 1 2)");
    // after a dotted path (#442)
    assert_eq!(ex("std.collections.BTreeMap<String, Int>()"), "(call (. (. std collections) BTreeMap)<String Int>)");
    assert_eq!(ex("mpsc.channel<Int>()"), "(call (. mpsc channel)<Int>)");
    assert_eq!(ex("a.b < c.d"), "(< (. a b) (. c d))");
    assert_eq!(ex("if a.b < c, d > e { }"), "(if (< (. a b) c) (> d e) {})");
    assert_eq!(ex("f().x < y"), "(< (. (call f) x) y)");
}

#[test]
fn if_and_switch_expressions() {
    assert_eq!(ex("let k = if a { 1 } else { 2 }"), "(let k = (if a {1} else {2}))");
    assert_eq!(ex("if a { } else if b { } else { }"), "(if a {} else (if b {} else {}))");
    assert_eq!(
        ex("let s = switch x { case 1: \"one\" default: \"many\" }"),
        "(let s = (switch x [case (lit 1): \"one\"] [default: \"many\"]))"
    );
}

#[test]
fn conditions() {
    assert_eq!(ex("if let x = a, var y = b, c { }"), "(if (let x = a) (var y = b) c {})");
    assert_eq!(ex("if let x, let y { }"), "(if (let x) (let y) {})");
    assert_eq!(ex("if let x: Int = a { }"), "(if (let x: Int = a) {})");
    assert_eq!(ex("if case .some(let v) = opt, v > 0 { }"), "(if (case (.some (let v)) = opt) (> v 0) {})");
    assert_eq!(ex("while let top = stack.pop() { }"), "(while (let top = (call (. stack pop))) {})");
}

#[test]
fn misspaced_operators() {
    assert_eq!(errors("a -b"), vec!["`-` is used as a binary operator but has whitespace on one side only"]);
    assert_eq!(errors("a- b"), vec!["`-` is used as a binary operator but has whitespace on one side only"]);
    assert_eq!(errors("x = - 1"), vec!["unary operator `-` cannot be separated from its operand"]);
}
