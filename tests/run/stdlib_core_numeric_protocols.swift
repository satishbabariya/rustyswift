// The numeric protocols are the core's (#481): constraints, extensions, compositions, `some`,
// a protocol refining one, and a generic type over one.

func hypot<T: FloatingPoint>(_ a: T, _ b: T) -> T { (a * a + b * b).squareRoot() }
func ceil2<T: BinaryFloatingPoint>(_ x: T) -> T { x.rounded(.up) }
func ones<T: FixedWidthInteger>(_ x: T) -> Int { x.nonzeroBitCount }
func half<T: BinaryInteger>(_ x: T) -> T { x / 2 }
func even<T: SignedInteger>(_ x: T) -> Bool { x.isMultiple(of: 2) }
func odd<T: UnsignedInteger>(_ x: T) -> Bool { !x.isMultiple(of: 2) }
func both<T: FixedWidthInteger & SignedInteger>(_ x: T) -> Int { x.leadingZeroBitCount + (x < 0 ? 1 : 0) }
func widen(_ x: some BinaryInteger) -> Int { Int(x) * 2 }
func sum<T>(_ xs: [T]) -> T where T: BinaryFloatingPoint {
    var s: T = 0
    for x in xs { s += x }
    return s
}

extension FloatingPoint {
    func twice() -> Self { self + self }
}
extension BinaryInteger {
    func thrice() -> Self { self * 3 }
}
extension FixedWidthInteger {
    var lowBit: Int { trailingZeroBitCount }
}

protocol Real: FloatingPoint {}
extension Double: Real {}
func mid<T: Real>(_ a: T, _ b: T) -> T { (a + b) / 2 }

struct Point<T: BinaryFloatingPoint> {
    var x: T, y: T
    var length: T { hypot(x, y) }
}

print(hypot(3.0, 4.0), hypot(Float(6), Float(8)), ceil2(2.25), ceil2(Float(-1.5)))
print(ones(255), ones(UInt8(7)), ones(Int16(-1)), half(9), half(UInt16(40)), half(Int8(-7)))
print(even(Int32(-4)), even(5), odd(UInt(3)), odd(UInt64(8)), both(Int8(1)), both(-3))
print(widen(UInt8(200)), widen(Int16(-9)), sum([0.5, 0.25, 0.125]), sum([Float(1), 2]))
print(1.5.twice(), Float(0.25).twice(), 7.thrice(), UInt8(5).thrice(), 40.lowBit, UInt16(96).lowBit)
print(mid(1.0, 4.0), Point(x: 5.0, y: 12.0).length, Point(x: Float(0.6), y: 0.8).length)
