// `where T.Stride == Int` / `== Double` on functions over the core's `Strideable`
struct Day: Strideable, CustomStringConvertible {
    var n: Int
    func distance(to other: Day) -> Int { other.n - n }
    func advanced(by k: Int) -> Day { Day(n: n + k) }
    var description: String { "d\(n)" }
}
struct Meters: Strideable {
    var v: Double
    func distance(to other: Meters) -> Double { other.v - v }
    func advanced(by d: Double) -> Meters { Meters(v: v + d) }
}
func steps<T: Strideable>(_ a: T, _ b: T) -> Int where T.Stride == Int {
    let d = a.distance(to: b)
    return d * 2 + 1
}
func walk<T: Strideable>(_ a: T, count: Int) -> [T] where T.Stride == Int {
    var out: [T] = []
    for i in 0..<count { out.append(a.advanced(by: i * 10)) }
    return out
}
func total<T>(_ xs: [T]) -> Int where T: Strideable, T.Stride == Int {
    var sum = 0
    for i in 1..<xs.count { sum += xs[i - 1].distance(to: xs[i]) }
    return sum
}
func half<T: Strideable>(_ a: T, _ b: T) -> T where T.Stride == Double {
    let d: Double = a.distance(to: b)
    return a.advanced(by: d / 2)
}
func ints<T: BinaryInteger>(_ a: T, _ b: T) -> String where T.Stride == Int {
    let k: Int = a.distance(to: b)
    return "\(k) \(a.advanced(by: k + 1))"
}
print(steps(3, 10), steps(UInt8(9), 2), steps(Day(n: 1), Day(n: 5)))
print(walk(Int16(5), count: 3), walk(Day(n: 0), count: 3))
print(total([1, 4, 2]), total([Day(n: 3), Day(n: 10)]), total([UInt8(200), UInt8(7)]))
print(half(1.0, 2.0), half(Meters(v: 1), Meters(v: 3)).v)
print(ints(Int8(-3), Int8(4)), ints(UInt(10), UInt(4)))
