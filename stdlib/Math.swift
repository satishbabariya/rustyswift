// Foundation's `sqrt`, `pow`, `floor` and `ceil` on `Double`, written in RustySwift (the crate
// `rustyswift_core`). Each is the Rust `f64` method of the same meaning.

/// The square root of `x`.
@inlinable
public func sqrt(_ x: Double) -> Double {
    x.sqrt()
}

/// `x` raised to the power `y`.
@inlinable
public func pow(_ x: Double, _ y: Double) -> Double {
    x.powf(y)
}

/// The largest integral value not greater than `x`.
@inlinable
public func floor(_ x: Double) -> Double {
    x.floor()
}

/// The smallest integral value not less than `x`.
@inlinable
public func ceil(_ x: Double) -> Double {
    x.ceil()
}
