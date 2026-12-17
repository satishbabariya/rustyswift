// Operator functions on classes other than `==` and a Comparable `<`: calls of crate-local
// traits (`__TsOp_add`) at the use site, since Rust's `Add` cannot be implemented for `Rc<C>`.
final class V2 {
    let x: Double
    init(_ x: Double) { self.x = x }
    static func + (a: V2, b: V2) -> V2 { V2(a.x + b.x) }
    static func * (a: V2, k: Double) -> V2 { V2(a.x * k) }
    static func * (k: Double, a: V2) -> V2 { V2(a.x * k) }
    static prefix func - (a: V2) -> V2 { V2(-a.x) }
    static func += (a: inout V2, b: V2) { a = a + b }
}
let s = V2(1) + V2(2)
var t = s * 2
t += s
print(s.x, (-s).x, t.x, (3 * s).x, s.x)
// a `<` without `==` or `Comparable`
final class Pt { let v: Int; init(_ v: Int) { self.v = v }
    static func < (a: Pt, b: Pt) -> Bool { a.v < b.v } }
print(Pt(1) < Pt(2), [Pt(3), Pt(1)].sorted(by: <).map { $0.v })
// in a hierarchy: a subclass operand is lent as the declaring class
class Shape { let area: Double; init(area: Double) { self.area = area }
    static func + (a: Shape, b: Shape) -> Double { a.area + b.area }
    static func < (a: Shape, b: Shape) -> Bool { a.area < b.area } }
final class Square: Shape { init(side: Double) { super.init(area: side * side) } }
let q = Square(side: 2)
print(q + Shape(area: 1), q + Square(side: 1), q < Shape(area: 5), Square(side: 1) < q)
func + (a: Pt, b: Int) -> Pt { Pt(a.v + b) }
print((Pt(1) + 5).v)
// generic classes, a prefix operator, `self` as an operand, and operators as function values
final class Bag<T> {
    var items: [T]
    init(_ items: [T]) { self.items = items }
    static func + (a: Bag<T>, b: Bag<T>) -> Bag<T> { Bag(a.items + b.items) }
    static func += (a: inout Bag<T>, b: T) { a = Bag(a.items + [b]) }
}
var b = Bag([1, 2]) + Bag([3])
b += 4
print(b.items)
class Money {
    let cents: Int
    init(cents: Int) { self.cents = cents }
    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static prefix func ! (a: Money) -> Bool { a.cents == 0 }
    func doubled() -> Money { self + self }
}
final class Tip: Money {}
let m: Money = Tip(cents: 5)
let total = m + m + Money(cents: 1)
print(total.cents, !Money(cents: 0), !m, m.doubled().cents, [Money(cents: 1), Tip(cents: 2)].reduce(Money(cents: 0), +).cents)
final class L { let v: Int; init(_ v: Int) { self.v = v }
    static func < (a: L, b: L) -> Bool { a.v < b.v } }
print(L(1) < L(2), [L(2), L(1)].min(by: <)!.v)
final class Holder { var m = Money(cents: 1) }
let h = Holder()
h.m = h.m + Money(cents: 2)
print(h.m.cents)
