struct Money: AdditiveArithmetic, CustomStringConvertible {
    var cents: Int
    static var zero: Money { Money(cents: 0) }
    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static func - (a: Money, b: Money) -> Money { Money(cents: a.cents - b.cents) }
    var description: String { "$\(cents / 100).\(cents % 100 < 10 ? "0" : "")\(cents % 100)" }
}
func total<T: AdditiveArithmetic>(_ xs: [T]) -> T {
    var s = T.zero
    for x in xs { s += x }
    return s
}
let moneyItems = [Money(cents: 150), Money(cents: 275), Money(cents: 5)]
print(total(moneyItems))
print(total([1, 2, 3]))
print(moneyItems.reduce(.zero, +))
var m = Money.zero
m += Money(cents: 99)
m -= Money(cents: 9)
print(m)
struct Vec2: AdditiveArithmetic {
    var x: Double
    var y: Double
    static let zero = Vec2(x: 0, y: 0)
    static func + (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x + b.x, y: a.y + b.y) }
    static func - (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x - b.x, y: a.y - b.y) }
}
struct Mod7: SignedNumeric, CustomStringConvertible {
    var v: Int
    init(_ v: Int) { self.v = ((v % 7) + 7) % 7 }
    static var zero: Mod7 { Mod7(0) }
    static func + (a: Mod7, b: Mod7) -> Mod7 { Mod7(a.v + b.v) }
    static func - (a: Mod7, b: Mod7) -> Mod7 { Mod7(a.v - b.v) }
    static func * (a: Mod7, b: Mod7) -> Mod7 { Mod7(a.v * b.v) }
    static prefix func - (a: Mod7) -> Mod7 { Mod7(-a.v) }
    var description: String { "\(v) mod 7" }
}
extension Sequence where Element: AdditiveArithmetic {
    func total() -> Element { reduce(.zero, +) }
}
func dot<T: Numeric>(_ a: [T], _ b: [T]) -> T {
    var s: T = .zero
    for i in 0..<a.count { s += a[i] * b[i] }
    return s
}
func negateAll<T: SignedNumeric>(_ xs: [T]) -> [T] { xs.map { -$0 } }
let path = [Vec2(x: 1, y: 2), Vec2(x: 3, y: -1), Vec2(x: 0.5, y: 0.5)]
print(path.total())
var p = Vec2.zero
p += Vec2(x: 2, y: 2)
p -= Vec2(x: 1, y: 0)
print(p, p == Vec2(x: 1, y: 2))
let xs = [Mod7(3), Mod7(5), Mod7(6)]
print(xs.total())
print(dot(xs, [Mod7(2), Mod7(2), Mod7(2)]))
print(negateAll(xs))
print(dot([1.5, 2.0], [2.0, 4.0]))
var acc = Mod7.zero
acc *= Mod7(3)
acc += Mod7(4)
acc *= Mod7(4)
print(acc)
