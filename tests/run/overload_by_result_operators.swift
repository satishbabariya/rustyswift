// An operator chooses among overloads that differ only by result type, as in Swift: by the other
// operand (a literal's default type first: `Int` for `1`, `Double` for `2.5`) or by the context.
func value() -> Int { 3 }
func value() -> String { "s" }
func value() -> Double { 1.5 }
let a = value() + 1
print(a)
let b = value() + 2.5
print(b)
let c = value() + "x"
print(c)
let d = 10 * value()
print(d)
print(value() == 3)
let n: Double = 2
print(value() * n)
var total = 0
total += value()
print(total)
func half() -> Double { value() / 2 }
let h: Double = value() + 1
print(half(), h)
let xs: [Double] = [value() * 2]
print(xs)
func take(_ d: Double) { print(d) }
take(value() - 1)
