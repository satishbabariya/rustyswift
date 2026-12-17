// Structs with methods, enums with payloads, switch, protocols and extensions.

protocol Shape {
    var name: String { get }
    func area() -> Double
    func scaled(by factor: Double) -> Self
}

@derive(Debug, Clone)
struct Circle: Shape {
    var radius: Double

    var name: String { "circle" }

    func area() -> Double {
        return 3.14159 * radius * radius
    }

    func scaled(by factor: Double) -> Circle {
        Circle(radius: radius * factor)
    }
}

@derive(Debug, Clone)
struct Rect: Shape {
    var width: Double
    var height: Double

    var name: String {
        get { "rect" }
    }

    func area() -> Double { width * height }

    func scaled(by factor: Double) -> Rect {
        Rect(width: width * factor, height: height * factor)
    }

    mutating func grow(_ amount: Double) {
        width += amount
        height += amount
    }
}

enum Figure {
    case circle(radius: Double)
    case rect(Double, Double)
    case point
    indirect case group([Figure])
}

extension Figure {
    func describe() -> String {
        switch self {
        case .circle(radius: let r) where r > 10.0:
            return "big circle of radius \(r)"
        case .circle(let r):
            return "circle of radius \(r)"
        case let .rect(w, h):
            return "rect \(w)x\(h)"
        case .point:
            return "point"
        case .group(let figures):
            return "group of \(figures.count)"
        }
    }
}

func totalArea<S: Shape>(of shapes: borrowing [S]) -> Double {
    var total = 0.0
    for s in shapes.iter() {
        total += s.area()
    }
    return total
}

var r = Rect(width: 2.0, height: 3.0)
r.grow(1.0)
let c = Circle(radius: 1.5).scaled(by: 2.0)
print("\(r.name): \(r.area()), \(c.name): \(c.area())")
print(totalArea(of: [Rect(width: 1.0, height: 1.0), r]))

let figures: [Figure] = [.circle(radius: 12.0), .rect(1.0, 2.0), .point, Figure.circle(radius: 1.0)]
for (i, f) in figures.iter().enumerated() where i != 2 {
    print("\(i): \(f.describe())")
}
