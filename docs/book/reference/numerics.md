# Numerics

## Integer types

| type | Rust | range |
|---|---|---|
| `Int` | `i64` | −2⁶³ … 2⁶³−1 |
| `Int8`, `Int16`, `Int32`, `Int64` | `i8` … `i64` | |
| `UInt` | `usize` | 0 … 2⁶⁴−1 on 64-bit targets (word-sized, as in Swift) |
| `UInt8`, `UInt16`, `UInt32`, `UInt64` | `u8` … `u64` | |

**`Int` is 64 bits on every platform.** That is what Swift's `Int` is on every platform it ships
on, and it is never Rust's default `i32`.

**`UInt` is word-sized**, as in Swift: it is Rust's `usize`, the type of the lengths, indices and
counts that Rust std returns and takes. `UInt64` is always 64 bits. An integer literal passed
directly to a Rust function or method takes the type of its parameter:

```swift
let xs = [1, 2, 3, 4, 5]
let n: UInt = xs.len()
print(n, xs.chunks(2).count(), xs.chunks(UInt(3)).count(), type(of: n), type(of: UInt64(n)))
let (tx, rx) = std.sync.mpsc.sync_channel<Int>(4)
tx.send(9).unwrap()
print(rx.recv().unwrap())
```

```output
5 3 2 UInt UInt64
9
```

```swift
print(Int.max, Int.min)
print(Int8.max, UInt8.max, Int32.min, UInt64.max)
print(Int16.bitWidth, UInt8.isSigned, Int8(-128).magnitude)
```

```output
9223372036854775807 -9223372036854775808
127 255 -2147483648 18446744073709551615
16 false 128
```

These, and the floating-point types' constants and `round(_:)`, are the standard library's
`BinaryInteger` and `FloatingPoint` requirements, written in RustySwift (`stdlib/Numeric.swift`)
as Swift's are generated per type.

## Floating-point types

`Double` is `f64` and `Float` is `f32`. They follow IEEE 754: division by zero gives infinity, and
invalid operations give NaN. They print the way Swift prints them, always with a fraction or an
exponent:

```swift
print(1.0, 0.5, 1.0 / 3.0, 1e16, 2.5e-5)
print(Float(0.1), Double(Float(0.1)))
print(1e300 * 1e300, Double.pi)
print(2.0.squareRoot(), sqrt(16.0), pow(2.0, 10.0), (2.5).rounded(), 3.7.rounded(.down))
print(7.0.truncatingRemainder(dividingBy: 2.0))
```

```output
1.0 0.5 0.3333333333333333 1e+16 2.5e-05
0.1 0.10000000149011612
inf 3.141592653589793
1.4142135623730951 4.0 1024.0 3.0 3.0
1.0
```

## Literals and inference

An integer literal takes its type from the context: an annotation, a parameter or field type, the
other operand of an operator, a return type, or the element type of a collection. With no context
it is an `Int`. A literal used as a `Double` or `Float` becomes a floating-point literal.

```swift
let a = 1 << 40                // Int, never i32
let b: UInt8 = 255
let c: Double = 2              // 2.0
func scale(_ x: Double) -> Double { x * 3 }
print(a, b, c, scale(1.5), [4, 8, 15].reduce(0, +) * 1_000_000_000)
```

```output
1099511627776 255 2.0 4.5 27000000000
```

## Arithmetic

`+`, `-`, `*`, `/` and `%` work on two values of the **same** type; there are no implicit
conversions between numeric types, as in Swift. Integer division truncates toward zero, and `%`
takes the sign of the left operand.

```swift
print(7 / 2, -7 / 2, 7 % 3, -7 % 3)
print(5 & 3, 5 | 3, 5 ^ 3, ~5, 1 << 3, 16 >> 2)
print(abs(-3), min(2, 5), max(2, 9, 4), 10.isMultiple(of: 5))
print(88.nonzeroBitCount, 88.trailingZeroBitCount, 88.leadingZeroBitCount)
```

```output
3 -3 1 -1
1 7 6 -6 8 4
3 2 9 true
3 3 57
```

```swift,fail
let i: Int = 3
let d: Double = 1.5
print(i * d)
```

```error
cannot multiply `Int` by `Double`
```

### Overflow traps

