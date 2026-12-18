// Integer and floating-point members from the core library (stdlib/Integers.swift,
// stdlib/FloatingPoint.swift).

func evens<T: BinaryInteger>(_ xs: [T]) -> [T] { xs.filter { $0.isMultiple(of: 2) } }
func split<T: BinaryInteger>(_ x: T, _ by: T) -> (T, T) {
    let qr = x.quotientAndRemainder(dividingBy: by)
    return (qr.quotient, qr.remainder)
}
func zeros<T: FloatingPoint>(_ xs: [T]) -> Int { xs.filter { $0.isZero }.count }
func gaps(_ xs: [Double]) -> [Double] {
    var out: [Double] = []
    for i in 1..<xs.count { out.append(xs[i - 1].distance(to: xs[i])) }
    return out
}

print(12.isMultiple(of: 4), 12.isMultiple(of: 5), 0.isMultiple(of: 0), 7.isMultiple(of: 0))
print(Int.min.isMultiple(of: -1), Int8.min.isMultiple(of: -1), Int8(-128).isMultiple(of: 64))
print(UInt8(255).isMultiple(of: 5), UInt64.max.isMultiple(of: 3), (-9).isMultiple(of: -3))
let shorts: [UInt16] = [10, 11, 12]
print(evens([1, 2, 3, 4, 6]), evens(shorts))
let qr = (-17).quotientAndRemainder(dividingBy: 5)
print(qr.quotient, qr.remainder)
print(split(17, 5), split(Int8(-128), Int8(3)), split(UInt8(200), UInt8(7)))

let nan = Double.nan
print(nan.isNaN, 1.0.isNaN, (0.0 / 0.0).isNaN, Float.nan.isNaN, Double.infinity.isNaN)
print(0.0.isZero, (-0.0).isZero, 1e-300.isZero, Float(0).isZero)
print(zeros([0.0, 1.0, -0.0, nan]), zeros([Float(0), Float(2)]))
print(1.5.advanced(by: 2.25), 10.0.distance(to: 4.5), Float(1).advanced(by: 0.5))
print(gaps([1.0, 1.5, 3.0]), Float(2).distance(to: 8))

// The bit counts, the integer `advanced(by:)` and `distance(to:)`, and `numericCast`
// (generic integer conversions).
func ones<T: FixedWidthInteger>(_ x: T) -> Int { x.nonzeroBitCount * 100 + x.leadingZeroBitCount }
func steps<T: BinaryInteger>(_ a: T, _ b: T) -> (Int, T) { (a.distance(to: b), a.advanced(by: 2)) }
func widen<T: BinaryInteger>(_ xs: [T]) -> [Int] { xs.map { Int($0) } }
func cast<T: BinaryInteger, U: BinaryInteger>(_ x: T, _ like: U) -> U { numericCast(x) }
print(12.nonzeroBitCount, 8.trailingZeroBitCount, Int8(1).leadingZeroBitCount, 1.leadingZeroBitCount)
print(0.trailingZeroBitCount, UInt8(0).leadingZeroBitCount, (-1).nonzeroBitCount, Int16.min.trailingZeroBitCount)
print(ones(UInt8(255)), ones(Int32(-1)), ones(UInt64(1) << 40))
print(5.advanced(by: 3), 2.distance(to: 7), Int8(-100).advanced(by: 20), UInt8(250).advanced(by: -250))
print(UInt64.max.distance(to: UInt64.max - 5), UInt(3).advanced(by: -2), Int.min.distance(to: -1))
print(UInt8(3).distance(to: 200), Int8.min.distance(to: Int8.max), UInt64.max.advanced(by: Int.min))
print(steps(Int16(-30000), Int16(30000)), steps(UInt32(9), UInt32(4)))
let byte: UInt8 = numericCast(200)
let wide: Int = numericCast(Int8(-3))
print(byte, wide, widen([Int8(-3), Int8(4)]), widen([UInt16.max]), cast(UInt64(70), Int8(0)), cast(Int16(-2), 0))
print(UInt32(Int8(100)), Int64(UInt16(65535)), Int8(exactly: UInt64(300)) == nil)
