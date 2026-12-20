// `Self` in a class without superclass or subclasses, generic or not: `-> Self`, `Self(v)`,
// `Self.init(v)`, `self` as `Self`, and `type(of: x).init(…)`.
class Box<T> {
    var v: T
    required init(_ v: T) { self.v = v }
    func copy() -> Self { Self(v) }
    func copy2() -> Self { Self.init(v) }
    func copy3() -> Box<T> { type(of: self).init(v) }
    class func make(_ v: T) -> Self { Self(v) }
}
final class GLeaf<T> {
    var v: T
    init(_ v: T) { self.v = v }
    func copy() -> Self { Self(v) }
}
let bx = Box(3)
print(bx.copy().v, bx.copy2().v, bx.copy3().v, Box<String>.make("s").v, GLeaf(4).copy().v)
final class Leaf2 {
    var v: Int
    init(_ v: Int) { self.v = v }
    func copy() -> Self { Self(v) }
    func me() -> Self { self }
}
print(Leaf2(4).copy().v, Leaf2(5).me().v)
class Pair<A, B> {
    let a: A
    let b: B
    required init(_ a: A, _ b: B) { self.a = a; self.b = b }
    func swapped() -> Pair<B, A> { Pair<B, A>(b, a) }
    func again() -> Self { Self(a, b) }
    func maybe(_ ok: Bool) -> Self? { ok ? self : nil }
    static func of(_ a: A, _ b: B) -> Self { Self.init(a, b) }
    func same() -> Self { self }
}
final class Counter {
    var n: Int
    init(n: Int) { self.n = n }
    func next() -> Self { Self(n: n + 1) }
    class func zero() -> Counter { Counter(n: 0) }
}
let p = Pair(1, "x")
let q = type(of: p).init(2, "y")
print(p.again().b, p.maybe(true)?.a ?? 0, p.maybe(false)?.a ?? 0, Pair<Int, Int>.of(3, 4).b, q.a, q.b, p.same() === p, p.swapped().a)
print(Counter(n: 1).next().next().n, type(of: Counter.zero()).init(n: 9).n)
