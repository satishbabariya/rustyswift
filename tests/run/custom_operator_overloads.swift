// Which implementation a custom operator calls: overloads, a static method of either
// operand's type, a free function next to a static one, generic types, and `inout`.
infix operator **: MultiplicationPrecedence
func **(a: Int, b: Int) -> Int { var r = 1; for _ in 0..<b { r *= a }; return r }
func **(a: Double, b: Double) -> Double { a + b }
print(2 ** 3, 1.5 ** 2.0)

infix operator <*>
struct V: CustomStringConvertible {
    var x = 1
    var description: String { "V(\(x))" }
    static func <*>(a: Int, b: V) -> V { V(x: a * b.x) }
    static func <>(a: V, b: V) -> V { V(x: a.x * b.x) }
}
print(2 <*> V(x: 3))

infix operator <>
func <>(a: Int, b: Int) -> Int { a + b }
print(1 <> 2, V(x: 2) <> V(x: 5))

infix operator <|
struct Box<T>: CustomStringConvertible {
    var v: [T]
    var description: String { "\(v)" }
    static func <|(a: Box<T>, b: T) -> Box<T> { Box(v: a.v + [b]) }
}
let b = Box<Double>(v: [1.5])
print(b <| 2)

infix operator <~>
struct A: CustomStringConvertible {
    var x = 1
    var description: String { "A(\(x))" }
    static func <~>(a: A, b: A) -> A { A(x: a.x + b.x) }
}
struct B: CustomStringConvertible {
    var x = 1
    var description: String { "B(\(x))" }
    static func <~>(a: inout B, b: B) { a.x += b.x }
}
var bb = B(x: 1)
bb <~> B(x: 4)
print(A(x: 1) <~> A(x: 2), bb)
