// A conformance declared twice: Swift's "redundant conformance", not Rust's conflicting
// implementations of a trait.
// error: redundant conformance of `Circle` to protocol `Shape`
// not-error: conflicting implementation
// not-error: trait
protocol Shape {
    func area() -> Double
}
struct Circle: Shape {
    var r: Double
    func area() -> Double { r * r * 3 }
}
extension Circle: Shape {}
print(Circle(r: 1).area())
