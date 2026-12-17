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
    /// Swift `nonzeroBitCount` (the number of one bits).
    fn nonzeroBitCount(&self) -> i64;
    /// Swift `leadingZeroBitCount`.
    fn leadingZeroBitCount(&self) -> i64;
    /// Swift `trailingZeroBitCount` (the bit width for zero).
    fn trailingZeroBitCount(&self) -> i64;
    /// Swift `Int.bitWidth`, a static property lowered as `i64::bitWidth()`.
    fn bitWidth() -> i64;
    /// Swift `advanced(by:)` (`Strideable`; the stride is an `Int`). Traps on overflow.
    fn advanced__by(&self, n: i64) -> Self;
    /// Swift `distance(to:)` (`Strideable`): `other - self`, as an `Int`. Traps on overflow.
    fn distance__to(&self, other: Self) -> i64;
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
            fn nonzeroBitCount(&self) -> i64 { self.count_ones() as i64 }
            fn leadingZeroBitCount(&self) -> i64 { self.leading_zeros() as i64 }
            fn trailingZeroBitCount(&self) -> i64 { self.trailing_zeros() as i64 }
            fn bitWidth() -> i64 { <$t>::BITS as i64 }
            #[track_caller]
            fn advanced__by(&self, n: i64) -> $t {
                (*self as i128).checked_add(n as i128).and_then(|v| <$t>::try_from(v).ok())
                    .unwrap_or_else(|| panic!("Fatal error: arithmetic overflow"))
            }
            #[track_caller]
            fn distance__to(&self, other: $t) -> i64 {
                (other as i128).checked_sub(*self as i128).and_then(|v| i64::try_from(v).ok())
                    .unwrap_or_else(|| panic!("Fatal error: arithmetic overflow"))
            }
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
    /// Swift `Double.leastNonzeroMagnitude` (the smallest subnormal).
    fn leastNonzeroMagnitude() -> Self;
    /// Swift `Double.leastNormalMagnitude`.
    fn leastNormalMagnitude() -> Self;
    /// Swift `Double.ulpOfOne`.
    fn ulpOfOne() -> Self;
    /// Swift `sign`: `.minus` when the sign bit is set (also for `-0.0` and negative NaNs).
    fn sign(&self) -> FloatingPointSign;
    /// Swift `advanced(by:)` (`Strideable`): `self + n`.
    fn advanced__by(&self, n: Self) -> Self;
    /// Swift `distance(to:)` (`Strideable`): `other - self`.
    fn distance__to(&self, other: Self) -> Self;
}

/// Swift `FloatingPointSign`, the type of `x.sign`. The compiler resolves `.plus` and `.minus`
/// to its cases when no enum of the program has a case of that name.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatingPointSign {
    /// A positive value (sign bit clear).
    plus,
    /// A negative value (sign bit set).
    minus,
}

impl crate::describe::SwiftDescription for FloatingPointSign {
    fn ts_reflect(&self, m: &mut crate::describe::Mirror) {
        m.ts_enum::<Self>();
        m.case(&format!("{self:?}"));
    }
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        n.std("FloatingPointSign")
    }
}

macro_rules! float_impls {
    ($($t:ident => $pi:expr),*) => {$(
        impl SwiftFloatingPoint for $t {
            fn squareRoot(&self) -> $t { self.sqrt() }
            fn rounded(&self) -> $t { self.round() }
            fn isNaN(&self) -> bool { self.is_nan() }
            fn isInfinite(&self) -> bool { self.is_infinite() }
            fn isFinite(&self) -> bool { self.is_finite() }
            fn isZero(&self) -> bool { *self == 0.0 }
            fn magnitude(&self) -> $t { self.abs() }
            fn truncatingRemainder__dividingBy(&self, other: $t) -> $t { *self % other }
            fn pi() -> $t { $pi }
            fn infinity() -> $t { $t::INFINITY }
            fn nan() -> $t { $t::NAN }
            fn greatestFiniteMagnitude() -> $t { $t::MAX }
            fn leastNonzeroMagnitude() -> $t { <$t>::from_bits(1) }
            fn leastNormalMagnitude() -> $t { $t::MIN_POSITIVE }
            fn ulpOfOne() -> $t { $t::EPSILON }
            fn sign(&self) -> FloatingPointSign {
                if self.is_sign_negative() { FloatingPointSign::minus } else { FloatingPointSign::plus }
            }
            fn advanced__by(&self, n: $t) -> $t { *self + n }
            fn distance__to(&self, other: $t) -> $t { other - *self }
        }
    )*};
}
// Swift's `pi` is rounded toward zero: `Float.pi` is 3.1415925, one ulp below Rust's `f32::consts::PI`
// (`Double.pi` happens to be the correctly rounded value).
float_impls!(f64 => std::f64::consts::PI, f32 => 3.1415925_f32);

