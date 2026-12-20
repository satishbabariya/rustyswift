// Methods and type members returning `Self` (or `Self?`) declared in a superclass: the call has
// the receiver's class, as in Swift (`let t: Tri = Tri.make()`, `sub.copy().subOnly()`).
class Shape {
    var name: String
    required init() { name = "shape" }
    func copy() -> Self { let c = Self(); c.name = name + "'"; return c }
    func configured() -> Self { name += "+"; return self }
    class func make() -> Self { Self() }
    func maybe(_ b: Bool) -> Self? { b ? self : nil }

}
class Tri: Shape {
    required init() { super.init(); name = "tri" }
    func corners() -> Int { 3 }
}
let t: Tri = Tri.make()
print(t.corners(), Tri.make().corners(), t.name)
let s: Tri = t.copy()
print(s.name, t.configured().corners(), t.configured().copy().name)
print(t.maybe(true)?.corners() ?? 0, t.maybe(false)?.corners() ?? 0)

let sh: Shape = Tri()
print(sh.copy().name, type(of: sh.copy()))

enum E: Error { case bad }
class Node {
    var name: String
    required init(name: String) { self.name = name }
    func renamed(_ n: String) -> Self { Self(name: n) }
    func copy() -> Self { Self(name: name) }
    func checked(_ ok: Bool) throws -> Self { if !ok { throw E.bad }; return self }
    class func named(_ n: String) -> Self { Self(name: n) }
    func again() -> Self { self }
}
class Leaf: Node {
    func leafOnly() -> String { "leaf " + name }
    override func copy() -> Self { Self(name: name + "*") }
    func selfCalls() -> String { copy().leafOnly() + "/" + again().leafOnly() }
}
class Mid: Node {
    func midOnly() -> String { "mid " + name }
}
final class Low: Mid {}
let l = Leaf(name: "a")
print(l.renamed("b").leafOnly(), l.copy().leafOnly())
print(Leaf.named("n").leafOnly(), l.selfCalls())
let m: Mid = Low(name: "m")
print(m.copy().midOnly(), type(of: m.copy()), Mid.named("q").midOnly())
let ol: Leaf? = l
print(ol?.copy().leafOnly() ?? "none", ol?.again().leafOnly() ?? "none")
do { print(try l.checked(true).leafOnly()); _ = try l.checked(false) } catch { print("caught", error) }
let mt: Mid.Type = Low.self
print(mt.named("z").midOnly(), type(of: mt.named("z")))
let tl: Leaf? = try? l.checked(true)
print(tl?.leafOnly() ?? "nil", (try? l.checked(false))?.leafOnly() ?? "nil", try! l.checked(true).leafOnly())

class Box<T> {
    var v: T
    required init(_ v: T) { self.v = v }
    func again() -> Self { self }
    func copy() -> Self { again() }
}
class IntBox: Box<Int> { func doubled() -> Int { v * 2 } }
class Sub<T>: Box<T> { func tag() -> String { "sub \(v)" } }
let b = IntBox(21)
print(b.again().doubled(), b.copy().doubled(), Sub("x").copy().tag())

// `try?` where an optional is expected: the call is the value `try?` makes optional
final class Counter {
    var n = 0
    func next() throws -> Int { n += 1; if n > 2 { throw E.bad }; return n }
}
let counter = Counter()
let c1: Int? = try? counter.next()
let c2: Int? = try? counter.next()
let c3: Int? = try? counter.next()
print(c1 ?? -1, c2 ?? -1, c3 ?? -1)
