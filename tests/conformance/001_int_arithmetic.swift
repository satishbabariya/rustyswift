// Integer arithmetic: truncating division, remainder sign, bit operations, extremes.
let a = 17
let b = 5
print(a + b, a - b, a * b, a / b, a % b)
print(-a / b, -a % b)
print(a / -b, a % -b)
print(Int.max)
print(Int.min)
print(Int8.max, Int8.min, UInt8.max)
print(Int32.max)
print(UInt64.max)
var x = 10
x += 5
x -= 3
x *= 2
x /= 5
x %= 3
print(x)
print(abs(-42), max(3, 9), min(3, 9))
print(7.isMultiple(of: 7), 10.isMultiple(of: 3))
print(0b1010, 0o17, 0xff, 1_000_000)
print(6 & 3, 6 | 3, 6 ^ 3, ~6)
print(-16 >> 2, 1 << 62)
let n: Int64 = 3_000_000_000
print(n * 3)
