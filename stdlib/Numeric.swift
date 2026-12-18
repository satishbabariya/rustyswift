// Swift's numeric protocols, declared by the core (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.10, #481). A constraint `T: FloatingPoint`
// names the core's trait, and the core's extensions (`FloatingPoint.swift`, `Integers.swift`)
// hang off it. Each refines the runtime's trait of the same name, which brings the operators,
// the literals and the conversions, and the per-type requirements that have not moved yet (the
// integers' `magnitude` and `Self.max`, the floats' `round(_:)`). `FloatingPoint`'s other
// requirements are declared and implemented here (§2.11). Swift's own declarations are in its stdlib's `Integers.swift`
// and `FloatingPoint.swift`; the conformances below are what its `IntegerTypes.swift.gyb` and
// `FloatingPointTypes.swift.gyb` generate per type.
//
// `AdditiveArithmetic`, `Numeric` and `SignedNumeric` stay the runtime's: the program's own
// types conform to them.

/// An integer type with a binary representation.
public protocol BinaryInteger: Numeric, Comparable, Hashable {}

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
}

/// A radix-2 (binary) floating-point type.
public protocol BinaryFloatingPoint: FloatingPoint {}

// (`Int64` is `Int`, and `Float64` is `Double`: the same Rust types)
extension Int: BinaryInteger, FixedWidthInteger, SignedInteger {}
extension Int8: BinaryInteger, FixedWidthInteger, SignedInteger {}
extension Int16: BinaryInteger, FixedWidthInteger, SignedInteger {}
extension Int32: BinaryInteger, FixedWidthInteger, SignedInteger {}
extension UInt: BinaryInteger, FixedWidthInteger, UnsignedInteger {}
extension UInt64: BinaryInteger, FixedWidthInteger, UnsignedInteger {}
extension UInt8: BinaryInteger, FixedWidthInteger, UnsignedInteger {}
extension UInt16: BinaryInteger, FixedWidthInteger, UnsignedInteger {}
extension UInt32: BinaryInteger, FixedWidthInteger, UnsignedInteger {}
extension Double: FloatingPoint, BinaryFloatingPoint {
    public static var pi: Double { 3.141592653589793 }
    public static var infinity: Double { 1.0 / 0.0 }
    public static var nan: Double { 0.0 / 0.0 }
    public static var greatestFiniteMagnitude: Double { 1.7976931348623157e308 }
    public static var leastNonzeroMagnitude: Double { 4.9406564584124654e-324 }
    public static var leastNormalMagnitude: Double { 2.2250738585072014e-308 }
    public static var ulpOfOne: Double { 2.220446049250313e-16 }
    public var magnitude: Double { std.intrinsics.fabs(self) }
    public var sign: FloatingPointSign { self.is_sign_negative() ? .minus : .plus }
    @inlinable
    public mutating func formSquareRoot() { self = std.intrinsics.sqrt(self) }
    @inlinable
    public mutating func formTruncatingRemainder(dividingBy other: Double) { self %= other }
}

// `Float.pi` is rounded toward zero, as Swift's is: 3.1415925, one ulp below the nearest `Float`
extension Float: FloatingPoint, BinaryFloatingPoint {
    public static var pi: Float { 3.1415925 }
    public static var infinity: Float { 1.0 / 0.0 }
    public static var nan: Float { 0.0 / 0.0 }
    public static var greatestFiniteMagnitude: Float { 3.4028235e38 }
    public static var leastNonzeroMagnitude: Float { 1.4e-45 }
    public static var leastNormalMagnitude: Float { 1.17549435e-38 }
    public static var ulpOfOne: Float { 1.1920929e-7 }
    public var magnitude: Float { std.intrinsics.fabs(self) }
    public var sign: FloatingPointSign { self.is_sign_negative() ? .minus : .plus }
    @inlinable
    public mutating func formSquareRoot() { self = std.intrinsics.sqrt(self) }
    @inlinable
    public mutating func formTruncatingRemainder(dividingBy other: Float) { self %= other }
}
