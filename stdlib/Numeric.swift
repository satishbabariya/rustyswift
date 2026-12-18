// Swift's numeric protocols, declared by the core (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.10, #481). A constraint `T: FloatingPoint`
// names the core's trait, and the core's extensions (`FloatingPoint.swift`, `Integers.swift`)
// hang off it. Each refines the runtime's trait of the same name, which brings the operators,
// the literals and the conversions, and the per-type requirements that have not moved yet
// (`magnitude`, `Self.max`, `pi`, …). Swift's own declarations are in its stdlib's `Integers.swift`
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

/// A floating-point numeric type.
public protocol FloatingPoint: SignedNumeric, Comparable {}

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
extension Double: FloatingPoint, BinaryFloatingPoint {}
extension Float: FloatingPoint, BinaryFloatingPoint {}
