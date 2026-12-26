protocol Tagged {
    static func + (lhs: String, rhs: Self) -> Self
}
struct Tag: Tagged, CustomStringConvertible {
    var s: String
    static func + (lhs: String, rhs: Tag) -> Tag { Tag(s: lhs + rhs.s) }
    var description: String { s }
}
func prepend<T: Tagged>(_ s: String, _ x: T) -> T { s + x }
print(prepend("#", Tag(s: "a")))
protocol Scale {
    associatedtype Output
    static func * (lhs: Double, rhs: Self) -> Self
    static func * (lhs: Int, rhs: Self) -> Self
    subscript(i: Int) -> Double { get }
    func result() -> Output
}
struct P: Scale {
    var v: Double
    static func * (lhs: Double, rhs: P) -> P { P(v: lhs * rhs.v) }
    static func * (lhs: Int, rhs: P) -> P { P(v: Double(lhs) * rhs.v + 1000) }
    subscript(i: Int) -> Double { v * Double(i) }
    func result() -> String { "P\(v)" }
}
func twice<T: Scale>(_ k: Double, _ x: T) -> T { k * (k * x) }
func twiceLocal<T: Scale>(_ k: Double, _ x: T) -> T { let y = k * x; return k * y }
func byInt<T: Scale>(_ k: Int, _ x: T) -> T { k * x }
func out<T: Scale>(_ x: T) -> T.Output { x.result() }
print(twice(2, P(v: 1)).v, twiceLocal(3, P(v: 1)).v, byInt(2, P(v: 1)).v, 2.5 * P(v: 2), P(v: 2)[3], out(P(v: 4)))
