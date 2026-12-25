//! Declarations, statements, patterns and types.

mod common;
use common::*;

#[test]
fn imports_and_typealias() {
    assert_eq!(sexp("import Foundation\nimport A.B.C"), "(import Foundation)\n(import A B C)");
    assert_eq!(sexp("typealias Pair<T> = (T, T)"), "(typealias Pair<T> (tuple T T))");
}

#[test]
fn functions() {
    assert_eq!(sexp("func f() {}"), "(func f () {})");
    assert_eq!(
        sexp("func f(_ x: Int, to y: Int, z: Int = 3) -> Int { x }"),
        "(func f ([_ x: Int] [to y: Int] [z z: Int = 3]) -> Int {x})"
    );
    assert_eq!(
        sexp("func g(a: inout [Int], b: borrowing String, c: consuming Box<T>) {}"),
        "(func g ([a a: inout [Int]] [b b: borrowing String] [c c: consuming Box<T>]) {})"
    );
    assert_eq!(sexp("func h(_: Int) {}"), "(func h ([_ _: Int]) {})");
    assert_eq!(sexp("func h(for x: Int, in y: Int) {}"), "(func h ([for x: Int] [in y: Int]) {})");
    assert_eq!(errors("func h(in: Int) {}"), vec!["keyword `in` cannot be used as a parameter name"]);
    assert_eq!(
        sexp("func m<T: P & Q, U>(x: T) async throws -> U where U: R, T.Item == Int {}"),
        "(func m<T: P Q U> where U: R T.Item == Int ([x x: T]) async throws -> U {})"
    );
    assert_eq!(sexp("func t() throws(MyError) {}"), "(func t () throws(MyError) {})");
    assert_eq!(sexp("static func make() -> Self { Self() }"), "static (func make () -> Self {(call Self)})");
    assert_eq!(sexp("public mutating func grow() {}"), "public mutating (func grow () {})");
}

#[test]
fn initializers() {
    // (in a type: Swift's "initializers may only be declared within a type" at the top level)
    assert_eq!(sexp("struct S { init(x: Int) { self.x = x } }"), "(struct S [(init ([x x: Int]) {(= (. self x) x)})])");
    assert_eq!(sexp("struct S { init?(raw: Int) throws {} }"), "(struct S [(init? ([raw raw: Int]) throws {})])");
    assert_eq!(errors("init() {}"), vec!["initializers may only be declared within a type"]);
}

#[test]
fn variables() {
    assert_eq!(sexp("let x = 1"), "(let x = 1)");
    assert_eq!(sexp("var x: Int"), "(var x: Int)");
    assert_eq!(sexp("let (a, b) = t"), "(let (tuple a b) = t)");
    assert_eq!(sexp("let (a, b): (Int, Int) = t"), "(let (tuple a b): (tuple Int Int) = t)");
    assert_eq!(sexp("var a = 1, b = 2"), "(var a = 1)\n(var b = 2)");
    assert_eq!(sexp("let _ = f()"), "(let _ = (call f))");
    assert_eq!(sexp("var area: Double { w * h }"), "(var area: Double get {(* w h)})");
    assert_eq!(sexp("var area: Double {\n  get { w * h }\n}"), "(var area: Double get {(* w h)})");
    assert_eq!(sexp("var area: Double {\n  let a = w\n  return a\n}"), "(var area: Double get {(let a = w) (return a)})");
    assert_eq!(sexp("let f = xs.map { $0 }"), "(let f = (call (. xs map) (closure {$0})))");
}

#[test]
fn structs() {
    assert_eq!(
        sexp("@derive(Debug, Clone)\npublic struct P<T>: Equatable, ~Copyable where T: Hashable {\n  var x: T\n  static let zero = 0\n}"),
        "@derive(Debug Clone) public (struct P<T> where T: Hashable: Equatable ~Copyable [(var x: T) static (let zero = 0)])"
    );
    assert_eq!(sexp("struct E {}"), "(struct E [])");
    assert_eq!(sexp("struct S { var a: Int; var b: Int }"), "(struct S [(var a: Int) (var b: Int)])");
}

