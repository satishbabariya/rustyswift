// Protocol requirements returning `Self` (and initializer requirements) met by classes with
// subclasses: a subclass inherits the conformance, and a call through `T: P` or `any P` gives
// an object of the dynamic class.
protocol Duplicable {
    var label: String { get }
    func duplicate() -> Self
    func shrunk() -> Self?
}
protocol Buildable {
    init(size: Int)
    init?(text: String)
}

class Shape: Duplicable, Buildable {
    let size: Int
    required init(size: Int) { self.size = size }
    required convenience init?(text: String) {
        guard let n = Int(text) else { return nil }
        self.init(size: n)
    }
    var label: String { "Shape(\(size))" }
    func duplicate() -> Self { Self(size: size + 1) }
    func shrunk() -> Self? { size > 1 ? Self(size: size / 2) : nil }
}
class Square: Shape {
    override var label: String { "Square(\(size))" }
    func area() -> Int { size * size }
}
final class Cube: Square {
    override var label: String { "Cube(\(size))" }
    override func duplicate() -> Self { Self(size: size * 10) }
}

func dup<T: Duplicable>(_ x: T) -> T { x.duplicate() }
func smallest<T: Duplicable>(_ x: T) -> T {
    var cur = x
    while let next = cur.shrunk() { cur = next }
    return cur
}
func build<T: Buildable>(_ t: T.Type, _ n: Int) -> T { T(size: n) }
func parse<T: Buildable>(_ t: T.Type, _ s: String) -> T? { T.init(text: s) }

let sq = Square(size: 2)
let sq2 = dup(sq)
print(sq2.label, sq2.area())
print(sq.duplicate().area())
let c = dup(Cube(size: 3))
print(c.label, c.area())
let shapes: [Shape] = [Shape(size: 1), Square(size: 4), Cube(size: 5)]
for s in shapes {
    print(s.label, dup(s).label, s.duplicate().label, smallest(s).label)
}
let anys: [any Duplicable] = [shapes[0], shapes[1], shapes[2]]
print(anys.map { $0.duplicate().label }, anys.map { $0.shrunk()?.label ?? "-" })
print(smallest(Square(size: 9)).label)

print(build(Shape.self, 1).label, build(Square.self, 2).label, build(Cube.self, 3).label)
print(parse(Square.self, "12")?.label ?? "nil", parse(Shape.self, "x")?.label ?? "nil", parse(Cube.self, "7")?.label ?? "nil")

// a subclass adopting the protocol
protocol Cloner { func cloned() -> Self }
class Base {
    let id: Int
    required init(id: Int) { self.id = id }
}
class Derived: Base, Cloner {
    func cloned() -> Self { Self(id: id + 100) }
}
func cl<T: Cloner>(_ x: T) -> T { x.cloned() }
print(cl(Derived(id: 1)).id)

// throwing requirements
struct E: Error {}
protocol Risky { var v: Int { get }; func again() throws -> Self; func maybe() throws -> Self?; init(v: Int) }
class K: Risky {
    let v: Int
    required init(v: Int) { self.v = v }
    func again() throws -> Self { if v > 2 { throw E() }; return Self(v: v + 1) }
    func maybe() throws -> Self? { if v == 0 { throw E() }; return v > 5 ? nil : Self(v: v * 2) }
    func name() -> String { "K\(v)" }
}
class L: K { override func name() -> String { "L\(v)" } }
final class M: L {}
func go<T: Risky>(_ x: T) -> T? { try? x.again() }
func mb<T: Risky>(_ x: T) -> String {
    var r = "threw"
    do { if let y = try x.maybe() { r = "some" + String(y.v) } else { r = "nil" } } catch {}
    return r
}
let k: K = M(v: 1)
print(go(k)!.name(), go(k) is M, go(K(v: 3)) == nil, go(L(v: 0))!.name())
print(mb(k), mb(K(v: 0)), mb(L(v: 9)), mb(L(v: 2)))
do { let x = try k.again(); print(x.name()) } catch { print("err") }
