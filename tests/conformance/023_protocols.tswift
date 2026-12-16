// Protocols with default implementations, existentials and associated types.
protocol Shape {
    var name: String { get }
    func area() -> Double
}

extension Shape {
    func describe() -> String {
        "\(name) with area \(area())"
    }
}

struct Square: Shape {
    let side: Double
    var name: String { "square" }
    func area() -> Double { side * side }
}

struct Circle: Shape {
    let radius: Double
    var name: String { "circle" }
    func area() -> Double { 3.0 * radius * radius }
}

print(Square(side: 2).describe())
print(Circle(radius: 1).describe())

func totalArea(_ shapes: [any Shape]) -> Double {
    var t = 0.0
    for s in shapes {
        t += s.area()
    }
    return t
}
print(totalArea([Square(side: 3), Circle(radius: 2), Square(side: 0.5)]))

protocol Greeter {
    func greet() -> String
}

extension Greeter {
    func greet() -> String { "Hello!" }
}

struct Polite: Greeter {}

struct Rude: Greeter {
    func greet() -> String { "What?" }
}

print(Polite().greet(), Rude().greet())

func loudest<G: Greeter>(_ g: G) -> String {
    g.greet().uppercased()
}
print(loudest(Rude()))

protocol Container {
    associatedtype Item
    var items: [Item] { get }
    func firstItem() -> Item?
}

extension Container {
    func firstItem() -> Item? { items.first }
}

struct IntBag: Container {
    var items: [Int]
}
print(IntBag(items: [7, 8]).firstItem()!)
