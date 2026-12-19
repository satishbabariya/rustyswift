// Overriding type members: `class var` (get-only and get/set) and `class func` overridden with
// `override class`, `override static` (final from there on), `super` in a type member, a
// `required init` called through a metatype, a throwing class method, metatype equality
enum Oops: Error { case bad }
class Shape {
    static var made = 0
    let label: String
    required init(label: String) { self.label = label; Shape.made += 1 }
    class var sides: Int { return 0 }
    class var unit: String {
        get { return "cm" }
        set { print("cannot set unit to \(newValue)") }
    }
    class func describe(scale k: Int) -> String { return "\(sides * k) sides in \(unit)" }
    class func make(_ label: String) -> Shape { return Self(label: label) }
    class func check(_ n: Int) throws -> Int {
        if n < 0 { throw Oops.bad }
        return n * sides
    }
    final class func kind() -> String { return "shape" }
    func info() -> String { return "\(label): \(type(of: self).describe(scale: 1))" }
}
class Polygon: Shape {
    override class var sides: Int { return 3 }
    override class func describe(scale k: Int) -> String { return "polygon " + super.describe(scale: k) }
}
class Square: Polygon {
    override class var sides: Int { return super.sides + 1 }
    override static var unit: String {
        get { return "in" }
        set { print("square unit \(newValue)") }
    }
}
final class Cube: Square {
    override class func make(_ label: String) -> Shape { return Cube(label: label + "^3") }
}
func show(_ t: Shape.Type) -> String { return "\(t): \(t.sides) \(t.describe(scale: 2))" }
print(show(Shape.self))
print(show(Polygon.self))
print(show(Square.self))
print(show(Cube.self))
let types: [Shape.Type] = [Shape.self, Polygon.self, Square.self, Cube.self]
for t in types {
    let s = t.make("x")
    print(s.info(), type(of: s), t.kind())
}
Shape.unit = "mm"
Square.unit = "ft"
Cube.unit = "yd"
do {
    print(try Square.check(2))
    print(try Polygon.check(-1))
} catch {
    print("error \(error)")
}
let t1: Shape.Type = Square.self
let t2: Shape.Type = Cube.self
print(t1 == Square.self, t1 == t2, Shape.made)
let sq: Shape = Square(label: "q")
print(type(of: sq) == Square.self, type(of: sq).sides)
