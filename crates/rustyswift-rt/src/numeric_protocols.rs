//! Swift's numeric protocols as traits, for generic code: `func sum<T: Numeric>(_ xs: [T]) -> T`.
//!
//! Each is implemented by the Rust primitive numbers that conform in Swift. An integer literal
//! of a generic type `T: Numeric` lowers to `T::ts_from_int_literal(…)` (and a float literal of a
//! `T: FloatingPoint` to `T::ts_from_float_literal(…)`), Swift's `ExpressibleByIntegerLiteral`.

use crate::convert::ConvertFrom;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Rem, RemAssign, Sub, SubAssign};

/// Swift `AdditiveArithmetic`: `+`, `-` and `zero`.
pub trait AdditiveArithmetic:
    Copy + PartialEq + Default + std::fmt::Display + std::fmt::Debug + crate::SwiftDescription + Add<Output = Self> + Sub<Output = Self> + AddAssign + SubAssign
{
    /// Swift `zero` (a static property, lowered as `T::zero()`).
    fn zero() -> Self {
        Self::default()
    }
    /// An integer literal of this type (`ExpressibleByIntegerLiteral`).
    fn ts_from_int_literal(v: i128) -> Self;
    /// The value after `current` in a stride (`stride(from:to:by:)`): the `index`th step from
    /// `start`. `None` when it overflows: an integer stride ends there, as in Swift. A
    /// floating-point stride is `start + index * stride`, fused (Swift's `addingProduct`), so
    /// rounding errors do not accumulate.
    #[doc(hidden)]
    fn ts_stride_step(start: Self, stride: Self, index: i64, current: Self) -> Option<Self>;
}

/// Swift `Numeric`: `AdditiveArithmetic` with `*`.
pub trait Numeric: AdditiveArithmetic + Mul<Output = Self> + MulAssign {}

/// Swift `SignedNumeric`: `Numeric` with negation.
pub trait SignedNumeric: Numeric + Neg<Output = Self> {}

/// Swift `BinaryInteger`: integer division, remainder and comparison, the per-type members
/// (`magnitude`, `Self.max`, …) and the conversions from any integer (`T(exactly:)`,
/// `T(truncatingIfNeeded:)`, `T(clamping:)`, and `T(x)` through [`ts_int_convert`]). The
/// members written with these are the core's `extension BinaryInteger` (`stdlib/Integers.swift`).
pub trait BinaryInteger:
    Numeric
    + Ord
    + Eq
    + std::hash::Hash
    + Div<Output = Self>
    + DivAssign
    + Rem<Output = Self>
    + RemAssign
    + crate::numeric::SwiftInteger
    + crate::numeric::SwiftIntegerInit
    + crate::numeric::ExactSource
    + crate::numeric::TruncSource
    + crate::numeric::SwiftWrapping
    + ConvertFrom<i64, Output = Self>
    + ConvertFrom<f64, Output = Self>
{
}

/// Swift `FixedWidthInteger` (`Int.max` is `T::ts_max()`).
pub trait FixedWidthInteger: BinaryInteger {}

/// Swift `SignedInteger`.
pub trait SignedInteger: BinaryInteger + SignedNumeric {}

/// Swift `UnsignedInteger`.
pub trait UnsignedInteger: BinaryInteger {}

/// Swift `FloatingPoint`'s operators, literals and conversions, and `round(_:)`. The core's
/// `FloatingPoint` (`stdlib/Numeric.swift`) refines it with the other per-type requirements
/// (`magnitude`, `formSquareRoot()`, the constants, …), and its protocol extension
/// (`stdlib/FloatingPoint.swift`) is written with them.
pub trait FloatingPoint:
    SignedNumeric + PartialOrd + Div<Output = Self> + DivAssign + crate::numeric::SwiftRounding + ConvertFrom<i64, Output = Self> + ConvertFrom<f64, Output = Self>
{
    /// A floating-point literal of this type (`ExpressibleByFloatLiteral`).
    fn ts_from_float_literal(v: f64) -> Self;
}

/// Swift `BinaryFloatingPoint`.
pub trait BinaryFloatingPoint: FloatingPoint {}

