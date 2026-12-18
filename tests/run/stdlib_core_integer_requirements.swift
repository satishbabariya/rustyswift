// The integer requirements (`magnitude`, `max`, `min`, `bitWidth`, `isSigned`) and
// FloatingPoint's `round(_:)`, declared and implemented by the standard library's
// Numeric.swift (#481, stage c): concretely, through generic parameters, and every rounding rule.

func describe<T: FixedWidthInteger>(_ x: T) -> String where T.Magnitude: CustomStringConvertible {
    "\(x) magnitude \(x.magnitude) signed \(T.isSigned) range \(T.min)...\(T.max) bits \(T.bitWidth)"
}
func widest<T: FixedWidthInteger>(_ xs: [T]) -> T { xs.reduce(T.min) { $0 < $1 ? $1 : $0 } }
print(Int.max, Int.min, Int.bitWidth, Int.isSigned)
print(Int8.max, Int8.min, Int8.bitWidth, Int8.isSigned)
print(Int16.max, Int16.min, Int32.max, Int32.min)
print(UInt.max, UInt.min, UInt.bitWidth, UInt.isSigned)
print(UInt8.max, UInt16.max, UInt32.max, UInt64.max, UInt64.bitWidth)
print((-5).magnitude, Int8(-128).magnitude, Int16(-300).magnitude, Int32(7).magnitude, UInt8(200).magnitude)
print(Int.min.magnitude)
print(describe(-42), describe(Int8(-7)), describe(UInt16(9)))
print(widest([3, 9, -2]), widest([UInt8(4), UInt8(250)]))
for rule in [FloatingPointRoundingRule.toNearestOrAwayFromZero, FloatingPointRoundingRule.toNearestOrEven, FloatingPointRoundingRule.up, FloatingPointRoundingRule.down, FloatingPointRoundingRule.towardZero, FloatingPointRoundingRule.awayFromZero] {
    var a = 2.5, b = -2.5, c: Float = 3.5, d = -0.4
    a.round(rule); b.round(rule); c.round(rule); d.round(rule)
    print(a, b, c, d, (7.5).rounded(rule))
}
func roundAll<T: FloatingPoint>(_ xs: [T], _ rule: FloatingPointRoundingRule) -> [T] {
    xs.map { var x = $0; x.round(rule); return x }
}
print(roundAll([1.5, -1.5, 0.49999], .toNearestOrEven), roundAll([Float(1.5), -1.5], .awayFromZero))
var e = Double.nan
e.round(.up)
print(e.isNaN, (Double.infinity).rounded(.down))
func name(_ rule: FloatingPointRoundingRule) -> String {
    switch rule {
    case .up: return "up"
    case .down: return "down"
    default: return "other"
    }
}
print(name(.up), name(.down), name(.towardZero))
