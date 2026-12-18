// `stride` near the bounds of an integer type ends where the next step would overflow, as in
// Swift, instead of trapping. A floating-point stride computes `start + n * stride`, so its
// rounding errors do not accumulate (0.7000000000000001, not 0.7999999999999999 after 0.8).
for x in stride(from: Int8(120), to: Int8.max, by: 5) { print(x, terminator: " ") }
print()
for x in stride(from: Int8(125), through: Int8.max, by: 1) { print(x, terminator: " ") }
print()
print(Array(stride(from: Int8(120), through: Int8.max, by: 5)))
print(Array(stride(from: Int8(-120), through: Int8.min, by: -3)))
print(Array(stride(from: Int8(-120), through: Int8.min, by: -5)))
print(Array(stride(from: UInt8(250), through: 255, by: 2)))
print(Array(stride(from: UInt8(250), through: UInt8.max, by: 5)))
print(Array(stride(from: Int8(-100), to: 100, by: 100)))
print(Array(stride(from: Int.max - 1, through: Int.max, by: 1)))
print(Array(stride(from: Int.min + 1, through: Int.min, by: -1)))
print(Array(stride(from: 0.0, through: 1.0, by: 0.1)))
print(Array(stride(from: 0.0, to: 1.0, by: 0.1)))
print(Array(stride(from: 0.3, through: 2.0, by: 0.1)))
print(Array(stride(from: 10.7, to: -3.1, by: -0.7)))
print(Array(stride(from: Float(0), through: 1, by: 0.1)))
