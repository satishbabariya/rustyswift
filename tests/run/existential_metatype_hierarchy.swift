// `any P.Type` holding a class of a hierarchy: its required initializers make an object of the
// dynamic class, and `type(of: x)` of an `any P` is the dynamic class.
struct Bad: Error {}
protocol Shape {
    init(size: Int)
    init?(text: String)
    init(checked: Int) throws
    var area: Int { get }
}
extension Shape { static func named() -> String { "shape" } }
class Base: Shape {
    let s: Int
    required init(size: Int) { s = size }
    required init?(text: String) { guard let n = Int(text) else { return nil }; s = n }
    required init(checked: Int) throws { if checked < 0 { throw Bad() }; s = checked }
    var area: Int { s }
}
class Mid: Base { override var area: Int { s * 10 } }
class Leaf: Mid { override var area: Int { s * 100 } }
func check(_ t: any Shape.Type, _ n: Int) -> String {
    do { return "\(try t.init(checked: n).area)" } catch { return "threw" }
}
let b: Base = Leaf(size: 1)
let shapes: [any Shape] = [b, Mid(size: 2), Base(size: 3)]
for x in shapes {
    let t = type(of: x)
    print(t, x.area, t.init(size: 2).area, t.init(text: "4")?.area ?? -1, t.init(text: "z")?.area ?? -1, check(t, 5), check(t, -1), t.named())
}
let ms: [any Shape.Type] = [Mid.self, Leaf.self]
print(ms.map { $0.init(size: 1).area })

protocol Figure { init(size: Int); var area: Int { get } }
class Root: Figure {
    let s: Int
    required init(size: Int) { s = size }
    var area: Int { s }
}
class Child: Root {
    override var area: Int { s * 10 }
}
struct Square: Figure { let s: Int; init(size: Int) { s = size }; var area: Int { s * s } }
let fs: [any Figure.Type] = [Root.self, Child.self, Square.self]
for t in fs { print(t, t.init(size: 2).area) }
let rk: Root.Type = Child.self
let fe: any Figure.Type = rk
print(fe, fe.init(size: 3).area)
func up<T: Root>(_ t: T.Type) -> any Figure.Type { t }
print(up(Child.self).init(size: 4).area)
let ys: [any Figure] = [Child(size: 1), Square(size: 2)]
for x in ys { print(type(of: x), type(of: x).init(size: 5).area) }
