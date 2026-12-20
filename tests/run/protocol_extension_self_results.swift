// A protocol extension's method returning `Self` (`[Self]`, `Self?`): on a class it returns the
// receiver's class (the class's reference is the `Self` it is called on), on a struct the struct.
protocol Named { var name: String { get } }
extension Named {
    func me() -> Self { self }
    func pair() -> [Self] { [self, self] }
    func maybe(_ b: Bool) -> Self? { b ? self : nil }
    func label() -> String { "<\(name)>" }
}
class Node: Named {
    var name: String
    init(name: String) { self.name = name }
}
class Leaf: Node { func leafOnly() -> String { "leaf " + name } }
final class Solo: Named {
    let name = "solo"
    func soloOnly() -> String { "only " + name }
}
struct S: Named { var name: String }
let l = Leaf(name: "a")
print(l.me().leafOnly(), l.label(), Node(name: "n").me().name)
print(l.pair().map { $0.leafOnly() }, l.maybe(true)?.leafOnly() ?? "-", l.maybe(false)?.leafOnly() ?? "-")
print(S(name: "s").pair().count, S(name: "t").me().name, Solo().me().soloOnly(), Solo().pair().count)
let n: Node = l
print(n.me().name, type(of: n.me()), n.pair().count)
func gen<T: Named>(_ t: T) -> [T] { t.pair() + [t.me()] }
print(gen(l).map { $0.leafOnly() }, gen(S(name: "x")).map { $0.name }, gen(Solo()).count)
