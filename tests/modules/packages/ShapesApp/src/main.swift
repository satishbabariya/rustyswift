import Shapes

protocol Labeled {
    var label: String { get }
}

extension Square: Labeled {
    var label: String { "a square of side \(side)" }
}

struct Circle: Shape {
    var r: Double
    func area() -> Double { 3 * r * r }
}

struct Pair<T>: Shape, Named {
    var a: T
    var b: T
    func area() -> Double { 2 }
    var name: String { "pair" }
}

var all: [Any] = someShapes()
all.append(Circle(r: 1))
all.append(Pair(a: 1, b: 2))
all.append(Stack(["x"]))
for v in all {
    let area = (v as? any Shape).map { "area \($0.area())" } ?? "no area"
    let name = (v as? any Named)?.name ?? "no name"
    print(area, "|", name, "|", v is any Labeled)
}

let shapes: [any Shape] = [Square(side: 3), Stack([true]), Circle(r: 2), Pair(a: "p", b: "q")]
for s in shapes {
    if let n = s as? any Named {
        print("named", n.name)
    } else {
        print("unnamed shape of area", s.area())
    }
}

let held: Any = shapes[1]
print(held is any Shape, held is any Named, held is Stack<Bool>)
