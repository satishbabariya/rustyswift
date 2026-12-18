// `BinaryInteger` members, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions are in its stdlib's
// `Integers.swift`.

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
}
