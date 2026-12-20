// Type members declared in extensions of a class with a metatype (#553): they cannot be
// overridden (Swift's rule), but `Self` in them is the class they were called on, so they reach
// the overrides of the class's own type members.

class Shape {
    class func sides() -> Int { 0 }
    class var label: String { "shape" }
    required init() {}
    func area() -> Double { 0 }
}

extension Shape {
    class func describe() -> String { "\(label) with \(sides()) sides" }
    static func make() -> Shape { Self() }
    static func pair() -> [Shape] { [Self(), make()] }
    class var summary: String { Self.label.uppercased() + "/" + String(Self.sides()) }
    static var counter: Int {
        get { sides() * 10 }
        set { print("set \(newValue) on \(label)") }
    }
    func kind() -> String { Self.describe() + " (" + type(of: self).label + ")" }
}

class Triangle: Shape {
    override class func sides() -> Int { 3 }
    override class var label: String { "triangle" }
}

final class Right: Triangle {
    override class var label: String { "right triangle" }
}

extension Triangle {
    class func angles() -> String { "\(sides()) angles in a \(describe())" }
}

print(Shape.describe(), "|", Triangle.describe(), "|", Right.describe())
print(Triangle.summary, Right.summary, Shape.counter, Right.counter)
Right.counter = 5
print(type(of: Right.make()), type(of: Triangle.make()), Right.pair().map { "\(type(of: $0))" })
let kinds: [Shape.Type] = [Shape.self, Triangle.self, Right.self]
for k in kinds {
    print(k.describe(), "-", k.summary, "-", type(of: k.make()))
}
let ts: [Triangle.Type] = [Triangle.self, Right.self]
for t in ts {
    print(t.angles())
}
let shapes: [Shape] = [Shape(), Triangle(), Right()]
for s in shapes {
    print(s.kind())
}
