protocol Monoid {
    static var zero: Self { get }
    static func + (lhs: Self, rhs: Self) -> Self
}
extension Monoid {
    static func total(_ xs: [Self]) -> Self { xs.reduce(.zero, +) }
    func doubled() -> Self { self + self }
}
extension Int: Monoid { static var zero: Int { 0 } }
struct M: Monoid { var v: Int; static var zero: M { M(v: 0) }; static func + (a: M, b: M) -> M { M(v: a.v + b.v) } }
print(Int.total([1, 2, 3]), M.total([M(v: 2), M(v: 5)]).v, M(v: 4).doubled().v)
struct A2 { var x = 0.0 }
struct B { var x = 0.0, y = 0.0 }
print(A2(x: 1).x, B(x: 1, y: 2).y)
