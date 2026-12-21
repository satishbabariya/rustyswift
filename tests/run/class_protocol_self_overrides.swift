// `Self` requirements of class-constrained protocols: covariant `Self` results overridden in
// subclasses, a primary associated type (`any Store<Int>`), a Sendable class (`Arc`), a generic
// class, `[Self]` and `Self?` parameters met by a non-final class.
protocol Shape: AnyObject {
    var tag: String { get }
    func grown(by other: Self) -> Self
    func clone() -> Self
}
class Animal: Shape {
    var tag: String
    required init(_ t: String) { tag = t }
    func grown(by other: Animal) -> Self { Self(tag + "+" + other.tag) }
    func clone() -> Self { Self(tag) }
}
class Dog: Animal {
    override func grown(by other: Animal) -> Self { print("dog grows"); return Self("dog:" + tag + other.tag) }
    override func clone() -> Self { print("dog clone"); return Self(tag) }
    func bark() -> String { "woof " + tag }
}
final class Puppy: Dog {}
func g<T: Shape>(_ a: T, _ b: T) -> String { a.grown(by: b).clone().tag }
let d = Dog("d"), a = Animal("a"), p = Puppy("p")
print(g(a, a), g(d, d), g(p, p))
let d2: Dog = d.grown(by: a)
print(d2.bark(), d.clone().bark(), p.clone().bark())
let an: Animal = p
print(an.grown(by: d).tag, type(of: an.clone()))
let xs: [any Shape] = [a, d, p]
for x in xs { print(x.clone().tag, x.tag) }

protocol Store<Item>: AnyObject {
    associatedtype Item
    var items: [Item] { get }
    func merged(_ other: Self) -> Self
    func first() -> Self?
}
final class Bag: Store {
    var items: [Int]
    init(_ i: [Int]) { items = i }
    func merged(_ other: Bag) -> Bag { Bag(items + other.items) }
    func first() -> Bag? { items.isEmpty ? nil : Bag([items[0]]) }
}
let st: any Store<Int> = Bag([1, 2])
print(st.first()?.items ?? [], st.first()?.first()?.items.count ?? 0)
let anyS: any Store = Bag([3])
print((anyS.first()?.items.count)!)

protocol Peer: AnyObject, Sendable {
    var id: Int { get }
    func link(_ o: Self) -> Self
}
final class Peer2: Peer {
    let id: Int
    init(_ i: Int) { id = i }
    func link(_ o: Peer2) -> Peer2 { Peer2(id * 10 + o.id) }
}
func lk<T: Peer>(_ a: T, _ b: T) -> Int { a.link(b).id }
let n1 = Peer2(1), n2 = Peer2(2)
let pe: any Peer = n1
print(lk(n1, n2), n1.link(n2).id, pe.id)

class Gen<T>: Comparable2 {
    var v: T
    init(_ v: T) { self.v = v }
    func pair(_ o: Gen<T>) -> Self { print("pair", v, o.v); return self }
}
protocol Comparable2: AnyObject { func pair(_ o: Self) -> Self }
func pp<C: Comparable2>(_ c: C) -> C { c.pair(c) }
let gg = Gen(5)
print(pp(gg).v, gg.pair(Gen(6)).v)

protocol Group: AnyObject {
    var name: String { get }
    func adopt(_ xs: [Self]) -> Int
    func maybe(_ x: Self?) -> String
}
class Team: Group {
    let name: String
    init(_ n: String) { name = n }
    func adopt(_ xs: [Team]) -> Int { xs.count }
    func maybe(_ x: Team?) -> String { x?.name ?? "none" }
}
class Squad: Team {}
func run<G: Group>(_ g: G) -> String { "\(g.adopt([g, g]))" + g.maybe(nil) + g.maybe(g) }
let tm = Team("t"), sq = Squad("s")
print(run(tm), run(sq), sq.adopt([tm, sq]), sq.maybe(tm))
