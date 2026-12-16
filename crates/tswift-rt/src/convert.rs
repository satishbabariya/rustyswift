//! Swift numeric conversions `UInt8(x)`, `Int(d)`, `Double(i)`: value-preserving or trapping,
//! never silently wrapping or saturating like Rust's `as`.

/// `Target(source)` — implemented for every pair of primitive numeric types.
pub trait ConvertFrom<S>: Sized {
    fn ts_convert_from(s: S) -> Self;
}

/// What `UInt8(x)` lowers to: `::tswift_rt::ts_convert::<u8, _>(x)`.
#[track_caller]
#[inline]
pub fn ts_convert<T: ConvertFrom<S>, S>(s: S) -> T {
    T::ts_convert_from(s)
}

macro_rules! int_to_int {
    ($($s:ty),*) => { $( int_to_int!(@from $s => i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize); )* };
    (@from $s:ty => $($t:ty),*) => { $(
        impl ConvertFrom<$s> for $t {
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
            #[inline]
            fn ts_convert_from(s: $s) -> $t { s as $t } // Swift rounds to nearest here too
        }
    )* };
}
lossy_to_float!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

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
