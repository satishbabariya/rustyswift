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
// types conform to them.

/// An integer type with a binary representation. (`max`, `min` and `bitWidth` are
/// `FixedWidthInteger`'s in Swift. Every integer type here has a fixed width, and the extension in
/// `Integers.swift` is written with them, so they are required here, as the runtime had them.)
public protocol BinaryInteger: Numeric, Comparable, Hashable {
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
public protocol FloatingPoint: SignedNumeric, Comparable {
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
extension Int: BinaryInteger, FixedWidthInteger, SignedInteger {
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
}
extension Int8: BinaryInteger, FixedWidthInteger, SignedInteger {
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
}
extension Int16: BinaryInteger, FixedWidthInteger, SignedInteger {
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
}
extension Int32: BinaryInteger, FixedWidthInteger, SignedInteger {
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
}
extension UInt: BinaryInteger, FixedWidthInteger, UnsignedInteger {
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
}
extension UInt64: BinaryInteger, FixedWidthInteger, UnsignedInteger {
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
}
extension UInt8: BinaryInteger, FixedWidthInteger, UnsignedInteger {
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
}
extension UInt16: BinaryInteger, FixedWidthInteger, UnsignedInteger {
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
}
extension UInt32: BinaryInteger, FixedWidthInteger, UnsignedInteger {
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
}
extension Double: FloatingPoint, BinaryFloatingPoint {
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
extension Float: FloatingPoint, BinaryFloatingPoint {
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
