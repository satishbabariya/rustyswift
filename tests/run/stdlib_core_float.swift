// FloatingPoint members from the core library (stdlib/FloatingPoint.swift), written with the
// runtime's per-type requirements (formSquareRoot(), round(_:), formTruncatingRemainder(dividingBy:)).
func roots<T: FloatingPoint>(_ xs: [T]) -> [T] { xs.map { $0.squareRoot() } }
func finite<T: FloatingPoint>(_ xs: [T]) -> Int { xs.filter { $0.isFinite }.count }
var y = 2.5
y.round()
var z = -2.5
z.round(.towardZero)
print(2.0.squareRoot(), Float(2).squareRoot(), roots([4.0, 9.0]), roots([Float(16)]))
print(2.5.rounded(), (-2.5).rounded(), 2.5.rounded(.toNearestOrEven), 2.7.rounded(.down), (-2.7).rounded(.awayFromZero), Float(1.5).rounded(), y, z)
print(7.5.truncatingRemainder(dividingBy: 2), (-7.5).truncatingRemainder(dividingBy: 2), Float(5).truncatingRemainder(dividingBy: 3))
print(1.0.isFinite, Double.infinity.isFinite, Double.nan.isFinite, (-Double.infinity).isInfinite, Double.nan.isInfinite, 1e308.isInfinite, Float.infinity.isInfinite)
print(finite([1.0, Double.infinity, Double.nan, -0.0]), finite([Float(1)]))
var w = 10.0
w.formSquareRoot()
var v = 10.0
v.formTruncatingRemainder(dividingBy: 3)
print(w, v)
