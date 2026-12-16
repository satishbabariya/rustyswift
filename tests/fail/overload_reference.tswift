// An overloaded name used as a value: no call picks the overload (#266).
func half(_ x: Int) -> Int { x / 2 }
func half(_ x: Double) -> Double { x / 2 }
let f = half
print(f(4))
// error: ambiguous use of `half(_:)`
