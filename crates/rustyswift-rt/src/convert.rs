//! Swift numeric conversions `UInt8(x)`, `Int(d)`, `Double(i)`: value-preserving or trapping,
//! never silently wrapping or saturating like Rust's `as`.
//!
//! The same hook parses text: `Int("42")` and `Double("2.5")` are Swift's failable
//! initializers, so with a `String`/`&str`/`Character` source the result is an
//! `Option` (`Output = Option<T>`).

/// `Target(source)` — implemented for every pair of primitive numeric types
/// (`Output = Self`, trapping when the value does not fit), and for text
/// sources (`Output = Option<Self>`, `nil` when the text is not a number).
pub trait ConvertFrom<S>: Sized {
    /// `Self` for numbers, `Option<Self>` for text.
    type Output;
    fn ts_convert_from(s: S) -> Self::Output;
}

/// What `UInt8(x)` lowers to: `::rustyswift_rt::ts_convert::<u8, _>(x)`.
/// `Int("42")` → `::rustyswift_rt::ts_convert::<i64, _>(String::from("42"))` is `Some(42)`.
#[track_caller]
#[inline]
pub fn ts_convert<T: ConvertFrom<S>, S>(s: S) -> T::Output {
    T::ts_convert_from(s)
}

macro_rules! int_to_int {
    ($($s:ty),*) => { $( int_to_int!(@from $s => i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize); )* };
    (@from $s:ty => $($t:ty),*) => { $(
        impl ConvertFrom<$s> for $t {
            type Output = $t;
            #[track_caller]
            #[inline]
            fn ts_convert_from(s: $s) -> $t {
                match <$t as ::core::convert::TryFrom<$s>>::try_from(s) {
                    Ok(v) => v,
                    Err(_) => panic!("Fatal error: Not enough bits to represent the passed value"),
                }
            }
        }
    )* };
}
int_to_int!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

macro_rules! float_to_int {
    ($($f:ty),*) => { $( float_to_int!(@from $f => i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize); )* };
    (@from $f:ty => $($t:ty),*) => { $(
        impl ConvertFrom<$f> for $t {
            type Output = $t;
            #[track_caller]
            #[inline]
            fn ts_convert_from(s: $f) -> $t {
                if !s.is_finite() {
                    panic!("Fatal error: {} value cannot be converted to {} because it is either infinite or NaN", stringify!($f), stringify!($t));
                }
                let t = s.trunc();
                // both bounds are powers of two (or 0), so exact in any float type:
                // MIN, and MAX + 1 = (MAX / 2 + 1) * 2
                let hi = ((<$t>::MAX / 2 + 1) as $f) * 2.0;
                if t < (<$t>::MIN as $f) || t >= hi {
                    panic!("Fatal error: {} value cannot be converted to {} because the result would be greater than {}.max or less than {}.min", stringify!($f), stringify!($t), stringify!($t), stringify!($t));
                }
                t as $t
            }
        }
    )* };
}
float_to_int!(f32, f64);

macro_rules! lossy_to_float {
    ($($s:ty),*) => { $( lossy_to_float!(@from $s => f32, f64); )* };
    (@from $s:ty => $($t:ty),*) => { $(
        impl ConvertFrom<$s> for $t {
            type Output = $t;
            #[inline]
            fn ts_convert_from(s: $s) -> $t { s as $t } // Swift rounds to nearest here too
        }
    )* };
}
lossy_to_float!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

/// A borrowed source converts like the value (`Int(x)` may lower to
/// `ts_convert::<i64, _>(&x)` so that a `String` argument is not moved).
macro_rules! by_ref {
    ($($s:ty),*) => { $( by_ref!(@from $s => i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64); )* };
    (@from $s:ty => $($t:ty),*) => { $(
        impl ConvertFrom<&$s> for $t {
            type Output = <$t as ConvertFrom<$s>>::Output;
            #[track_caller]
            #[inline]
            fn ts_convert_from(s: &$s) -> Self::Output {
                <$t as ConvertFrom<$s>>::ts_convert_from(*s)
            }
        }
    )* };
}
by_ref!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

/// Swift `Int(_ text:)`: optional sign, then decimal digits only; `nil` on overflow.
pub(crate) fn parse_int<T: std::str::FromStr>(s: &str) -> Option<T> {
    parse_radix_digits(s, 10).and_then(|_| s.parse().ok())
}

/// Validates Swift's integer syntax (`[+-]?[0-9a-zA-Z]+` in `radix`), returning `()`.
fn parse_radix_digits(s: &str, radix: u32) -> Option<()> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    (!digits.is_empty() && digits.chars().all(|c| c.is_digit(radix))).then_some(())
}

