// No class inheritance in rustyswift: a class-constrained protocol with an extension takes
// the place of the base class, and the classes conform to it.

protocol Shape: AnyObject {
    var name: String { get }
    func area() -> Double
}

extension Shape {
    func describe() -> String {
        "\(name) with area \(area())"
    }
}

final class Circle: Shape {
    let radius: Double

    init(radius: Double) {
        self.radius = radius
    }

    var name: String { "circle" }

    func area() -> Double {
        3.0 * radius * radius
    }
}

final class Square: Shape {
    var side: Double

    init(side: Double) {
        self.side = side
    }

    var name: String { "square" }

    func area() -> Double {
        side * side
    }
}

func totalArea(_ shapes: borrowing [any Shape]) -> Double {
    shapes.reduce(0.0) { $0 + $1.area() }
}

func run() {
    let square = Square(side: 2.0)
    let shapes: [any Shape] = [Circle(radius: 1.0), copy square]
    print(shapes.map { $0.describe() })
    square.side = 3.0
    print(totalArea(shapes))
    print(shapes[1] === square, shapes[0] === square)
    if let sq = shapes[1] as? Square {
        print("a square with side \(sq.side)")
    }
    print(shapes[0] is Square, shapes[0])
}

run()
