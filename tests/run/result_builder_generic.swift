// A SwiftUI-like view builder (result builders, SE-0289): generic `buildBlock` overloads of
// fixed arity that build a different type for each count, generic `buildEither` and
// `buildOptional`, an initializer and a generic function whose builder closure gives a generic
// parameter its type.

protocol View {
    func render() -> String
}
struct Text: View {
    var s: String
    init(_ s: String) { self.s = s }
    func render() -> String { s }
}
struct Pair<A: View, B: View>: View {
    var a: A
    var b: B
    func render() -> String { "(" + a.render() + " " + b.render() + ")" }
}
struct Triple<A: View, B: View, C: View>: View {
    var a: A
    var b: B
    var c: C
    func render() -> String { "(" + a.render() + " " + b.render() + " " + c.render() + ")" }
}
struct Empty: View {
    func render() -> String { "" }
}
enum Either<F: View, S: View>: View {
    case first(F)
    case second(S)
    func render() -> String {
        switch self {
        case .first(let f): return f.render()
        case .second(let s): return s.render()
        }
    }
}
struct Maybe<V: View>: View {
    var v: V?
    func render() -> String { v?.render() ?? "nothing" }
}

@resultBuilder
struct ViewBuilder {
    static func buildBlock() -> Empty { Empty() }
    static func buildBlock<V: View>(_ v: V) -> V { v }
    static func buildBlock<A: View, B: View>(_ a: A, _ b: B) -> Pair<A, B> { Pair(a: a, b: b) }
    static func buildBlock<A: View, B: View, C: View>(_ a: A, _ b: B, _ c: C) -> Triple<A, B, C> { Triple(a: a, b: b, c: c) }
    static func buildEither<F: View, S: View>(first: F) -> Either<F, S> { .first(first) }
    static func buildEither<F: View, S: View>(second: S) -> Either<F, S> { .second(second) }
    static func buildOptional<V: View>(_ v: V?) -> Maybe<V> { Maybe(v: v) }
}

struct VStack<Content: View>: View {
    var content: Content
    init(@ViewBuilder content: () -> Content) { self.content = content() }
    func render() -> String { "V" + content.render() }
}

func show<V: View>(@ViewBuilder _ f: () -> V) { print(f().render()) }

let on = true
show {
    Text("a")
    Text("b")
}
show {
    Text("x")
    if on { Text("y") } else { VStack { Text("z"); Text("w") } }
    if !on { Text("q") }
}
show { }