/// Swift `Int(_:radix:)` digits → value, for every integer type.
pub(crate) fn parse_radix<T: TryFrom<i128>>(s: &str, radix: u32) -> Option<T> {
    parse_radix_digits(s, radix)?;
    let v = i128::from_str_radix(s, radix).ok()?;
    T::try_from(v).ok()
}

/// Swift `Double(_ text:)`: decimal or hexadecimal floating-point text,
/// `inf`/`infinity`/`nan` (any case, optional sign). No surrounding spaces.
pub(crate) fn parse_float(s: &str) -> Option<f64> {
    let (neg, body) = match s.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if body.is_empty() || body.starts_with(['+', '-']) {
        return None;
    }
    let v = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        parse_hex_float(hex)?
    } else {
        let lower = body.to_ascii_lowercase();
        if lower.contains(|c: char| c.is_ascii_alphabetic() && c != 'e')
            && !matches!(lower.as_str(), "inf" | "infinity" | "nan")
        {
            return None;
        }
        body.parse::<f64>().ok()?
    };
    Some(if neg { -v } else { v })
}

fn parse_hex_float(s: &str) -> Option<f64> {
    let (mant, exp) = match s.split_once(['p', 'P']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (s, 0),
    };
    let (int, frac) = mant.split_once('.').unwrap_or((mant, ""));
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    let mut v = 0f64;
    for c in int.chars() {
        v = v * 16.0 + c.to_digit(16)? as f64;
    }
    let mut scale = 1.0 / 16.0;
    for c in frac.chars() {
        v += c.to_digit(16)? as f64 * scale;
        scale /= 16.0;
    }
    Some(v * 2f64.powi(exp))
}

macro_rules! text_to_num {
    ($($t:ty => $parse:ident),*) => { $(
        impl ConvertFrom<String> for $t {
            type Output = Option<$t>;
            fn ts_convert_from(s: String) -> Option<$t> { $parse(&s) }
        }
        impl ConvertFrom<&String> for $t {
            type Output = Option<$t>;
            fn ts_convert_from(s: &String) -> Option<$t> { $parse(s) }
        }
        impl ConvertFrom<&str> for $t {
            type Output = Option<$t>;
            fn ts_convert_from(s: &str) -> Option<$t> { $parse(s) }
        }
        impl ConvertFrom<crate::character::Character> for $t {
            type Output = Option<$t>;
            fn ts_convert_from(s: crate::character::Character) -> Option<$t> { $parse(s.as_str()) }
        }
        impl ConvertFrom<&crate::character::Character> for $t {
            type Output = Option<$t>;
            fn ts_convert_from(s: &crate::character::Character) -> Option<$t> { $parse(s.as_str()) }
        }
        impl ConvertFrom<&&str> for $t {
            type Output = Option<$t>;
            fn ts_convert_from(s: &&str) -> Option<$t> { $parse(s) }
        }
    )* };
}
fn parse_f64(s: &str) -> Option<f64> {
    parse_float(s)
}
fn parse_f32(s: &str) -> Option<f32> {
    parse_float(s).map(|v| v as f32)
}
text_to_num!(
    i8 => parse_int, i16 => parse_int, i32 => parse_int, i64 => parse_int, i128 => parse_int, isize => parse_int,
    u8 => parse_int, u16 => parse_int, u32 => parse_int, u64 => parse_int, u128 => parse_int, usize => parse_int,
    f64 => parse_f64, f32 => parse_f32
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_range() {
        assert_eq!(ts_convert::<u8, i64>(200), 200u8);
        assert_eq!(ts_convert::<i64, f64>(-3.9), -3);
        assert_eq!(ts_convert::<f64, i64>(3), 3.0);
        assert_eq!(ts_convert::<i64, f64>(-9.223372036854775808e18), i64::MIN);
    }
    #[test]
    #[should_panic(expected = "Not enough bits")]
    fn narrowing_traps() {
        let _ = ts_convert::<u8, i64>(300);
    }
    #[test]
    #[should_panic(expected = "Not enough bits")]
    fn negative_to_unsigned_traps() {
        let _ = ts_convert::<u64, i64>(-1);
    }
    #[test]
    #[should_panic(expected = "greater than")]
    fn float_overflow_traps() {
        let _ = ts_convert::<i64, f64>(1e20);
    }
    #[test]
    #[should_panic(expected = "greater than")]
    fn float_max_edge_traps() {
        let _ = ts_convert::<i64, f64>(9.223372036854775808e18);
    }
    #[test]
    #[should_panic(expected = "NaN")]
    fn nan_traps() {
        let _ = ts_convert::<i64, f64>(f64::NAN);
    }
}

/// Swift `Bool(_:)` from text: `true` for exactly `"true"`, `false` for `"false"`, else `nil`.
pub fn ts_bool_init<P: crate::string::StrPiece>(text: P) -> Option<bool> {
    text.with_str(|s| match s {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    })
}
