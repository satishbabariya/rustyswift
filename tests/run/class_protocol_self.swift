// A class-constrained protocol's requirements taking and returning `Self` (`class_self.rs`):
// on a final class, a hierarchy (the witness taking the base class), generic code, `any P`.
protocol Node: AnyObject {
    var name: String { get }
    var parent: Self? { get }
    func same(_ other: Self) -> Bool
    func me() -> Self
    func pick(_ a: Self, _ b: Self?) -> Self
}
class Base: Node {
    let name: String
    var up: Base?
    init(_ n: String, _ up: Base? = nil) { name = n; self.up = up }
    var parent: Self? { up == nil ? nil : self }
    func same(_ other: Base) -> Bool { other === self }
    func me() -> Self { self }
    func pick(_ a: Base, _ b: Base?) -> Self { print("pick", (b ?? a).name); return self }
    func kind() -> String { "base" }
}
class Sub: Base {
    override func me() -> Self { print("sub.me"); return self }
    override func kind() -> String { "sub" }
}
final class Leaf: Node {
    let name: String
    var parent: Leaf? { nil }
    init(_ n: String) { name = n }
    func same(_ other: Leaf) -> Bool { other.name == name }
    func me() -> Leaf { self }
    func pick(_ a: Leaf, _ b: Leaf?) -> Leaf { b ?? a }
}
func gen<T: Node>(_ t: T) -> T {
    let m = t.me()
    print(t.name, m.same(t), t.parent?.name ?? "-", t.pick(t, nil).name)
    return m
}
let b = Base("b")
let s = Sub("s", b)
let l = Leaf("l")
print(gen(b).name, gen(s).kind(), gen(l).name)
let sub2: Sub = s.me()
print(sub2.kind(), s.same(b), b.same(b))
let xs: [any Node] = [b, s, l]
for x in xs { print(x.me().name, x.parent?.name ?? "-") }
let asBase: Base = s
print(gen(asBase).kind())
protocol Grouped: AnyObject { func siblings() -> [Self]; var id: Int { get } }
final class G: Grouped { let id: Int; init(_ i: Int) { id = i }; func siblings() -> [G] { [G(id + 1), self] } }
func sibs<T: Grouped>(_ t: T) -> [Int] { t.siblings().map { $0.id } }
let gs: any Grouped = G(5)
print(sibs(G(1)), gs.siblings().map { $0.id })