/// Absolute value for the free function [`abs`](crate::functions::abs).
pub trait SwiftAbs {
    /// The result type: `Self` for values, the referent for a borrowed value
    /// (a `borrowing Int` closure parameter of `sort(by:)`).
    type Output;
    /// `|self|` (traps on `Int.min`, like Swift).
    fn ts_abs(self) -> Self::Output;
}
impl<T: SwiftAbs + Copy> SwiftAbs for &T {
    type Output = T::Output;
    #[track_caller]
    fn ts_abs(self) -> T::Output { (*self).ts_abs() }
}
macro_rules! abs_impls {
    ($($t:ty),*) => {$(
        impl SwiftAbs for $t {
            type Output = $t;
            #[track_caller]
            fn ts_abs(self) -> $t { self.abs() }
        }
    )*};
}
abs_impls!(i8, i16, i32, i64, i128, isize, f32, f64);
macro_rules! abs_impls_unsigned {
    ($($t:ty),*) => {$(
        impl SwiftAbs for $t {
            type Output = $t;
            fn ts_abs(self) -> $t { self }
        }
    )*};
}
abs_impls_unsigned!(u8, u16, u32, u64, u128, usize);

// ───────────────────────────────────────────── rounding rules

/// Swift `FloatingPointRoundingRule`, for `rounded(_:)` and `round(_:)`.
/// The compiler resolves `.down` in such an argument to
/// `::rustyswift_rt::FloatingPointRoundingRule::down`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatingPointRoundingRule {
    /// Round to the closest allowed value; ties go to the one with greater magnitude (`rounded()`).
    toNearestOrAwayFromZero,
    /// Round to the closest allowed value; ties go to the even one (banker's rounding).
    toNearestOrEven,
    /// Round to the closest allowed value that is greater than or equal to the source (ceiling).
    up,
    /// Round to the closest allowed value that is less than or equal to the source (floor).
    down,
    /// Round to the closest allowed value whose magnitude is less than or equal to the source's (truncate).
    towardZero,
    /// Round to the closest allowed value whose magnitude is greater than or equal to the source's.
    awayFromZero,
}

impl crate::describe::SwiftDescription for FloatingPointRoundingRule {
    fn ts_reflect(&self, m: &mut crate::describe::Mirror) {
        m.ts_enum::<Self>();
        m.case(&format!("{self:?}"));
    }
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        n.std("FloatingPointRoundingRule")
    }
}

/// Swift `FloatingPoint` rounding with an explicit rule. `rounded(_:)` and
/// `round(_:)` have arity overloads in Swift, so the compiler renames the
/// 1-argument forms: `rounded`/1 → `ts_rounded_1`, `round`/1 → `ts_round_1`.
/// `round()` (mutating) is `ts_round`: the inherent `f64::round` returns a new
/// value and would silently leave the variable unchanged.
pub trait SwiftRounding: Sized {
    /// Swift `rounded(_:)`.
    fn ts_rounded_1(&self, rule: FloatingPointRoundingRule) -> Self;
    /// Swift `round()` (mutating; ties away from zero).
    fn ts_round(&mut self);
    /// Swift `round(_:)` (mutating).
    fn ts_round_1(&mut self, rule: FloatingPointRoundingRule);
}

