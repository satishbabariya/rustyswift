// Casts to a protocol of values of generic types (`Stack<T>: Shape`), which the value answers
// itself, and of a class held in an `any P`, through an `Any`, to the class.
protocol Shape {
    func area() -> Double
}

protocol Named {
    var name: String { get }
}

struct Stack<T>: Named {
    var items: [T]
    var name: String { "stack of \(items.count)" }
}

extension Stack: Shape {
    func area() -> Double { Double(items.count) }
}

enum Token<T>: Named {
    case one(T)
    case none
    var name: String { "token" }
}

struct Square: Shape, Named {
    var side: Double
    func area() -> Double { side * side }
    var name: String { "square" }
}

class Animal: Named {
    var name: String { "animal" }
}

class Dog: Animal {
    override var name: String { "dog" }
}

// from an `any P`
let named: [any Named] = [Stack(items: [1, 2]), Token.one("t"), Square(side: 2), Dog(), Stack(items: ["a"])]
for n in named {
    if let s = n as? any Shape {
        print(n.name, "has area", s.area())
    } else {
        print(n.name, "has no area", n is any Shape)
    }
}

// from an `Any`
let values: [Any] = [Stack(items: [true]), Token<Int>.none, Square(side: 3), 7, Dog()]
for v in values {
    let name = (v as? any Named)?.name ?? "-"
    let area = (v as? any Shape)?.area() ?? -1.0
    print(name, area, v is any Named & Shape)
}

// an `Any` made from an `any P`: its value's conformances, and a class's dynamic class
let held: Any = named[0]
print(held is any Shape, held is Stack<Int>, held is Stack<String>)
let pet: any Named = Dog()
let boxed: Any = pet
print(boxed is Dog, boxed is Animal, (boxed as? Animal)?.name ?? "-")

// a value of a known generic type
let st = Stack(items: [1.5])
print((st as Any) is any Shape, st is any Named)
