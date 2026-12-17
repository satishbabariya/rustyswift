//! Numeric API (#23) and overflow operators (#50), called as lowered code does.

#![allow(clippy::just_underscores_and_digits, clippy::redundant_closure, clippy::unnecessary_literal_unwrap, non_snake_case, clippy::bool_assert_comparison)]

use rustyswift_rt::prelude::*;

#[test]
fn int_from_string() {
    // Int("42") → ts_convert::<i64, _>(String::from("42"))
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from("42")), Some(42));
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from("4x")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from("-45")), Some(-45));
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from("+7")), Some(7));
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from("")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from(" 1")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from("1_000")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(String::from("99999999999999999999")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<u8, _>(String::from("255")), Some(255u8));
    assert_eq!(::rustyswift_rt::ts_convert::<u8, _>(String::from("256")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<u8, _>(String::from("-1")), None);
    let s = String::from("12");
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(&s), Some(12));
    assert_eq!(::rustyswift_rt::ts_convert::<i32, _>("3"), Some(3i32));
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(::rustyswift_rt::Character::from_char('7')), Some(7));
    // guard let n = Int(text), n >= 0 else { … }
    let text = String::from("17");
    let Some(n) = ::rustyswift_rt::ts_convert::<i64, _>(text) else { panic!() };
    assert!(n >= 0);
    // a borrowed source (`Int(x)` lowered as `ts_convert::<i64, _>(&x)`) does not move `x`
    let owned = String::from("5");
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(&owned), Some(5));
    assert_eq!(owned, "5");
    let k: i64 = 300;
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(&k), 300.0);
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(&2.9f64), 2);
    // numbers still convert to a plain value (and trap when they do not fit)
    assert_eq!(::rustyswift_rt::ts_convert::<i64, _>(7.9f64), 7);
    let d = ::rustyswift_rt::ts_convert::<f64, _>(3);
    assert!(d == 3.0);
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(1i64) / 8.0, 0.125);
}

#[test]
fn double_from_string() {
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("2.5")), Some(2.5));
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("-1e3")), Some(-1000.0));
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from(".5")), Some(0.5));
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("5.")), Some(5.0));
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("0x1p3")), Some(8.0));
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("0x1.8")), Some(1.5));
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("inf")), Some(f64::INFINITY));
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("-Infinity")), Some(f64::NEG_INFINITY));
    assert!(::rustyswift_rt::ts_convert::<f64, _>(String::from("nan")).unwrap().is_nan());
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("abc")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("1.2.3")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<f64, _>(String::from("--1")), None);
    assert_eq!(::rustyswift_rt::ts_convert::<f32, _>(String::from("0.5")), Some(0.5f32));
}

#[test]
fn radix() {
    assert_eq!(i64::init___radix(String::from("ff"), 16), Some(255));
    assert_eq!(i64::init___radix(String::from("FF"), 16), Some(255));
    assert_eq!(i64::init___radix(String::from("-101"), 2), Some(-5));
    assert_eq!(i64::init___radix(String::from("12"), 2), None);
    assert_eq!(i64::init___radix(String::from("z"), 36), Some(35));
    assert_eq!(u8::init___radix("100", 16), None);
    assert_eq!(String::init___radix(255, 16), "ff");
    assert_eq!(String::init___radix(255, 2), "11111111");
    assert_eq!(String::init___radix(-255i64, 16), "-ff");
    assert_eq!(String::init___radix(0, 7), "0");
    assert_eq!(String::init___radix_uppercase(48879, 16, true), "BEEF");
    assert_eq!(String::init___radix(i64::MIN, 10), "-9223372036854775808");
    assert_eq!(String::init___radix(u64::MAX, 16), "ffffffffffffffff");
}

#[test]
#[should_panic(expected = "Radix must be between 2 and 36")]
fn radix_traps() {
    let _ = String::init___radix(1, 37);
}

#[test]
fn exactly_and_friends() {
    assert_eq!(i8::init__exactly(300), None);
    assert_eq!(i8::init__exactly(100), Some(100i8));
    assert_eq!(i64::init__exactly(2.0f64), Some(2));
    assert_eq!(i64::init__exactly(2.5f64), None);
    assert_eq!(i64::init__exactly(f64::NAN), None);
    assert_eq!(i64::init__exactly(9.3e18f64), None);
    assert_eq!(u32::init__exactly(-1i64), None);
    assert_eq!(f64::init__exactly(3i64), Some(3.0));
    assert_eq!(f64::init__exactly(i64::MAX), None);
    assert_eq!(f64::init__exactly((1i64 << 53) + 1), None);
    assert_eq!(f32::init__exactly(0.1f64), None);
    assert_eq!(f32::init__exactly(0.5f64), Some(0.5f32));
    assert_eq!(u8::init__truncatingIfNeeded(300i64), 44u8);
    assert_eq!(i8::init__truncatingIfNeeded(255u8), -1i8);
    assert_eq!(u8::init__clamping(300i64), 255u8);
    assert_eq!(i8::init__clamping(-300i64), -128i8);
    assert_eq!(u8::init__clamping(-5i64), 0u8);
}

