// `self` (or a `Self`) where `any P` is expected in an extension of a class-constrained
// protocol: the object's own reference (the same object, not a copy); `x as? Self` there
// by `self`'s class
protocol Node: AnyObject {
    var name: String { get }
    func copy() -> Self
    func merged(with next: Self) -> Self?
}
final class Registry {
    var nodes: [any Node] = []
    weak var last: (any Node)?
}
extension Node {
    func register(in r: Registry) { r.nodes.append(self); r.last = self }
    func me() -> any Node { self }
    func dup() -> any Node { copy() }
    func maybeDup(_ yes: Bool) -> (any Node)? { yes ? copy() : nil }
    func absorbing(_ next: any Node) -> (any Node)? {
        guard let n = next as? Self else { return nil }
        return merged(with: n)
    }
}
final class Leaf: Node {
    let name: String
    init(_ n: String) { name = n }
    func copy() -> Leaf { Leaf(name + "'") }
    func merged(with next: Leaf) -> Leaf? { Leaf(name + "+" + next.name) }
    func selfRegister(_ r: Registry) { register(in: r) }
}
final class Branch: Node {
    let name = "branch"
    func copy() -> Branch { Branch() }
    func merged(with next: Branch) -> Branch? { nil }
}
let r = Registry()
let a = Leaf("a")
a.register(in: r)
let e: any Node = Leaf("b")
e.register(in: r)
a.selfRegister(r)
print(r.nodes.map(\.name), r.nodes[0] === a, r.nodes[1] === e, r.last === a)
print(a.me() === a, e.me() === e, a.dup() === a, a.dup().name, e.maybeDup(true)?.name ?? "-", e.maybeDup(false) == nil)
print(a.absorbing(e)?.name ?? "-", e.absorbing(a)?.name ?? "-", a.absorbing(Branch())?.name ?? "-", Branch().absorbing(a)?.name ?? "-")
