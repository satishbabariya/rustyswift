// `FloatingPoint` members, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions are in its stdlib's
// `FloatingPoint.swift`: the protocol extension, written with the per-type requirements
// (`formSquareRoot()`, `formTruncatingRemainder(dividingBy:)`, `round(_:)`, `magnitude`,
// `infinity`), which `Numeric.swift` declares and implements.

extension FloatingPoint {
    /// Whether this value is NaN: the one value not equal to itself.
    @inlinable
    public var isNaN: Bool { self != self }

    /// Whether this value is zero, of either sign.
    @inlinable
    public var isZero: Bool { self == 0 }

    /// Whether this value is neither infinite nor NaN.
    @inlinable
    public var isFinite: Bool { magnitude < Self.infinity }

    /// Whether this value is positive or negative infinity.
    @inlinable
    public var isInfinite: Bool { magnitude == Self.infinity }

    /// The value `n` away from this one (`Strideable`): `self + n`.
    @inlinable
    public func advanced(by n: Self) -> Self { self + n }

    /// The distance from this value to `other` (`Strideable`): `other - self`.
    @inlinable
    public func distance(to other: Self) -> Self { other - self }

    /// The square root of this value, rounded to nearest.
    @inlinable
    public func squareRoot() -> Self {
        var r = self
        r.formSquareRoot()
        return r
    }

    /// The remainder of dividing this value by `other`, with the quotient truncated toward zero
    /// (C's `fmod`): it has this value's sign.
    @inlinable
    public func truncatingRemainder(dividingBy other: Self) -> Self {
        var r = self
        r.formTruncatingRemainder(dividingBy: other)
        return r
    }

    /// This value rounded to an integral value by `rule`. (`@_silgen_name`: the call lowering
    /// names the one-argument `rounded` so.)
    @inlinable
    @_silgen_name("ts_rounded_1")
    public func rounded(_ rule: FloatingPointRoundingRule) -> Self {
        var r = self
        r.round(rule)
        return r
    }

    /// This value rounded to the nearest integral value; halfway cases away from zero.
    @inlinable
    public func rounded() -> Self {
        var r = self
        r.round(.toNearestOrAwayFromZero)
        return r
    }

    /// Rounds this value to the nearest integral value; halfway cases away from zero. (Named
    /// `ts_round`: Rust's inherent `f64::round` returns a value instead.)
    @inlinable
    @_silgen_name("ts_round")
    public mutating func round() {
        self.round(.toNearestOrAwayFromZero)
    }
}
