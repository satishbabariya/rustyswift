protocol Arith {
    static var zero: Self { get }
    static func + (lhs: Self, rhs: Self) -> Self
    static func - (lhs: Self, rhs: Self) -> Self
    static prefix func - (x: Self) -> Self
    static func += (lhs: inout Self, rhs: Self)
}
protocol Ordered { static func < (a: Self, b: Self) -> Bool; static func == (a: Self, b: Self) -> Bool }
struct Money: Arith, Ordered, CustomStringConvertible {
    var cents: Int
    static let zero = Money(cents: 0)
    static func + (lhs: Money, rhs: Money) -> Money { Money(cents: lhs.cents + rhs.cents) }
    static func - (lhs: Money, rhs: Money) -> Money { Money(cents: lhs.cents - rhs.cents) }
    static prefix func - (x: Money) -> Money { Money(cents: -x.cents) }
    static func += (lhs: inout Money, rhs: Money) { lhs.cents += rhs.cents }
    static func < (a: Money, b: Money) -> Bool { a.cents < b.cents }
    static func == (a: Money, b: Money) -> Bool { a.cents == b.cents }
    var description: String { "$\(cents)" }
}
extension Int: Arith { static var zero: Int { 0 } }
extension Double: Arith { static var zero: Double { 0 } }
func total<T: Arith>(_ xs: [T]) -> T { var t = T.zero; for x in xs { t += x }; return t }
func net<T: Arith>(_ a: T, _ b: T) -> T { -(b - a) + .zero }
func smallest<T: Ordered>(_ xs: [T]) -> T { xs.reduce(xs[0]) { $1 < $0 ? $1 : $0 } }
func count<T: Ordered>(_ x: T, in xs: [T]) -> Int { xs.filter { $0 == x }.count }
let ms = [Money(cents: 250), Money(cents: 100), Money(cents: 100)]
print(total(ms), total([1, 2, 3]), total([0.5, 0.25]))
print(net(Money(cents: 5), Money(cents: 2)), net(10, 4))
print(smallest(ms), count(Money(cents: 100), in: ms))
for var m in ms where m.cents > 100 { m += m; print(m) }
struct PP { var x: Int }
var sum = 0
for var p in [PP(x: 1), PP(x: 2)] { p.x *= 10; sum += p.x }
for var (i, s) in [(1, "a"), (2, "b")] { i += 1; s += "!"; print(i, s) }
for var n in 1...3 where n > 1 { n *= n; print(n) }
print(sum)