macro_rules! rounding_impls {
    ($($t:ident),*) => {$(
        impl SwiftRounding for $t {
            fn ts_rounded_1(&self, rule: FloatingPointRoundingRule) -> $t {
                use FloatingPointRoundingRule::*;
                let x = *self;
                match rule {
                    toNearestOrAwayFromZero => x.round(),
                    toNearestOrEven => x.round_ties_even(),
                    up => x.ceil(),
                    down => x.floor(),
                    towardZero => x.trunc(),
                    awayFromZero => if x < 0.0 { x.floor() } else { x.ceil() },
                }
            }
            fn ts_round(&mut self) {
                *self = self.round();
            }
            fn ts_round_1(&mut self, rule: FloatingPointRoundingRule) {
                *self = self.ts_rounded_1(rule);
            }
        }
    )*};
}
rounding_impls!(f64, f32);

// ───────────────────────────────────────────── failable / radix initializers

/// A source for Swift `init(exactly:)`: any primitive number.
pub trait ExactSource: Copy {
    /// The value as an exact rational, if it is an integer: `None` for a
    /// non-integral, infinite or NaN float.
    fn ts_exact_int(self) -> Option<i128>;
    /// The value as `f64`, and whether that conversion was exact.
    fn ts_exact_f64(self) -> (f64, bool);
}
macro_rules! exact_source_int {
    ($($t:ty),*) => {$(
        impl ExactSource for $t {
            fn ts_exact_int(self) -> Option<i128> { i128::try_from(self).ok() }
            fn ts_exact_f64(self) -> (f64, bool) {
                let f = self as f64;
                // f64 → i128 is exact for every integral f64 below 2^127
                (f, f.is_finite() && (f as i128) == self as i128 && f.abs() < 1.7e38)
            }
        }
    )*};
}
exact_source_int!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, usize);
impl ExactSource for u128 {
    fn ts_exact_int(self) -> Option<i128> {
        i128::try_from(self).ok()
    }
    fn ts_exact_f64(self) -> (f64, bool) {
        let f = self as f64;
        (f, f < 3.4e38 && (f as u128) == self)
    }
}
macro_rules! exact_source_float {
    ($($t:ty),*) => {$(
        impl ExactSource for $t {
            fn ts_exact_int(self) -> Option<i128> {
                if !self.is_finite() || self.trunc() != self || self.abs() >= 1.7e38 {
                    return None;
                }
                Some(self as i128)
            }
            fn ts_exact_f64(self) -> (f64, bool) {
                let f = self as f64;
                (f, f.is_nan() || f as $t == self)
            }
        }
    )*};
}
exact_source_float!(f32, f64);

/// Swift's failable and radix initializers on integer types, called as
/// associated functions: `Int8(exactly: 300)` → `i8::init__exactly(300)`,
/// `Int("ff", radix: 16)` → `i64::init___radix(String::from("ff"), 16)`.
pub trait SwiftIntegerInit: Sized {
    /// Swift `init?(exactly:)`: `nil` unless the value is integral and fits.
    fn init__exactly<S: ExactSource>(source: S) -> Option<Self>;
    /// Swift `init?(_:radix:)`: `nil` unless the text is `[+-]?` and digits of `radix` (2...36).
    fn init___radix<P: crate::string::StrPiece>(text: P, radix: i64) -> Option<Self>;
    /// Swift `init(truncatingIfNeeded:)`: keeps the low bits (`as`).
    fn init__truncatingIfNeeded<S: TruncSource>(source: S) -> Self;
    /// Swift `init(clamping:)`: saturates at `min`/`max`.
    fn init__clamping<S: ExactSource>(source: S) -> Self;
}

/// A source for `init(truncatingIfNeeded:)`: any primitive integer.
pub trait TruncSource: Copy {
    /// The two's-complement bits, sign-extended to 128.
    fn ts_bits(self) -> i128;
}
macro_rules! trunc_source {
    ($($t:ty),*) => {$( impl TruncSource for $t { fn ts_bits(self) -> i128 { self as i128 } } )*};
}
trunc_source!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

#[track_caller]
fn check_radix(radix: i64) -> u32 {
    if !(2..=36).contains(&radix) {
        panic!("Fatal error: Radix must be between 2 and 36");
    }
    radix as u32
}

