//! Swift `description` and the `print`/interpolation formatting hook.
//!
//! The compiler lowers `print(x)` and `"\(x)"` to
//! `(&::tswift_rt::Describe(&x)).ts_describe()`. Autoref specialization picks,
//! in priority order:
//! 1. [`SwiftDescription`] (std types such as `Int`, `Double`, `String`,
//!    `[T]`, `T?` and `[K: V]`, formatted like Swift: `1.0`,
//!    `["a", "b"]`, `Optional(3)`, `nil`, `[1: "x"]`),
//! 2. `Display` (user types conforming to `CustomStringConvertible`),
//! 3. `Debug` (anything with `@derive(Debug)`).
//!
//! In a generic context only the bounds in scope count, so `T: Display` uses Display.

use std::collections::HashMap;
use std::fmt::{Debug, Display};

/// Swift `CustomStringConvertible.description` / `CustomDebugStringConvertible.debugDescription`
/// for std types.
pub trait SwiftDescription {
    /// Swift `description` (what `print` shows).
    fn description(&self) -> String;
    /// Swift `debugDescription` (how an element is shown inside a collection: strings are quoted).
    fn debugDescription(&self) -> String {
        self.description()
    }
}

macro_rules! display_descr {
    ($($t:ty),*) => {$(
        impl SwiftDescription for $t {
            fn description(&self) -> String { self.to_string() }
        }
    )*};
}
display_descr!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, bool);

/// Formats a float the way Swift does: `1.0`, `0.1`, `1e+16`, `1e-07`, `nan`, `inf`.
fn swift_float(debug: String) -> String {
    match debug.as_str() {
        "NaN" => return "nan".into(),
        "inf" | "-inf" => return debug,
        _ => {}
    }
    match debug.split_once('e') {
        None => debug,
        Some((mantissa, exp)) => {
            let (sign, digits) = match exp.strip_prefix('-') {
                Some(d) => ('-', d),
                None => ('+', exp),
            };
            format!("{mantissa}e{sign}{digits:0>2}")
        }
    }
}

impl SwiftDescription for f64 {
    fn description(&self) -> String {
        swift_float(format!("{self:?}"))
    }
}
impl SwiftDescription for f32 {
    fn description(&self) -> String {
        swift_float(format!("{self:?}"))
    }
}
impl SwiftDescription for char {
    fn description(&self) -> String {
        self.to_string()
    }
    fn debugDescription(&self) -> String {
        format!("\"{}\"", self.escape_debug())
    }
}
impl SwiftDescription for crate::character::Character {
    fn description(&self) -> String {
        self.as_str().to_string()
    }
    fn debugDescription(&self) -> String {
        crate::character::Character::debugDescription(self)
    }
}
impl SwiftDescription for str {
    fn description(&self) -> String {
        self.to_string()
    }
    fn debugDescription(&self) -> String {
        format!("\"{}\"", self.escape_debug())
    }
}
impl SwiftDescription for String {
    fn description(&self) -> String {
        self.clone()
    }
    fn debugDescription(&self) -> String {
        self.as_str().debugDescription()
    }
}
impl SwiftDescription for () {
    fn description(&self) -> String {
        "()".into()
    }
}
impl<T: SwiftDescription> SwiftDescription for [T] {
    fn description(&self) -> String {
        let items: Vec<String> = self.iter().map(|e| e.debugDescription()).collect();
        format!("[{}]", items.join(", "))
    }
}
impl<T: SwiftDescription> SwiftDescription for Vec<T> {
    fn description(&self) -> String {
        self.as_slice().description()
    }
}
impl<T: SwiftDescription, const N: usize> SwiftDescription for [T; N] {
    fn description(&self) -> String {
        self.as_slice().description()
    }
}
impl<T: SwiftDescription> SwiftDescription for Option<T> {
    fn description(&self) -> String {
        match self {
            Some(x) => format!("Optional({})", x.debugDescription()),
            None => "nil".into(),
        }
    }
}
impl<K: SwiftDescription, V: SwiftDescription> SwiftDescription for HashMap<K, V> {
    fn description(&self) -> String {
        if self.is_empty() {
            return "[:]".into();
        }
        let items: Vec<String> = self
            .iter()
            .map(|(k, v)| format!("{}: {}", k.debugDescription(), v.debugDescription()))
            .collect();
        format!("[{}]", items.join(", "))
    }
}
macro_rules! tuple_descr {
    ($(($($n:tt $T:ident),+))*) => {$(
        impl<$($T: SwiftDescription),+> SwiftDescription for ($($T,)+) {
            fn description(&self) -> String {
                let items: Vec<String> = vec![$(self.$n.debugDescription()),+];
                format!("({})", items.join(", "))
            }
        }
    )*};
}
tuple_descr!((0 A, 1 B) (0 A, 1 B, 2 C) (0 A, 1 B, 2 C, 3 D));
impl<T: SwiftDescription + ?Sized> SwiftDescription for &T {
    fn description(&self) -> String {
        (**self).description()
    }
    fn debugDescription(&self) -> String {
        (**self).debugDescription()
    }
}
impl<T: SwiftDescription + ?Sized> SwiftDescription for Box<T> {
    fn description(&self) -> String {
        (**self).description()
    }
    fn debugDescription(&self) -> String {
        (**self).debugDescription()
    }
}

/// Wrapper for the `print`/interpolation hook:
/// `(&::tswift_rt::Describe(&x)).ts_describe()`.
pub struct Describe<'a, T: ?Sized>(pub &'a T);

impl<T: ?Sized> Clone for Describe<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for Describe<'_, T> {}

/// Priority 1: [`SwiftDescription`]. The receiver `&Describe<T>` matches at the
/// first, by-value probe step.
pub trait DescribeSwift {
    /// The Swift rendering of the wrapped value.
    fn ts_describe(&self) -> String;
}
impl<T: SwiftDescription + ?Sized> DescribeSwift for Describe<'_, T> {
    fn ts_describe(&self) -> String {
        self.0.description()
    }
}

/// Priority 2: `Display`. The receiver `&&Describe<T>` matches at the autoref step.
pub trait DescribeDisplay {
    /// The `Display` rendering of the wrapped value.
    fn ts_describe(&self) -> String;
}
impl<T: Display + ?Sized> DescribeDisplay for &Describe<'_, T> {
    fn ts_describe(&self) -> String {
        self.0.to_string()
    }
}

/// Priority 3: `Debug`. The receiver `Describe<T>` (by value, it is `Copy`)
/// matches only after one autoderef.
pub trait DescribeDebug {
    /// The `Debug` rendering of the wrapped value.
    fn ts_describe(self) -> String;
}
impl<T: Debug + ?Sized> DescribeDebug for Describe<'_, T> {
    fn ts_describe(self) -> String {
        format!("{:?}", self.0)
    }
}
