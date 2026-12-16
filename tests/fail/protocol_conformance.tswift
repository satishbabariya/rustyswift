// error: type `Sq` does not conform to protocol `Shape`
// error: cannot assign to `self.n`: `self` is immutable
// error: mark the method `mutating`
// not-error: trait
// not-error: &
protocol Shape { func area() -> Double }
struct Sq { var s: Double }
func total(_ x: some Shape) -> Double { x.area() }
print(total(Sq(s: 1.0)))
struct C {
    var n: Int
    func bump() { n += 1 }
}