macro_rules! int_init_impls {
    ($($t:ty),*) => {$(
        impl SwiftIntegerInit for $t {
            fn init__exactly<S: ExactSource>(source: S) -> Option<$t> {
                source.ts_exact_int().and_then(|v| <$t>::try_from(v).ok())
            }
            #[track_caller]
            fn init___radix<P: crate::string::StrPiece>(text: P, radix: i64) -> Option<$t> {
                let radix = check_radix(radix);
                text.with_str(|s| crate::convert::parse_radix::<$t>(s, radix))
            }
            fn init__truncatingIfNeeded<S: TruncSource>(source: S) -> $t {
                source.ts_bits() as $t
            }
            fn init__clamping<S: ExactSource>(source: S) -> $t {
                match source.ts_exact_int() {
                    Some(v) => <$t>::try_from(v).unwrap_or(if v < 0 { <$t>::MIN } else { <$t>::MAX }),
                    None => <$t>::MAX, // only u128 values above i128::MAX get here
                }
            }
        }
    )*};
}
int_init_impls!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

/// Swift `Double(exactly:)` / `Float(exactly:)`.
pub trait SwiftFloatInit: Sized {
    /// Swift `init?(exactly:)`: `nil` unless the value is representable exactly.
    fn init__exactly<S: ExactSource>(source: S) -> Option<Self>;
}
impl SwiftFloatInit for f64 {
    fn init__exactly<S: ExactSource>(source: S) -> Option<f64> {
        match source.ts_exact_f64() {
            (f, true) if !f.is_nan() => Some(f),
            _ => None,
        }
    }
}
impl SwiftFloatInit for f32 {
    fn init__exactly<S: ExactSource>(source: S) -> Option<f32> {
        match source.ts_exact_f64() {
            (f, true) if !f.is_nan() && (f as f32) as f64 == f => Some(f as f32),
            _ => None,
        }
    }
}

/// An integer that `String(_:radix:uppercase:)` can format.
pub trait RadixInt: Copy {
    /// `(negative, magnitude)`.
    fn ts_sign_magnitude(self) -> (bool, u128);
}
macro_rules! radix_int {
    ($($t:ty),*) => {$(
        impl RadixInt for $t {
            #[allow(unused_comparisons)]
            fn ts_sign_magnitude(self) -> (bool, u128) {
                (self < 0, (self as i128).unsigned_abs())
            }
        }
    )*};
}
radix_int!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, usize);
impl RadixInt for u128 {
    fn ts_sign_magnitude(self) -> (bool, u128) {
        (false, self)
    }
}

/// Swift `String(_:radix:)` / `String(_:radix:uppercase:)`, as associated
/// functions on `String`: `String(255, radix: 16)` → `String::init___radix(255, 16)`.
pub trait SwiftStringRadix {
    /// Swift `String(_:radix:)` (lowercase digits).
    fn init___radix<T: RadixInt>(value: T, radix: i64) -> String;
    /// Swift `String(_:radix:uppercase:)`.
    fn init___radix_uppercase<T: RadixInt>(value: T, radix: i64, uppercase: bool) -> String;
}
impl SwiftStringRadix for String {
    #[track_caller]
    fn init___radix<T: RadixInt>(value: T, radix: i64) -> String {
        String::init___radix_uppercase(value, radix, false)
    }
    #[track_caller]
    fn init___radix_uppercase<T: RadixInt>(value: T, radix: i64, uppercase: bool) -> String {
        let radix = check_radix(radix) as u128;
        let (neg, mut m) = value.ts_sign_magnitude();
        let mut digits = Vec::new();
        loop {
            let d = (m % radix) as u32;
            let c = std::char::from_digit(d, 36).unwrap();
            digits.push(if uppercase { c.to_ascii_uppercase() } else { c });
            m /= radix;
            if m == 0 {
                break;
            }
        }
        if neg {
            digits.push('-');
        }
        digits.iter().rev().collect()
    }
}

// ───────────────────────────────────────────── overflow operators

