// A witness whose type is not the requirement's: protocol wording, not Rust's trait one, and
// no Rust signatures.
// error: method `area` does not match the protocol's requirement
// error: the type the protocol requires
// not-error: for trait
// not-error: for that trait implementation
// not-error: fn(
// not-error: expected signature
protocol Shape {
    func area() -> Double
}
struct Square: Shape {
    var side: Double
    func area() -> Int { 1 }
}
print(Square(side: 2).side)
