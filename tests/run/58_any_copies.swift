// any P is copyable for every conformer kind: structs, generic structs, enums, classes and
// generic classes, and through refined protocols; a struct holding any P is copyable (#201).
protocol Named { var name: String { get } }
protocol Shape: Named { func area() -> Int }
struct Sq: Shape {
    let side: Int
    var name: String { "sq" }
    func area() -> Int { side * side }
}
struct Box2<T>: Shape {
    let v: T
    let k: Int
    var name: String { "box" }
    func area() -> Int { k }
}
final class Blob: Shape {
    var size: Int
    init(size: Int) { self.size = size }
    var name: String { "blob" }
    func area() -> Int { size }
}
struct Holder {
    var shapes: [any Shape]
    var main: any Shape
}
let b = Blob(size: 7)
var shapes: [any Shape] = [Sq(side: 2), Box2(v: "x", k: 5), copy b]
print(shapes.map { $0.area() })
print(shapes[2].name)
let h = Holder(shapes: shapes, main: Sq(side: 3))
let h2 = copy h
b.size = 9
print(h2.shapes.map { $0.area() }, h2.main.area(), h.shapes.count)
let ns: [any Named] = [Sq(side: 1), copy b]
print(ns.map { $0.name })
protocol Tagged { func tag() -> String }
final class Cell<T>: Tagged {
    var value: T
    init(value: T) { self.value = value }
    func tag() -> String { "cell" }
}
struct Plain: Tagged { func tag() -> String { "plain" } }
enum Kind: Tagged {
    case a, b(Int)
    func tag() -> String { "kind" }
}
protocol Coded { var code: Int { get } }
enum NetError: Coded { case down; var code: Int { 7 } }
struct Wrap { var inner: [any Tagged]; var err: (any Coded)? }
let cell = Cell(value: 3)
let w = Wrap(inner: [copy cell, Plain(), Kind.b(2)], err: NetError.down)
let w2 = copy w
cell.value = 4
print(w2.inner.map { $0.tag() }, w2.err!.code, w.inner.count)
var d: [String: any Tagged] = ["x": Plain()]
d["y"] = Kind.a
let keys = d.keys.sorted()
for k in keys { print(k, d[k]!.tag()) }