#[test]
fn rounding_rules() {
    use rustyswift_rt::FloatingPointRoundingRule;
    assert_eq!((2.5f64).rounded(), 3.0);
    assert_eq!((-2.5f64).rounded(), -3.0);
    assert_eq!((3.7f64).ts_rounded_1(FloatingPointRoundingRule::down), 3.0);
    assert_eq!((-3.2f64).ts_rounded_1(FloatingPointRoundingRule::up), -3.0);
    assert_eq!((2.5f64).ts_rounded_1(FloatingPointRoundingRule::toNearestOrEven), 2.0);
    assert_eq!((3.5f64).ts_rounded_1(FloatingPointRoundingRule::toNearestOrEven), 4.0);
    assert_eq!((2.5f64).ts_rounded_1(FloatingPointRoundingRule::toNearestOrAwayFromZero), 3.0);
    assert_eq!((-3.7f64).ts_rounded_1(FloatingPointRoundingRule::towardZero), -3.0);
    assert_eq!((-3.2f64).ts_rounded_1(FloatingPointRoundingRule::awayFromZero), -4.0);
    assert_eq!((3.2f64).ts_rounded_1(FloatingPointRoundingRule::awayFromZero), 4.0);
    assert_eq!((1.5f32).ts_rounded_1(FloatingPointRoundingRule::down), 1.0f32);
    let mut x = 2.5f64;
    x.ts_round();
    assert_eq!(x, 3.0);
    let mut y = 2.7f64;
    y.ts_round_1(FloatingPointRoundingRule::towardZero);
    assert_eq!(y, 2.0);
}

#[test]
fn free_functions() {
    assert_eq!(abs(-3i64), 3);
    assert_eq!(abs(-2.5f64), 2.5);
    assert_eq!(abs(3u8), 3u8);
    assert_eq!(min(3i64, 1), 1);
    assert_eq!(max(3i64, 1), 3);
    assert_eq!(ts_min_3(3i64, 1, 2), 1);
    assert_eq!(ts_max_3(3i64, 9, 2), 9);
    assert_eq!(ts_min_4(3.5f64, 1.5, 2.0, 0.5), 0.5);
    assert_eq!(ts_max_4(String::from("b"), String::from("a"), String::from("d"), String::from("c")), "d");
    assert_eq!(pow(2.0, 10.0), 1024.0);
    assert_eq!((-7i64).signum(), -1);
    assert!(12i64.isMultiple__of(4));
    assert!(!12i64.isMultiple__of(5));
    assert!(0i64.isMultiple__of(0));
    assert_eq!(7i64.quotientAndRemainder__dividingBy(2).quotient(), 3);
    assert_eq!(7i64.quotientAndRemainder__dividingBy(2).remainder(), 1);
}

#[test]
fn overflow_operators() {
    let u: u8 = 255;
    assert_eq!(::rustyswift_rt::ts_wrapping_add(u, 1), 0);
    assert_eq!(::rustyswift_rt::ts_wrapping_mul(u, 2), 254);
    assert_eq!(::rustyswift_rt::ts_wrapping_sub(0u8, 1), 255);
    assert!(::rustyswift_rt::ts_wrapping_add(i64::MAX, 1) == i64::MIN);
    assert_eq!(::rustyswift_rt::ts_wrapping_sub(i64::MIN, 1), i64::MAX);
    let mut z = 0u8;
    ::rustyswift_rt::ts_wrapping_sub_assign(&mut z, 1);
    assert_eq!(z, 255);
    ::rustyswift_rt::ts_wrapping_add_assign(&mut z, 2);
    assert_eq!(z, 1);
    ::rustyswift_rt::ts_wrapping_mul_assign(&mut z, 200);
    assert_eq!(z, 200);
    assert_eq!(::rustyswift_rt::ts_masking_shl(1u8, 9), 2);
    assert_eq!(::rustyswift_rt::ts_masking_shr(-8i64, 65), -4);
    assert!(i64::MAX.addingReportingOverflow(1).overflow());
    assert_eq!(i64::MAX.addingReportingOverflow(1).partialValue(), i64::MIN);
    assert!(!5i64.addingReportingOverflow(1).overflow());
    assert_eq!(250u8.multipliedReportingOverflow__by(2), (244, true));
    assert_eq!(0u8.subtractingReportingOverflow(1), (255, true));
    assert_eq!(i64::MIN.dividedReportingOverflow__by(-1), (i64::MIN, true));
    assert_eq!(5i64.dividedReportingOverflow__by(0), (5, true));
    assert_eq!(7i64.remainderReportingOverflow__dividingBy(3), (1, false));
}
