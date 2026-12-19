// Swift's numeric protocols, declared by the core (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.10, #481). A constraint `T: FloatingPoint`
// names the core's trait, and the core's extensions (`FloatingPoint.swift`, `Integers.swift`)
// hang off it. Each refines the runtime's trait of the same name, which brings the operators,
// the literals and the conversions. The per-type requirements are declared and implemented here
// (§2.11, §2.14). Swift's own declarations are in its stdlib's `Integers.swift`
// and `FloatingPoint.swift`; the conformances below are what its `IntegerTypes.swift.gyb` and
// `FloatingPointTypes.swift.gyb` generate per type.
//
// `AdditiveArithmetic`, `Numeric` and `SignedNumeric` stay the runtime's: the program's own
// types conform to them. `Strideable` is the core's alone (§2.16, §2.17): no runtime trait
// refines it, and a program's types conform to it.

/// A type whose values can be offset and measured by a `Stride`: the integers (by `Int`), the
/// floating-point types (by themselves), and a program's own types (`struct Day: Strideable`,
/// whose `==` and `<` the compiler then writes with `distance(to:)`, as Swift's
/// `extension Strideable` does). `stride(from:to:by:)` is written over it (`Stride.swift`).
public protocol Strideable: Comparable {
    /// The type of a distance between two values.
    associatedtype Stride: Comparable, SignedNumeric
    /// The distance from this value to `other`: `other - self`.
    func distance(to other: Self) -> Stride
    /// The value `n` away from this one: `self + n`.
    func advanced(by n: Stride) -> Self
    /// The value after `current` in a stride from `start`, `n` steps in (Swift's `_step`), or
    /// `nil` where the stride ends: an integer stride ends where the next value would overflow,
    /// and a floating-point one computes `start + n * stride`, so rounding errors do not
    /// accumulate. Any other type advances `current` by `stride`.
    static func _step(after current: Self, from start: Self, by stride: Stride, index n: Int) -> Self?
}

extension Strideable {
    @inlinable
    public static func _step(after current: Self, from start: Self, by stride: Stride, index n: Int) -> Self? {
        current.advanced(by: stride)
    }
}

/// An integer type with a binary representation. (`max`, `min` and `bitWidth` are
/// `FixedWidthInteger`'s in Swift. Every integer type here has a fixed width, and the extension in
/// `Integers.swift` is written with them, so they are required here, as the runtime had them.)
public protocol BinaryInteger: Numeric, Comparable, Hashable, Strideable where Stride == Int {
    /// The type of `magnitude`: the unsigned integer type of the same width.
    associatedtype Magnitude
    /// The absolute value of this value, as a `Magnitude`: `Int8(-128).magnitude` is 128.
    var magnitude: Magnitude { get }
    /// Whether this type can represent negative values.
    static var isSigned: Bool { get }
    /// The largest value of this type. (`ts_max`: Rust's `Ord::max` has the name.)
    @_silgen_name("ts_max")
    static var max: Self { get }
    /// The smallest value of this type. (`ts_min`: Rust's `Ord::min` has the name.)
    @_silgen_name("ts_min")
    static var min: Self { get }
    /// The number of bits of this type's representation.
    static var bitWidth: Int { get }
}

/// An integer type that uses a fixed size for every instance.
public protocol FixedWidthInteger: BinaryInteger {}

/// An integer type that can represent both positive and negative values.
public protocol SignedInteger: BinaryInteger, SignedNumeric {}

/// An integer type that can represent only nonnegative values.
public protocol UnsignedInteger: BinaryInteger {}

/// A floating-point numeric type. The requirements are implemented per type below; the members
/// written with them are the protocol extension in `FloatingPoint.swift`.
public protocol FloatingPoint: SignedNumeric, Comparable, Strideable where Stride == Self {
    /// The mathematical constant pi, rounded toward zero.
    static var pi: Self { get }
    /// Positive infinity.
    static var infinity: Self { get }
    /// A quiet NaN.
    static var nan: Self { get }
    /// The greatest finite number.
    static var greatestFiniteMagnitude: Self { get }
    /// The least positive number (a subnormal).
    static var leastNonzeroMagnitude: Self { get }
    /// The least positive normal number.
    static var leastNormalMagnitude: Self { get }
    /// The unit in the last place of 1.0.
    static var ulpOfOne: Self { get }
    /// The magnitude of this value: its absolute value.
    var magnitude: Self { get }
    /// The sign of this value: `.minus` when its sign bit is set (also for -0.0 and negative NaNs).
    var sign: FloatingPointSign { get }
    /// Replaces this value with its square root, rounded to nearest.
    mutating func formSquareRoot()
    /// Replaces this value with the remainder of dividing it by `other`, the quotient truncated
    /// toward zero.
    mutating func formTruncatingRemainder(dividingBy other: Self)
    /// Rounds this value to an integral value by `rule`. (`ts_round_1`: `round()` is an overload
    /// by arity, and Rust's inherent `f64::round` has the name.)
    @_silgen_name("ts_round_1")
    mutating func round(_ rule: FloatingPointRoundingRule)
}