#[test]
fn enums() {
    assert_eq!(
        sexp("enum Shape {\n  case circle(radius: Double)\n  case rect(Double, Double), point\n  indirect case pair(Shape, Shape)\n  func area() -> Double { 0.0 }\n}"),
        "(enum Shape [(case circle(radius: Double)) (case rect(Double Double)) (case point) (indirect case pair(Shape Shape))] [(func area () -> Double {0.0})])"
    );
    assert_eq!(
        sexp("enum Dir: Int { case north = 1, south = -1 }"),
        "(enum Dir: Int [(case north = 1) (case south = (neg 1))] [])"
    );
    assert_eq!(sexp("indirect enum Tree { case leaf }"), "indirect (enum Tree [(case leaf)] [])");
}

#[test]
fn protocols_and_extensions() {
    assert_eq!(
        sexp("protocol Shape: Named {\n  associatedtype Unit: Numeric = Double\n  var area: Double { get }\n  func scale(by f: Double) -> Self\n  static func make() -> Self\n  init(x: Int)\n  mutating func reset()\n}"),
        "(protocol Shape: Named [(associatedtype Unit: Numeric = Double) (var area: Double) (func scale ([by f: Double]) -> Self) static (func make () -> Self) (init ([x x: Int])) mutating (func reset ())])"
    );
    assert_eq!(
        sexp("extension Array: Summable where Element: Numeric {\n  func sum() -> Element { 0 }\n}"),
        "(extension Array: Summable where Element: Numeric [(func sum () -> Element {0})])"
    );
    assert_eq!(sexp("extension Stack<Int> {}"), "(extension Stack<Int> [])");
}

#[test]
fn statements() {
    assert_eq!(sexp("guard x > 0 else { return }"), "(guard (> x 0) else {(return)})");
    assert_eq!(sexp("repeat { i += 1 } while i < 10"), "(repeat {(Add= i 1)} while (< i 10))");
    assert_eq!(sexp("for (i, x) in xs.enumerated() where i > 0 { }"), "(for (tuple i x) in (call (. xs enumerated)) where (> i 0) {})");
    assert_eq!(sexp("for _ in 0..<3 { }"), "(for _ in (..< 0 3) {})");
    assert_eq!(sexp("outer: for x in xs { break outer }"), "(outer: for x in xs {(break outer)})");
    assert_eq!(sexp("l: while true { continue l }"), "(l: while true {(continue l)})");
    assert_eq!(sexp("l: repeat { } while c"), "(l: repeat {} while c)");
    assert_eq!(sexp("sw: switch x { default: break sw }"), "(sw: (switch x [default: (break sw)]))");
    assert_eq!(sexp("throw MyError.bad"), "(throw (. MyError bad))");
    assert_eq!(sexp("defer { close() }"), "(defer {(call close)})");
    assert_eq!(sexp("a = 1; b = 2"), "(= a 1)\n(= b 2)");
    assert_eq!(sexp("func f() { let x = 1; struct L {} }"), "(func f () {(let x = 1) (struct L [])})");
}

#[test]
fn do_catch() {
    assert_eq!(
        sexp("do { try f() } catch .bad(let c) where c > 1 { } catch let e { } catch { }"),
        "(do {(try (call f))} (catch (.bad (let c)) where (> c 1) {}) (catch (let e) {}) (catch {}))"
    );
    assert_eq!(sexp("do {\n} catch MyError.empty {\n}"), "(do {} (catch (MyError.empty) {}))");
    assert_eq!(sexp("do {\n}\ncatch {\n}"), "(do {} (catch {}))");
}

#[test]
fn switch_patterns() {
    let src = "switch v {
case .circle(let r), .square(side: let r):
    f(r)
case Shape.rect(width: let w, height: _) where w > 1:
    g()
case let .pair(a, b):
    h()
case (0, _), (_, 0):
    break
case 1...5, ..<0, 10...:
    break
case \"a\", 'b', -1, 2.5, true, nil:
    break
case let x?:
    break
case .some(nil):
    break
case is Int:
    break
case x:
    break
default:
    return
}";
    assert_eq!(
        sexp(src),
        "(switch v \
[case (.circle (let r)), (.square side: (let r)): (call f r)] \
[case (Shape.rect width: (let w) height: _) where (> w 1): (call g)] \
[case (let (.pair a b)): (call h)] \
[case (tuple (lit 0) _), (tuple _ (lit 0)): (break)] \
[case (range... 1 5), (range..< _ 0), (range... 10 _): (break)] \
[case (lit \"a\"), (lit 'b'), (lit (neg 1)), (lit 2.5), (lit true), (lit nil): (break)] \
[case (let x?): (break)] \
[case (.some (lit nil)): (break)] \
[case (is Int): (break)] \
[case (lit x): (break)] \
[default: (return)])"
    );
}

