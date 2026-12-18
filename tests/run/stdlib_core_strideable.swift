// `Strideable` is declared by the core (`stdlib/Numeric.swift`, #481 stage d): a constraint,
// its `Stride`, the numbers' conformances, and an extension of it.
extension Strideable {
    func hop(_ n: Stride) -> Self { advanced(by: n).advanced(by: n) }
}
extension BinaryInteger {
    func step(_ s: Stride) -> Self { advanced(by: s) }
    var mag: Magnitude { magnitude }
}
extension FloatingPoint {
    func step2(_ s: Stride) -> Self { advanced(by: s + s) }
}
func span<T: Strideable>(_ a: T, _ b: T) -> T.Stride { a.distance(to: b) }
func next<T: Strideable>(_ a: T, _ n: T.Stride) -> T { a.advanced(by: n) }
func walk<T: Strideable>(_ a: T, by n: T.Stride, _ times: Int) -> [T] {
    var out: [T] = []
    var x = a
    for _ in 0..<times { out.append(x); x = x.advanced(by: n) }
    return out
}
func far<T: Strideable & Hashable>(_ xs: [T], _ d: T.Stride) -> Set<T> { Set(xs.map { $0.advanced(by: d) }) }
func ints<T: BinaryInteger>(_ a: T, _ b: T) -> Int { a.distance(to: b) + a.advanced(by: 2).distance(to: b) }
func gap<T: FixedWidthInteger>(_ a: T, _ b: T) -> T.Stride { a.distance(to: b) }
func reals<T: FloatingPoint>(_ a: T, _ b: T) -> T { a.advanced(by: a.distance(to: b)) }

print(span(3, 10), span(1.5, 4.0), next(UInt8(7), 3), next(2.5, 0.25), next(Int16(-4), 10))
print(walk(1, by: 3, 4), walk(0.5, by: 0.25, 3), walk(UInt8(240), by: 2, 3), walk(Float(1), by: -0.5, 3))
print(far([1, 2, 1], 10).sorted(), 5.hop(3), 1.5.hop(0.25), UInt64(1).hop(4))
print(ints(Int8(5), Int8(-3)), ints(UInt(10), UInt(4)), gap(UInt8(9), 2), gap(Int32.min, Int32.max))
print(reals(1.5, 2.0), reals(Float(0.5), Float(4)), Int8(-5).mag, 7.step(-3), UInt16(3).step(4))
print(1.5.step2(0.5), Float(1).step2(Float(1)))
print(7.advanced(by: -2), 7.distance(to: 2), UInt8(250).advanced(by: 5), 3.5.distance(to: 1.0))
print(UInt.max.distance(to: UInt.max - 5), Int.min.advanced(by: 1), Int64(9).distance(to: 4))
