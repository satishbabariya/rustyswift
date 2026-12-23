// generic requirements of a class-constrained protocol, met by a final class, a hierarchy and
// called through `T: Cache`; `any Cache` calls the members without type parameters
protocol Cache: AnyObject {
    var count: Int { get }
    func echo<T>(_ x: T) -> T
    func has<T: Equatable>(_ xs: [T], _ x: T) -> Bool
    func pairs<K: Hashable, V>(_ d: [K: V]) -> Int
}
extension Cache {
    func twice<T>(_ x: T) -> [T] { [echo(x), echo(x)] }
}
final class Mem: Cache {
    var count = 0
    func echo<T>(_ x: T) -> T { count += 1; return x }
    func has<T: Equatable>(_ xs: [T], _ x: T) -> Bool { xs.contains(x) }
    func pairs<K: Hashable, V>(_ d: [K: V]) -> Int { d.count }
}
class Node: Cache {
    var count: Int { 7 }
    func echo<T>(_ x: T) -> T { x }
    func has<T: Equatable>(_ xs: [T], _ x: T) -> Bool { false }
    func pairs<K: Hashable, V>(_ d: [K: V]) -> Int { -1 }
}
final class Leaf: Node {
    override func has<T: Equatable>(_ xs: [T], _ x: T) -> Bool { xs.first == x }
}
func run<C: Cache>(_ c: C) {
    print(c.echo(5) + 1, c.has([1, 2], 2), c.pairs(["a": 1]), c.twice("x"))
}
let m = Mem()
run(m); run(Node()); run(Leaf())
print(m.count, m.echo("s"), m.count)
let n: Node = Leaf()
print(n.has([3], 3), n.echo(2.5))
let cs: [any Cache] = [m, Node(), Leaf()]
for c in cs { print(c.count) }
