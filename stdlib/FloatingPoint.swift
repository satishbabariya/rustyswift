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

    /// The IEEE 754 remainder of dividing this value by `other`: `self - other * q`, with `q` the
    /// quotient rounded to the nearest integer, ties to even. It lies within `other`'s half
    /// magnitude.
    @inlinable
    public func remainder(dividingBy other: Self) -> Self {
        var r = truncatingRemainder(dividingBy: other)
        let m = other.magnitude
        let twice = r.magnitude + r.magnitude
        if twice > m || (twice == m && ((self - r) / other).truncatingRemainder(dividingBy: 2) != 0) {
            r = r > 0 ? r - m : r + m
        }
        return r
    }

    /// Replaces this value with its IEEE 754 remainder of dividing by `other`.
    @inlinable
    public mutating func formRemainder(dividingBy other: Self) {
        self = remainder(dividingBy: other)
    }

    /// This value rounded to an integral value by `rule`. (Its Rust name is `ts_rounded_1`, the
    /// call lowering's name for the one-argument `rounded`.)
    @inlinable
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

    /// Rounds this value to the nearest integral value; halfway cases away from zero. (Its Rust
    /// name is `ts_round`, by arity: Rust's inherent `f64::round` returns a value instead.)
    @inlinable
    public mutating func round() {
        self.round(.toNearestOrAwayFromZero)
    }
}