#[test]
fn types() {
    let t = |s: &str| {
        let f = parse_ok(&format!("let x: {s}"));
        let rustyswift_syntax::ast::ItemKind::Var(v) = &f.items[0].kind else { panic!() };
        ty(v.ty.as_ref().unwrap())
    };
    assert_eq!(t("Int"), "Int");
    assert_eq!(t("[Int]"), "[Int]");
    assert_eq!(t("[String: [Int]]"), "[String: [Int]]");
    assert_eq!(t("Int??"), "Int??");
    assert_eq!(t("[Int]?"), "[Int]?");
    assert_eq!(t("(Int, String)"), "(tuple Int String)");
    assert_eq!(t("(x: Int, y: Int)"), "(tuple Int Int)");
    assert_eq!(t("()"), "(tuple )");
    assert_eq!(t("(Int)"), "Int");
    assert_eq!(t("(Int) -> Int"), "(fn (Int) -> Int)");
    assert_eq!(t("(Int, Int) async throws -> ()"), "(fn (Int Int) async throws -> (tuple ))");
    assert_eq!(t("() throws(E) -> Void"), "(fn () throws(E) -> Void)");
    assert_eq!(t("(Int) -> (Int) -> Int"), "(fn (Int) -> (fn (Int) -> Int))");
    assert_eq!(t("((Int) -> Int)?"), "(fn (Int) -> Int)?");
    assert_eq!(t("some Shape"), "(some Shape)");
    assert_eq!(t("any P & Q"), "(any P Q)");
    assert_eq!(t("P & Q"), "(& P Q)");
    assert_eq!(t("T.Element"), "T.Element");
    assert_eq!(t("Self.Item"), "Self.Item");
    assert_eq!(t("Self"), "Self");
    assert_eq!(t("Dictionary<String, Array<Int>>"), "Dictionary<String Array<Int>>");
    assert_eq!(t("Swift.Result<Int, E>"), "Swift.Result<Int E>");
    assert_eq!(t("_"), "_");
    assert_eq!(t("~Copyable"), "~Copyable");
    assert_eq!(t("Array<Array<Array<Int>>>"), "Array<Array<Array<Int>>>");
}

#[test]
fn spans_of_items_and_exprs() {
    let src = "func f() {\n  let x = a + b\n}";
    let f = parse_ok(src);
    assert_eq!(f.items[0].span.lo, 0);
    assert_eq!(f.items[0].span.hi as usize, src.len());
    let rustyswift_syntax::ast::ItemKind::Func(func) = &f.items[0].kind else { panic!() };
    let body = func.body.as_ref().unwrap();
    assert_eq!(&src[body.stmts[0].span.lo as usize..body.stmts[0].span.hi as usize], "let x = a + b");
    let src = "x = Array<Array<Int>>()";
    let f = parse_ok(src);
    let rustyswift_syntax::ast::ItemKind::Stmt(s) = &f.items[0].kind else { panic!() };
    assert_eq!(s.span.hi as usize, src.len());
}

#[test]
fn unchecked_sendable_and_nonisolated_unsafe() {
    let f = parse_ok("final class C: @unchecked Sendable { nonisolated(unsafe) var n = 0 }\nstruct S: Equatable {}\nclass D {}");
    let rustyswift_syntax::ast::ItemKind::Class(c) = &f.items[0].kind else { panic!() };
    assert!(f.items[0].mods.unchecked_sendable.is_some());
    assert_eq!(c.inherits.len(), 1);
    assert!(c.members[0].mods.nonisolated_unsafe && c.members[0].mods.is_nonisolated);
    // the attribute belongs to the class that wrote it only
    assert!(f.items[2].mods.unchecked_sendable.is_none());
    let f = parse_ok("nonisolated(unsafe) var hits = 0\nnonisolated func f() {}");
    assert!(f.items[0].mods.nonisolated_unsafe);
    assert!(f.items[1].mods.is_nonisolated && !f.items[1].mods.nonisolated_unsafe);
    assert_eq!(errors("nonisolated(safe) var x = 0"), vec!["expected `unsafe` in `nonisolated(…)`"]);
}
