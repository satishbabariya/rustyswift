// `FloatingPoint` members, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions are in its stdlib's
// `FloatingPoint.swift`.

extension FloatingPoint {
    /// Whether this value is NaN: the one value not equal to itself.
    public var isNaN: Bool { self != self }

    /// Whether this value is zero, of either sign.
    public var isZero: Bool { self == 0 }

    /// The value `n` away from this one (`Strideable`): `self + n`.
    @inlinable
    public func advanced(by n: Self) -> Self { self + n }

    /// The distance from this value to `other` (`Strideable`): `other - self`.
    @inlinable
    public func distance(to other: Self) -> Self { other - self }
}