macro_rules! signed_ints {
    ($($t:ty)*) => {$(
        impl AdditiveArithmetic for $t {
            #[inline]
            fn ts_from_int_literal(v: i128) -> Self {
                // Swift rejects a literal its type cannot hold; here the type is a generic's
                <$t>::try_from(v).unwrap_or_else(|_| panic!("integer literal {v} overflows when stored into '{}'", stringify!($t)))
            }
            #[inline]
            fn ts_stride_step(_start: Self, stride: Self, _index: i64, current: Self) -> Option<Self> {
                current.checked_add(stride)
            }
        }
        impl Numeric for $t {}
        impl SignedNumeric for $t {}
        impl BinaryInteger for $t {}
        impl FixedWidthInteger for $t {}
        impl SignedInteger for $t {}
    )*};
}
signed_ints!(i8 i16 i32 i64 isize);

macro_rules! unsigned_ints {
    ($($t:ty)*) => {$(
        impl AdditiveArithmetic for $t {
            #[inline]
            fn ts_from_int_literal(v: i128) -> Self {
                // Swift rejects a literal its type cannot hold; here the type is a generic's
                <$t>::try_from(v).unwrap_or_else(|_| panic!("integer literal {v} overflows when stored into '{}'", stringify!($t)))
            }
            #[inline]
            fn ts_stride_step(_start: Self, stride: Self, _index: i64, current: Self) -> Option<Self> {
                current.checked_add(stride)
            }
        }
        impl Numeric for $t {}
        impl BinaryInteger for $t {}
        impl FixedWidthInteger for $t {}
        impl UnsignedInteger for $t {}
    )*};
}
unsigned_ints!(u8 u16 u32 u64 usize);

macro_rules! floats {
    ($($t:ty)*) => {$(
        impl AdditiveArithmetic for $t {
            #[inline]
            fn ts_from_int_literal(v: i128) -> Self { v as $t }
            #[inline]
            fn ts_stride_step(start: Self, stride: Self, index: i64, _current: Self) -> Option<Self> {
                Some((index as $t).mul_add(stride, start))
            }
        }
        impl Numeric for $t {}
        impl SignedNumeric for $t {}
        impl FloatingPoint for $t {
            #[inline]
            fn ts_from_float_literal(v: f64) -> Self { v as $t }
        }
        impl BinaryFloatingPoint for $t {}
    )*};
}
floats!(f32 f64);

#[cfg(test)]
mod tests {
    use super::*;

    fn total<T: Numeric>(xs: &[T]) -> T {
        xs.iter().fold(T::ts_from_int_literal(0), |a, b| a + *b)
    }

    #[test]
    fn generic_sums() {
        assert_eq!(total(&[1i64, 2, 3]), 6);
        assert_eq!(total(&[1.5f64, 2.0]), 3.5);
        assert_eq!(<u8 as AdditiveArithmetic>::zero(), 0);
    }
}

/// An integer literal of a generic numeric type: `ts_int_literal::<T>(0)`.
#[inline]
pub fn ts_int_literal<T: AdditiveArithmetic>(v: i128) -> T {
    T::ts_from_int_literal(v)
}

/// `U(x)` where `x` or `U` is a generic integer (`numericCast`): the value, trapping as Swift
/// does when `U` cannot hold it. Both concrete, the conversion is `ts_convert`.
#[track_caller]
#[inline]
pub fn ts_int_convert<U: crate::numeric::SwiftIntegerInit, S: crate::numeric::ExactSource>(x: S) -> U {
    match U::init__exactly(x) {
        Some(v) => v,
        None => int_convert_failed::<U, S>(x),
    }
}

#[track_caller]
#[cold]
#[inline(never)]
fn int_convert_failed<U: crate::numeric::SwiftIntegerInit, S: crate::numeric::ExactSource>(x: S) -> ! {
    if x.ts_exact_int().is_some_and(|v| v < 0) && U::init__exactly(-1i64).is_none() {
        crate::functions::_trap("Fatal error: Negative value is not representable")
    }
    crate::functions::_trap("Fatal error: Not enough bits to represent the passed value")
}

/// A floating-point literal of a generic floating-point type.
pub fn ts_float_literal<T: FloatingPoint>(v: f64) -> T {
    T::ts_from_float_literal(v)
}
