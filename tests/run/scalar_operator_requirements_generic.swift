protocol Scalable {
    static func * (lhs: Self, rhs: Double) -> Self
    static func / (lhs: Double, rhs: Self) -> Self
    static func - (lhs: Self, rhs: Self) -> Self
}
struct Meters: Scalable, CustomStringConvertible {
    var v: Double
    static func * (lhs: Meters, rhs: Double) -> Meters { Meters(v: lhs.v * rhs) }
    static func / (lhs: Double, rhs: Meters) -> Meters { Meters(v: lhs / rhs.v) }
    static func - (lhs: Meters, rhs: Meters) -> Meters { Meters(v: lhs.v - rhs.v) }
    var description: String { "\(v)m" }
}
func double<T: Scalable>(_ x: T) -> T { x * 2.0 }
func inv<T: Scalable>(_ x: T) -> T { 1.0 / x }
func diff<T: Scalable>(_ a: T, _ b: T) -> T { a - b }
func twice<T: Numeric>(_ x: T) -> T { 2 * x }
print(double(Meters(v: 3)))
print(inv(Meters(v: 4)))
print(diff(Meters(v: 5), Meters(v: 1.5)))
print(twice(21), twice(1.5))