Integer overflow **traps** at run time, in debug and in release builds (RustySwift compiles every
program with Rust's overflow checks on). That is Swift's behaviour, and it differs from Rust's
release builds, which wrap silently.

```swift,trap
var x = Int.max
print("about to overflow")
x += 1
print(x)
```

```output
about to overflow
```

```trap
attempt to add with overflow
```

Division by zero traps too. When rustc can see it at compile time, it is a compile-time error:

```swift,fail
let a = 10
let b = a - 10
print(a / b)
```

```error
this operation will panic at runtime
```

The trap message is Rust's (`attempt to add with overflow`), not Swift's (`Arithmetic overflow`).

To get wrapping or checked arithmetic, use the reporting methods. The overflow operators `&+`, `&-`,
`&*` are not supported yet ([issue #50](https://github.com/satishbabariya/rustyswift/issues/50)).

```swift
let r = UInt8(200).addingReportingOverflow(100)
print(r.0, r.1)
```

```output
44 true
```

## Conversions

Converting between numeric types is explicit: `Int(x)`, `Double(x)`, `UInt8(x)`, and so on.
**Integer conversions check the range and trap** if the value does not fit, as in Swift. They never
truncate silently like Rust's `as`.

```swift
let big = 300
print(Int8(exactly: big) == nil, Int8(clamping: big), Int8(truncatingIfNeeded: big))
print(Double(7), Int(3.9), Int(-3.9), Float(2) / 3)
print(Int("42")!, Int("ff", radix: 16)!, String(255, radix: 2), Int("4x") == nil)
```

```output
true 127 44
7.0 3 -3 0.6666667
42 255 11111111 true
```

| conversion | on a value that does not fit |
|---|---|
| `Int8(x)` | traps |
| `Int8(exactly: x)` | `nil` |
| `Int8(clamping: x)` | the nearest representable value |
| `Int8(truncatingIfNeeded: x)` | keeps the low bits (two's complement) |
| `Int(d)` for a `Double` | truncates toward zero; traps on NaN, infinity or out of range |
| `Int(s)` for a `String` | `nil` if `s` is not a number |

```swift,trap
let n = 300
let byte = UInt8(n)
print(byte)
```

```trap
Not enough bits to represent the passed value
```

The same conversions work in generic code, between any two integer types: `Int(x)` for an
`x: T`, `T(x)`, `T(exactly:)`, `T(truncatingIfNeeded:)` and `T(clamping:)`, and `numericCast`,
which converts to the integer type the context asks for:

```swift
func widen<T: BinaryInteger>(_ xs: [T]) -> [Int] { xs.map { Int($0) } }
func narrow<T: BinaryInteger>(_ x: T) -> UInt8? { UInt8(exactly: x) }
let byte: UInt8 = numericCast(Int16(200))
print(widen([Int8(-3), Int8(4)]), narrow(UInt64(300)) == nil, byte)
```

```output
[-3, 4] true 200
```

`x as T` is reserved for literals and types that are already the same (`3 as Double`); it does not
convert values.

## Random numbers

`Int.random(in:)`, `Double.random(in:)`, `Bool.random()`, `randomElement()`, `shuffled()` and
`shuffle()` work as in Swift, and each also takes `using:` a generator. A type that conforms to
`RandomNumberGenerator` with a `mutating func next() -> UInt64` can be passed as one:

```swift
struct Lcg: RandomNumberGenerator {
    var state: UInt64
    mutating func next() -> UInt64 {
        state = state &* 6364136223846793005 &+ 1442695040888963407
        return state
    }
}
var g = Lcg(state: 42)
let roll = Int.random(in: 1...6, using: &g)
print((1...6).contains(roll), [1, 2, 3].shuffled(using: &g).count)
```

```output
true 3
```

The algorithms are Swift's (`next(upperBound:)`, the scaling of a random significand, the
Fisher–Yates walk of `shuffle`), so a seeded generator gives the same values in both. The
default generator is seeded per thread and is not suitable for cryptography.

## Not supported yet

- Hexadecimal floating-point literals.
- The overflow operators `&+`, `&-`, `&*`, `&<<`, `&>>`
  ([issue #50](https://github.com/satishbabariya/rustyswift/issues/50)).
