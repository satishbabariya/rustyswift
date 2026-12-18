// `FloatingPoint`'s per-type requirements, implemented by the core for `Double` and `Float`
// (`stdlib/Numeric.swift`): the constants, `magnitude`, `sign`, `formSquareRoot()` and
// `formTruncatingRemainder(dividingBy:)`, concrete and through a generic parameter.

func constants<T: FloatingPoint>(like x: T) -> [T] {
    [T.pi, T.infinity, T.greatestFiniteMagnitude, T.leastNonzeroMagnitude, T.leastNormalMagnitude, T.ulpOfOne, x]
}
func describe<T: FloatingPoint>(_ x: T) -> String {
    var r = x
    r.formSquareRoot()
    var m = x
    m.formTruncatingRemainder(dividingBy: 3)
    return "\(x.magnitude) \(x.sign) \(r) \(m)"
}
func isNaN<T: BinaryFloatingPoint>(_ x: T) -> Bool { x != x }

print(Double.pi, Double.infinity, Double.greatestFiniteMagnitude)
print(Double.leastNonzeroMagnitude, Double.leastNormalMagnitude, Double.ulpOfOne)
print(Float.pi, Float.infinity, Float.greatestFiniteMagnitude)
print(Float.leastNonzeroMagnitude, Float.leastNormalMagnitude, Float.ulpOfOne)
print(constants(like: 1.0))
print(constants(like: Float(1)))
print(Double.nan.isNaN, Float.nan.isNaN, isNaN(Double.nan), isNaN(Float(1)), Double.nan.sign, (-Double.nan).sign)
print((-2.5).magnitude, Float(-0.25).magnitude, (-0.0).magnitude, (-0.0).sign, 0.0.sign, (-1.0).sign)
print(describe(16.0), describe(-7.5), describe(Float(2.25)), describe(Float(-8)))
var x = 10.0
x.formSquareRoot()
var y = Float(-7)
y.formTruncatingRemainder(dividingBy: 2)
print(x, y, Double.pi.magnitude == Double.pi, Float.infinity > Float.greatestFiniteMagnitude)
print(Double.leastNonzeroMagnitude / 2, Double.ulpOfOne + 1 > 1, (1 + Double.ulpOfOne / 2) == 1)
