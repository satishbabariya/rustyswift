// [any P] supports the copying collection operations (#123).
protocol Shape {
    var name: String { get }
    func area() -> Int
}
struct Sq: Shape {
    let side: Int
    var name: String { "sq\(side)" }
    func area() -> Int { side * side }
}
struct Rect: Shape {
    let w: Int
    let h: Int
    var name: String { "rect" }
    func area() -> Int { w * h }
}
enum Dot: Shape {
    case small, big
    var name: String { self == .small ? "dot" : "DOT" }
    func area() -> Int { self == .small ? 0 : 1 }
}

var shapes: [any Shape] = [Sq(side: 2), Rect(w: 2, h: 5), Sq(side: 1), Dot.big]
print(shapes.map { $0.area() })
print(shapes[1].name)
shapes.forEach { print($0.name) }
shapes.removeAll { $0.area() < 2 }
print(shapes.count)
let first = shapes[0]
shapes.append(first)
print(shapes.map { $0.name })
let byName: [String: any Shape] = ["a": Sq(side: 3), "b": Dot.small]
print(byName["a"]!.area())
if let b = byName["b"] { print(b.name) }
let total = shapes.reduce(0) { $0 + $1.area() }
print(total)
