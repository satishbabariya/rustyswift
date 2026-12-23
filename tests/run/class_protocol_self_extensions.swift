// A class-constrained protocol's requirements with `Self` used in its extension's methods and
// in a class's own methods (`self.same(self)`, `same(me())`), on a class with a subclass.
protocol Node: AnyObject {
    var name: String { get }
    func me() -> Self
    func same(_ o: Self) -> Bool
}
extension Node {
    func twice() -> Self { me().me() }
    func selfSame() -> Bool { same(self) && me().same(self) }
}
class A: Node {
    let name: String
    init(_ n: String) { name = n }
    func me() -> Self { self }
    func same(_ o: A) -> Bool { o === self }
    func check() -> Bool { self.same(self) && same(me()) }
}
class B: A {}
let a = A("a"), b = B("b")
print(a.twice().name, b.twice().name, a.selfSame(), b.selfSame(), a.check(), b.check())
let n: any Node = b
print(n.twice().name, n.selfSame())
