// A `switch` with `as` / `is` patterns over a computed value (a call, `??`): bound to a name
// first, so the value is computed once
class Shape { var name: String { "shape" } }
final class Circle: Shape { let r: Int; init(_ r: Int) { self.r = r }; override var name: String { "circle" } }
final class Square: Shape { let s: Int; init(_ s: Int) { self.s = s }; override var name: String { "square" } }
func make(_ i: Int) -> Shape {
    print("make", i)
    return i % 3 == 0 ? Circle(i) : i % 3 == 1 ? Square(i) : Shape()
}
for i in 0..<4 {
    switch make(i) {
    case let c as Circle where c.r > 2: print(i, "big circle", c.r)
    case let c as Circle: print(i, "circle", c.r)
    case is Square: print(i, "a square")
    default: print(i, "other")
    }
}
let table: [String: Shape] = ["a": Square(2)]
let label: String = switch table["b"] ?? table["a"] ?? Shape() {
case let s as Square: "square \(s.s)"
default: "none"
}
print(label)
