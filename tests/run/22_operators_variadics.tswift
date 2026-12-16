struct Vec2: Equatable, CustomStringConvertible {
    var x: Double
    var y: Double
    var description: String { "(\(x), \(y))" }
    static func + (lhs: Vec2, rhs: Vec2) -> Vec2 { Vec2(x: lhs.x + rhs.x, y: lhs.y + rhs.y) }
    static func - (lhs: Vec2, rhs: Vec2) -> Vec2 { Vec2(x: lhs.x - rhs.x, y: lhs.y - rhs.y) }
    static func * (lhs: Double, rhs: Vec2) -> Vec2 { Vec2(x: lhs * rhs.x, y: lhs * rhs.y) }
    static prefix func - (v: Vec2) -> Vec2 { Vec2(x: -v.x, y: -v.y) }
    static func += (lhs: inout Vec2, rhs: Vec2) { lhs = lhs + rhs }
}
struct Version: Comparable {
    let major: Int
    let minor: Int
    static func < (lhs: Version, rhs: Version) -> Bool {
        if lhs.major != rhs.major { return lhs.major < rhs.major }
        return lhs.minor < rhs.minor
    }
}
struct Money: Equatable {
    let cents: Int
    static func == (lhs: Money, rhs: Money) -> Bool { lhs.cents / 100 == rhs.cents / 100 }
}
func sum(_ xs: Int...) -> Int {
    var t = 0
    for x in xs { t += x }
    return t
}
func joined(_ parts: String..., separator: String) -> String {
    var out = ""
    for (i, p) in parts.enumerated() {
        if i > 0 { out += separator }
        out += p
    }
    return out
}
let a = Vec2(x: 1, y: 2)
let b = Vec2(x: 3, y: 4)
print(a + b, a - b, 2.0 * a, -a)
var c = copy a
c += b
print(c, a == b, a == Vec2(x: 1, y: 2))
let v1 = Version(major: 1, minor: 2)
let v2 = Version(major: 1, minor: 10)
print(v1 < v2, v1 > v2, v1 <= v2, max(v1, v2).minor)
print(Money(cents: 150) == Money(cents: 199), Money(cents: 150) == Money(cents: 250))
print(sum(), sum(1), sum(1, 2, 3))
print(joined("a", "b", "c", separator: "-"))
let nums = [3, 1, 2]
print(nums.reduce(0, +), nums.reduce(1, *))
print(nums.sorted(by: <), nums.sorted(by: >))
