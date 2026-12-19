// `stride(from:to:by:)` and `stride(from:through:by:)` are written over the core's `Strideable`
// (#481): the stride is `T.Stride` (`Int` for the integers, so `UInt8` strides down by -3), an
// integer stride ends where the next value would overflow, and a program's own type strides too.
print(Array(stride(from: Int8(125), through: Int8.max, by: 1)))
print(Array(stride(from: Int8(120), to: Int8.max, by: 5)))
print(Array(stride(from: UInt8(250), through: 255, by: 4)))
print(Array(stride(from: UInt8(10), to: 0, by: -3)))
print(Array(stride(from: Int8(120), through: 127, by: 5)))
print(Array(stride(from: 0, to: 10, by: 3)), Array(stride(from: 10, through: 0, by: -5)))
print(Array(stride(from: 0.0, to: 1.0, by: 0.1)))
print(Array(stride(from: 1.0, through: 0.0, by: -0.25)), Array(stride(from: Float(0), to: 1, by: 0.5)))
print(Array(stride(from: UInt(3), to: 0, by: -1)), Array(stride(from: Int16(-3), through: 3, by: 3)))
for i in stride(from: 0, to: 6, by: 2) { print(i, terminator: " ") }
print()
struct Day: Strideable {
    var n: Int
    var tag: String
    func distance(to o: Day) -> Int { return o.n - n }
    func advanced(by k: Int) -> Day { return Day(n: n + k, tag: tag) }
}
let a = Day(n: 1, tag: "a")
print(stride(from: a, to: Day(n: 7, tag: ""), by: 2).map { $0.n }, stride(from: a, through: Day(n: -5, tag: ""), by: -3).map { $0.tag })
print(Array(stride(from: a, through: Day(n: 7, tag: ""), by: 3)).map { $0.n })
