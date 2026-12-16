// Integer literals are `Int` unless the context is another numeric type (issue #1).
print(1 << 31)
print(1 << 40)
let nums = [4, 8, 15]
print(nums.reduce(0) { $0 + $1 } * 1_000_000_000)
let big = [1, 2, 3].map { $0 * 3_000_000_000 }
print(big)
print(max(1, 3_000_000_000 * 2))
print(1 / 2)

// the contextual type wins: annotations, parameters, operands, elements
let b: UInt8 = 1 + 2
print(b)
let u: UInt8 = 200
print(u + 50)
func twice(x: Int32) -> Int32 { return x * 2 }
print(twice(x: 3))
let bytes: Array<UInt8> = [1, 2, 255]
print(bytes)
var arr: [UInt8] = []
arr.append(7)
print(arr.contains(7), arr)
let names: [UInt8: String] = [1: "one", 2: "two"]
print(names[1] ?? "?")
switch u {
case 0...100: print("low")
case 200: print("exactly 200")
default: print("other")
}
if true {
    let u: Int16 = -3
    print(u * 1000)
}
print(u)

// an integer literal next to a floating-point value is a floating-point literal
let r = 2.0
print(r * 3)
print(2.5 * 2)
let f: Float = 1
print(f / 4)
func half(_ v: Double) -> Double { return v / 2 }
print(half(3))

// no context at all: Int
let zeros = [1, 2].map { _ in 0 }
print(zeros)
var total = 0
for i in 0..<5 { total += i * 1_000_000_000 }
print(total)
for i in stride(from: 0, to: 10, by: 5) { print(i * 10_000_000_000) }
let neg = -5
print(abs(neg) * 1_000_000_000_000)
let tup = (1, 2.5)
print(tup.0 * 3_000_000_000, tup.1 * 2)

struct Wrapper<T> { var value: T }
let wi = Wrapper(value: 5)
print(wi.value + 3_000_000_000)
let wd = Wrapper(value: 1.5)
print(wd.value * 2)

struct Counter {
    var count: Int
    mutating func bump() { count += 1_000_000_000_000 }
}
var c = Counter(count: 1)
c.bump()
print(c.count)