/// A radix-2 (binary) floating-point type.
public protocol BinaryFloatingPoint: FloatingPoint {}

// (`Int64` is `Int`, and `Float64` is `Double`: the same Rust types)
extension Int: Strideable, BinaryInteger, FixedWidthInteger, SignedInteger {
    public typealias Magnitude = UInt64
    @inlinable
    public var magnitude: UInt64 { self.unsigned_abs() }
    @inlinable
    public static var isSigned: Bool { true }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: Int { 9223372036854775807 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: Int { -9223372036854775808 }
    @inlinable
    public static var bitWidth: Int { 64 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> Int { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: Int) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: Int, from start: Int, by stride: Int, index n: Int) -> Int? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension Int8: Strideable, BinaryInteger, FixedWidthInteger, SignedInteger {
    public typealias Magnitude = UInt8
    @inlinable
    public var magnitude: UInt8 { self.unsigned_abs() }
    @inlinable
    public static var isSigned: Bool { true }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: Int8 { 127 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: Int8 { -128 }
    @inlinable
    public static var bitWidth: Int { 8 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> Int8 { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: Int8) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: Int8, from start: Int8, by stride: Int, index n: Int) -> Int8? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension Int16: Strideable, BinaryInteger, FixedWidthInteger, SignedInteger {
    public typealias Magnitude = UInt16
    @inlinable
    public var magnitude: UInt16 { self.unsigned_abs() }
    @inlinable
    public static var isSigned: Bool { true }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: Int16 { 32767 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: Int16 { -32768 }
    @inlinable
    public static var bitWidth: Int { 16 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> Int16 { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: Int16) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: Int16, from start: Int16, by stride: Int, index n: Int) -> Int16? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension Int32: Strideable, BinaryInteger, FixedWidthInteger, SignedInteger {
    public typealias Magnitude = UInt32
    @inlinable
    public var magnitude: UInt32 { self.unsigned_abs() }
    @inlinable
    public static var isSigned: Bool { true }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: Int32 { 2147483647 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: Int32 { -2147483648 }
    @inlinable
    public static var bitWidth: Int { 32 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> Int32 { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: Int32) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: Int32, from start: Int32, by stride: Int, index n: Int) -> Int32? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension UInt: Strideable, BinaryInteger, FixedWidthInteger, UnsignedInteger {
    public typealias Magnitude = UInt
    @inlinable
    public var magnitude: UInt { self }
    @inlinable
    public static var isSigned: Bool { false }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: UInt { 18446744073709551615 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: UInt { 0 }
    @inlinable
    public static var bitWidth: Int { 64 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> UInt { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: UInt) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: UInt, from start: UInt, by stride: Int, index n: Int) -> UInt? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension UInt64: Strideable, BinaryInteger, FixedWidthInteger, UnsignedInteger {
    public typealias Magnitude = UInt64
    @inlinable
    public var magnitude: UInt64 { self }
    @inlinable
    public static var isSigned: Bool { false }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: UInt64 { 18446744073709551615 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: UInt64 { 0 }
    @inlinable
    public static var bitWidth: Int { 64 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> UInt64 { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: UInt64) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: UInt64, from start: UInt64, by stride: Int, index n: Int) -> UInt64? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension UInt8: Strideable, BinaryInteger, FixedWidthInteger, UnsignedInteger {
    public typealias Magnitude = UInt8
    @inlinable
    public var magnitude: UInt8 { self }
    @inlinable
    public static var isSigned: Bool { false }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: UInt8 { 255 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: UInt8 { 0 }
    @inlinable
    public static var bitWidth: Int { 8 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> UInt8 { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: UInt8) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: UInt8, from start: UInt8, by stride: Int, index n: Int) -> UInt8? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension UInt16: Strideable, BinaryInteger, FixedWidthInteger, UnsignedInteger {
    public typealias Magnitude = UInt16
    @inlinable
    public var magnitude: UInt16 { self }
    @inlinable
    public static var isSigned: Bool { false }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: UInt16 { 65535 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: UInt16 { 0 }
    @inlinable
    public static var bitWidth: Int { 16 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> UInt16 { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: UInt16) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: UInt16, from start: UInt16, by stride: Int, index n: Int) -> UInt16? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension UInt32: Strideable, BinaryInteger, FixedWidthInteger, UnsignedInteger {
    public typealias Magnitude = UInt32
    @inlinable
    public var magnitude: UInt32 { self }
    @inlinable
    public static var isSigned: Bool { false }
    @inlinable
    @_silgen_name("ts_max")
    public static var max: UInt32 { 4294967295 }
    @inlinable
    @_silgen_name("ts_min")
    public static var min: UInt32 { 0 }
    @inlinable
    public static var bitWidth: Int { 32 }
    public typealias Stride = Int
    @inlinable
    @track_caller
    public func advanced(by n: Int) -> UInt32 { self._advanced(by: n) }
    @inlinable
    @track_caller
    public func distance(to other: UInt32) -> Int { self._distance(to: other) }
    @inlinable
    public static func _step(after current: UInt32, from start: UInt32, by stride: Int, index n: Int) -> UInt32? {
        current._advancedIfRepresentable(by: stride)
    }
}
extension Double: Strideable, FloatingPoint, BinaryFloatingPoint {
    public typealias Stride = Double
    @inlinable
    public func advanced(by n: Double) -> Double { self + n }
    @inlinable
    public func distance(to other: Double) -> Double { other - self }
    /// `start + n * stride`, fused, so that rounding errors do not accumulate
    @inlinable
    public static func _step(after current: Double, from start: Double, by stride: Double, index n: Int) -> Double? {
        Double(n).mul_add(stride, start)
    }
    @inlinable
    public static var pi: Double { 3.141592653589793 }
    @inlinable
    public static var infinity: Double { 1.0 / 0.0 }
    @inlinable
    public static var nan: Double { 0.0 / 0.0 }
    @inlinable
    public static var greatestFiniteMagnitude: Double { 1.7976931348623157e308 }
    @inlinable
    public static var leastNonzeroMagnitude: Double { 4.9406564584124654e-324 }
    @inlinable
    public static var leastNormalMagnitude: Double { 2.2250738585072014e-308 }
    @inlinable
    public static var ulpOfOne: Double { 2.220446049250313e-16 }
    @inlinable
    public var magnitude: Double { std.intrinsics.fabs(self) }
    @inlinable
    public var sign: FloatingPointSign { self.is_sign_negative() ? .minus : .plus }
    @inlinable
    public mutating func formSquareRoot() { self = std.intrinsics.sqrt(self) }
    @inlinable
    public mutating func formTruncatingRemainder(dividingBy other: Double) { self %= other }
    @inlinable
    @_silgen_name("ts_round_1")
    public mutating func round(_ rule: FloatingPointRoundingRule) {
        switch rule {
        case .toNearestOrAwayFromZero: self = std.intrinsics.round(self)
        case .toNearestOrEven: self = std.intrinsics.round_ties_even(self)
        case .up: self = std.intrinsics.ceil(self)
        case .down: self = std.intrinsics.floor(self)
        case .towardZero: self = std.intrinsics.trunc(self)
        case .awayFromZero: self = self < 0 ? std.intrinsics.floor(self) : std.intrinsics.ceil(self)
        }
    }
}

// `Float.pi` is rounded toward zero, as Swift's is: 3.1415925, one ulp below the nearest `Float`
extension Float: Strideable, FloatingPoint, BinaryFloatingPoint {
    public typealias Stride = Float
    @inlinable
    public func advanced(by n: Float) -> Float { self + n }
    @inlinable
    public func distance(to other: Float) -> Float { other - self }
    /// `start + n * stride`, fused, so that rounding errors do not accumulate
    @inlinable
    public static func _step(after current: Float, from start: Float, by stride: Float, index n: Int) -> Float? {
        Float(n).mul_add(stride, start)
    }
    @inlinable
    public static var pi: Float { 3.1415925 }
    @inlinable
    public static var infinity: Float { 1.0 / 0.0 }
    @inlinable
    public static var nan: Float { 0.0 / 0.0 }
    @inlinable
    public static var greatestFiniteMagnitude: Float { 3.4028235e38 }
    @inlinable
    public static var leastNonzeroMagnitude: Float { 1.4e-45 }
    @inlinable
    public static var leastNormalMagnitude: Float { 1.17549435e-38 }
    @inlinable
    public static var ulpOfOne: Float { 1.1920929e-7 }
    @inlinable
    public var magnitude: Float { std.intrinsics.fabs(self) }
    @inlinable
    public var sign: FloatingPointSign { self.is_sign_negative() ? .minus : .plus }
    @inlinable
    public mutating func formSquareRoot() { self = std.intrinsics.sqrt(self) }
    @inlinable
    public mutating func formTruncatingRemainder(dividingBy other: Float) { self %= other }
    @inlinable
    @_silgen_name("ts_round_1")
    public mutating func round(_ rule: FloatingPointRoundingRule) {
        switch rule {
        case .toNearestOrAwayFromZero: self = std.intrinsics.round(self)
        case .toNearestOrEven: self = std.intrinsics.round_ties_even(self)
        case .up: self = std.intrinsics.ceil(self)
        case .down: self = std.intrinsics.floor(self)
        case .towardZero: self = std.intrinsics.trunc(self)
        case .awayFromZero: self = self < 0 ? std.intrinsics.floor(self) : std.intrinsics.ceil(self)
        }
    }
}
