//! Swift `BinaryInteger` / `FloatingPoint` members on Rust's primitive numbers.

/// Swift integer members, for every Rust integer type.
pub trait SwiftInteger: Sized {
    /// Swift `Magnitude` (the unsigned type of the same width).
    type Magnitude;
    /// Swift `isMultiple(of:)` (`x.isMultiple(of: 0)` is true only for 0).
    fn isMultiple__of(&self, other: Self) -> bool;
    /// Swift `magnitude`.
    fn magnitude(&self) -> Self::Magnitude;
    /// Swift `quotientAndRemainder(dividingBy:)`.
    fn quotientAndRemainder__dividingBy(&self, other: Self) -> (Self, Self);
    /// Swift `Int.max`, a static property lowered as `i64::ts_max()` (renamed: collides with `Ord::max`).
    fn ts_max() -> Self;
    /// Swift `Int.min`, a static property lowered as `i64::ts_min()` (renamed: collides with `Ord::min`).
    fn ts_min() -> Self;
}

macro_rules! int_impls {
    ($($t:ty => $m:ty),*) => {$(
        impl SwiftInteger for $t {
            type Magnitude = $m;
            fn isMultiple__of(&self, other: $t) -> bool {
                if other == 0 { *self == 0 } else { self.wrapping_rem(other) == 0 }
            }
            fn magnitude(&self) -> $m {
                self.unsigned_abs()
            }
            #[track_caller]
            fn quotientAndRemainder__dividingBy(&self, other: $t) -> ($t, $t) {
                (*self / other, *self % other)
            }
            fn ts_max() -> $t { <$t>::MAX }
            fn ts_min() -> $t { <$t>::MIN }
        }
    )*};
}
macro_rules! uint_magnitude {
    ($($t:ty),*) => {$(
        impl UnsignedAbsShim for $t { fn unsigned_abs(self) -> $t { self } }
    )*};
}
/// `unsigned_abs` for unsigned types (identity), so one macro covers all integers.
trait UnsignedAbsShim {
    fn unsigned_abs(self) -> Self;
}
uint_magnitude!(u8, u16, u32, u64, u128, usize);
int_impls!(
    i8 => u8, i16 => u16, i32 => u32, i64 => u64, i128 => u128, isize => usize,
    u8 => u8, u16 => u16, u32 => u32, u64 => u64, u128 => u128, usize => usize
);

/// Swift `FloatingPoint` members, for `f64` (`Double`) and `f32` (`Float`).
pub trait SwiftFloatingPoint: Sized {
    /// Swift `squareRoot()`.
    fn squareRoot(&self) -> Self;
    /// Swift `rounded()` (to nearest, ties away from zero).
    fn rounded(&self) -> Self;
    /// Swift `isNaN`.
    fn isNaN(&self) -> bool;
    /// Swift `isInfinite`.
    fn isInfinite(&self) -> bool;
    /// Swift `isFinite`.
    fn isFinite(&self) -> bool;
    /// Swift `isZero`.
    fn isZero(&self) -> bool;
    /// Swift `magnitude` (absolute value).
    fn magnitude(&self) -> Self;
    /// Swift `truncatingRemainder(dividingBy:)` (Rust `%`).
    fn truncatingRemainder__dividingBy(&self, other: Self) -> Self;
    /// Swift `Double.pi` (a static property, lowered as `f64::pi()`).
    fn pi() -> Self;
    /// Swift `Double.infinity`.
    fn infinity() -> Self;
    /// Swift `Double.nan`.
    fn nan() -> Self;
    /// Swift `Double.greatestFiniteMagnitude`.
    fn greatestFiniteMagnitude() -> Self;
}

macro_rules! float_impls {
    ($($t:ident),*) => {$(
        impl SwiftFloatingPoint for $t {
            fn squareRoot(&self) -> $t { self.sqrt() }
            fn rounded(&self) -> $t { self.round() }
            fn isNaN(&self) -> bool { self.is_nan() }
            fn isInfinite(&self) -> bool { self.is_infinite() }
            fn isFinite(&self) -> bool { self.is_finite() }
            fn isZero(&self) -> bool { *self == 0.0 }
            fn magnitude(&self) -> $t { self.abs() }
            fn truncatingRemainder__dividingBy(&self, other: $t) -> $t { *self % other }
            fn pi() -> $t { std::$t::consts::PI }
            fn infinity() -> $t { $t::INFINITY }
            fn nan() -> $t { $t::NAN }
            fn greatestFiniteMagnitude() -> $t { $t::MAX }
        }
    )*};
}
float_impls!(f64, f32);

/// Absolute value for the free function [`abs`](crate::functions::abs).
pub trait SwiftAbs {
    /// `|self|` (traps on `Int.min`, like Swift).
    fn ts_abs(self) -> Self;
}
macro_rules! abs_impls {
    ($($t:ty),*) => {$(
        impl SwiftAbs for $t {
            #[track_caller]
            fn ts_abs(self) -> $t { self.abs() }
        }
    )*};
}
abs_impls!(i8, i16, i32, i64, i128, isize, f32, f64);
