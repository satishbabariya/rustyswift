// Generic designated initializers of a class with subclasses: called on the class, through
// `super.init`, and inherited by a subclass that declares no initializer (Swift's rule 1).
class Shape {
    let tag: String
    init(tag: String) { self.tag = tag }
    init<T: CustomStringConvertible>(from t: T) { tag = t.description }
    required init<T>(any t: T, n: Int) { tag = "any \(n)" }
}
class Tri: Shape {}
class Sq: Shape { var x = 1 }
class Hex: Shape {
    init() { super.init(from: 6) }
    required init<T>(any t: T, n: Int) { super.init(any: t, n: n * 10) }
}
print(Shape(from: 12).tag, Tri(from: 12).tag, Tri(any: [1], n: 2).tag, Sq(from: 1.5).tag, Tri(tag: "t").tag)
print(Hex().tag, Hex(any: "x", n: 3).tag, Sq(any: 1, n: 4).x)
