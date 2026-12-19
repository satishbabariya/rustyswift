// `BinaryInteger` members, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions are in its stdlib's
// `Integers.swift`.
//
// The per-type requirements (`magnitude`, `Self.max`, `Self.min`, `Self.bitWidth`, `isSigned`)
// are declared and implemented in `Numeric.swift`, as Swift's are generated per type. Rust's
// compiler intrinsics are this library's `Builtin`: they are generic over the integer types, as
// `Builtin.int_ctpop` is in Swift.

extension BinaryInteger {
    /// Whether this value is a multiple of `other`: `self == other * k` for some `k`. Only zero
    /// is a multiple of zero.
    @inlinable
    public func isMultiple(of other: Self) -> Bool {
        if other == 0 { return self == 0 }
        // `Int.min % -1` overflows; every value is a multiple of -1
        if other < 0 && other + 1 == 0 { return true }
        return self % other == 0
    }

    /// The quotient and remainder of dividing this value by `rhs`, rounding toward zero. Traps
    /// when `rhs` is zero, or on overflow (`Int.min` by -1), at the caller.
    @inlinable
    @track_caller
    public func quotientAndRemainder(dividingBy rhs: Self) -> (quotient: Self, remainder: Self) {
        (self / rhs, self % rhs)
    }

    /// The number of zero bits after the least significant one bit (the bit width for zero).
    public var trailingZeroBitCount: Int { Int(std.intrinsics.cttz(self)) }

    /// The integer types' `advanced(by:)` (`Strideable`, `Numeric.swift`; the stride is an `Int`).
    /// Traps, at the caller, when the result does not fit.
    @inlinable
    @track_caller
    func _advanced(by n: Int) -> Self {
        // narrower than `Int`: the sum in `Int`, where a wrapped sum is out of this type's range too
        if Self.bitWidth < Int.bitWidth {
            return Self(Int(self) &+ n)
        }
        let (result, overflow) = Self.min != Self.zero || n >= 0
            ? self.addingReportingOverflow(Self(n))
            : self.subtractingReportingOverflow(Self(n.magnitude))
        if overflow {
            _notEnoughBits()
        }
        return result
    }

    /// The integer types' stride step (`Strideable._step`, `Numeric.swift`): `advanced(by:)`, or
    /// `nil` where the result does not fit, so that a stride ends there instead of trapping.
    @inlinable
    func _advancedIfRepresentable(by n: Int) -> Self? {
        if Self.bitWidth < Int.bitWidth {
            return Self(exactly: Int(self) &+ n)
        }
        let (result, overflow) = Self.min != Self.zero || n >= 0
            ? self.addingReportingOverflow(Self(n))
            : self.subtractingReportingOverflow(Self(n.magnitude))
        return overflow ? nil : result
    }

    /// The integer types' `distance(to:)`: `other - self`, as an `Int`.
    /// Traps, at the caller, when it does not fit.
    @inlinable
    @track_caller
    func _distance(to other: Self) -> Int {
        // narrower than `Int`: the difference in `Int` cannot overflow
        if Self.bitWidth < Int.bitWidth {
            return Int(other) &- Int(self)
        }
        if Self.min != Self.zero {
            let (d, overflow) = Int(other).subtractingReportingOverflow(Int(self))
            if overflow {
                _distanceNotRepresentable()
            }
            return d
        }
        // `UInt`, `UInt64`: the difference's magnitude, which `Int` holds up to `Int.max` (and
        // `Int.min` for a negative one)
        if self > other {
            let d = self - other
            if d - 1 > Self(Int.max) {
                _distanceNotRepresentable()
            }
            return 0 &- Int(truncatingIfNeeded: d)
        }
        let d = other - self
        if d > Self(Int.max) {
            _distanceNotRepresentable()
        }
        return Int(truncatingIfNeeded: d)
    }
}

extension FixedWidthInteger {
    /// The number of one bits in this value's two's complement representation.
    public var nonzeroBitCount: Int { Int(std.intrinsics.ctpop(self)) }

    /// The number of zero bits before the most significant one bit (the bit width for zero).
    public var leadingZeroBitCount: Int { Int(std.intrinsics.ctlz(self)) }
}

/// `x` converted to the integer type `U`, trapping when `U` cannot hold it: Swift's
/// `numericCast`, for code generic over two integer types.
@inlinable
@track_caller
public func numericCast<T: BinaryInteger, U: BinaryInteger>(_ x: T) -> U {
    U(x)
}

// The failing paths, out of line so that an inlined member stays small at its call.

@track_caller
@inline(never)
@cold
func _notEnoughBits() -> Never {
    _trap("Fatal error: Not enough bits to represent the passed value")
}

@track_caller
@inline(never)
@cold
func _distanceNotRepresentable() -> Never {
    _trap("Fatal error: Distance is not representable in Int")
}