/// Swift's `&+`, `&-`, `&*` (wrapping) and `&<<`, `&>>` (masking shifts), as
/// free functions: `a &+ b` → `::rustyswift_rt::ts_wrapping_add(a, b)`,
/// `a &+= b` → `::rustyswift_rt::ts_wrapping_add_assign(&mut a, b)`.
pub trait SwiftWrapping: Copy {
    /// `self &+ rhs`.
    fn ts_wrapping_add(self, rhs: Self) -> Self;
    /// `self &- rhs`.
    fn ts_wrapping_sub(self, rhs: Self) -> Self;
    /// `self &* rhs`.
    fn ts_wrapping_mul(self, rhs: Self) -> Self;
    /// `self &<< rhs` (the shift amount is masked to the bit width).
    fn ts_masking_shl(self, rhs: Self) -> Self;
    /// `self &>> rhs` (the shift amount is masked to the bit width).
    fn ts_masking_shr(self, rhs: Self) -> Self;
    /// Swift `addingReportingOverflow(_:)`: `(partialValue, overflow)`.
    fn addingReportingOverflow(&self, rhs: Self) -> (Self, bool);
    /// Swift `subtractingReportingOverflow(_:)`.
    fn subtractingReportingOverflow(&self, rhs: Self) -> (Self, bool);
    /// Swift `multipliedReportingOverflow(by:)`.
    fn multipliedReportingOverflow__by(&self, rhs: Self) -> (Self, bool);
    /// Swift `dividedReportingOverflow(by:)` (dividing by zero reports overflow with `self`).
    fn dividedReportingOverflow__by(&self, rhs: Self) -> (Self, bool);
    /// Swift `remainderReportingOverflow(dividingBy:)`.
    fn remainderReportingOverflow__dividingBy(&self, rhs: Self) -> (Self, bool);
}
macro_rules! wrapping_impls {
    ($($t:ty),*) => {$(
        impl SwiftWrapping for $t {
            fn ts_wrapping_add(self, rhs: $t) -> $t { self.wrapping_add(rhs) }
            fn ts_wrapping_sub(self, rhs: $t) -> $t { self.wrapping_sub(rhs) }
            fn ts_wrapping_mul(self, rhs: $t) -> $t { self.wrapping_mul(rhs) }
            fn ts_masking_shl(self, rhs: $t) -> $t { self.wrapping_shl(rhs as u32) }
            fn ts_masking_shr(self, rhs: $t) -> $t { self.wrapping_shr(rhs as u32) }
            fn addingReportingOverflow(&self, rhs: $t) -> ($t, bool) { self.overflowing_add(rhs) }
            fn subtractingReportingOverflow(&self, rhs: $t) -> ($t, bool) { self.overflowing_sub(rhs) }
            fn multipliedReportingOverflow__by(&self, rhs: $t) -> ($t, bool) { self.overflowing_mul(rhs) }
            fn dividedReportingOverflow__by(&self, rhs: $t) -> ($t, bool) {
                if rhs == 0 { (*self, true) } else { self.overflowing_div(rhs) }
            }
            fn remainderReportingOverflow__dividingBy(&self, rhs: $t) -> ($t, bool) {
                if rhs == 0 { (*self, true) } else { self.overflowing_rem(rhs) }
            }
        }
    )*};
}
wrapping_impls!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

/// `a &+ b`.
#[inline]
pub fn ts_wrapping_add<T: SwiftWrapping>(a: T, b: T) -> T {
    a.ts_wrapping_add(b)
}
/// `a &- b`.
#[inline]
pub fn ts_wrapping_sub<T: SwiftWrapping>(a: T, b: T) -> T {
    a.ts_wrapping_sub(b)
}
/// `a &* b`.
#[inline]
pub fn ts_wrapping_mul<T: SwiftWrapping>(a: T, b: T) -> T {
    a.ts_wrapping_mul(b)
}
/// `a &<< b`.
#[inline]
pub fn ts_masking_shl<T: SwiftWrapping>(a: T, b: T) -> T {
    a.ts_masking_shl(b)
}
/// `a &>> b`.
#[inline]
pub fn ts_masking_shr<T: SwiftWrapping>(a: T, b: T) -> T {
    a.ts_masking_shr(b)
}
/// `a &+= b`.
#[inline]
pub fn ts_wrapping_add_assign<T: SwiftWrapping>(a: &mut T, b: T) {
    *a = a.ts_wrapping_add(b)
}
/// `a &-= b`.
#[inline]
pub fn ts_wrapping_sub_assign<T: SwiftWrapping>(a: &mut T, b: T) {
    *a = a.ts_wrapping_sub(b)
}
/// `a &*= b`.
#[inline]
pub fn ts_wrapping_mul_assign<T: SwiftWrapping>(a: &mut T, b: T) {
    *a = a.ts_wrapping_mul(b)
}
