// `Float(2.5)` and the other numeric initializers with a literal argument: the literal has the
// target type, as in Swift, so a member can be called on the result without an annotation.
// A literal-only expression has Swift's default literal type (`Double(1/2)` is `0.0`).
let d = Float(2.5).rounded()
print(d)
print(Float(2.5) * 2)
print(Float(2).rounded())
print(Double(-2.5).magnitude)
print(Double(-3))
print(Int8(-5) + 1)
print(UInt8(200))
print(Double(1/2))
print(Int(7/2))
print(Int(7.9))
print(Int(-3.9))
print(Float(1.5 * 2).rounded())
let xs = [Float(1.5), Float(2.5)]
print(xs.map { $0.rounded(.down) })
