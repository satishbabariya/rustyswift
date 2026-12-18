//! Swift global functions. The compiler emits these as plain paths
//! (`abs(x)`, `min(a, b)`, `zip(a, b)`), resolved through the prelude glob.
//! Arity overloads (Swift's default arguments) get `ts_<name>_<arity>` names.

use std::fmt::Display;
use std::io::BufRead;
use std::ops::Add;

use crate::numeric::SwiftAbs;

/// Swift `abs(_:)`.
#[track_caller]
pub fn abs<T: SwiftAbs>(x: T) -> T::Output {
    x.ts_abs()
}

/// Swift `min(_:_:)` (`PartialOrd`, so it works for `Double`). Returns `a` when the values are equal.
pub fn min<T: PartialOrd>(a: T, b: T) -> T {
    if b < a { b } else { a }
}

/// Swift `max(_:_:)`. Returns `b` when the values are equal, like Swift.
pub fn max<T: PartialOrd>(a: T, b: T) -> T {
    if b >= a { b } else { a }
}

/// Swift `min(_:_:_:_:)` with three arguments (variadic: arity overload,
/// the compiler renames 3-argument `min` to `ts_min_3`). The first minimal value.
pub fn ts_min_3<T: PartialOrd>(a: T, b: T, c: T) -> T {
    min(min(a, b), c)
}

/// Swift `min` with four arguments (`ts_min_4`).
pub fn ts_min_4<T: PartialOrd>(a: T, b: T, c: T, d: T) -> T {
    min(min(min(a, b), c), d)
}

/// Swift `max(_:_:_:_:)` with three arguments (`ts_max_3`). The last maximal value.
pub fn ts_max_3<T: PartialOrd>(a: T, b: T, c: T) -> T {
    max(max(a, b), c)
}

/// Swift `max` with four arguments (`ts_max_4`).
pub fn ts_max_4<T: PartialOrd>(a: T, b: T, c: T, d: T) -> T {
    max(max(max(a, b), c), d)
}

/// Swift `readLine()`: one line from stdin without its line terminator, or `nil` at EOF.
pub fn readLine() -> Option<String> {
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            if line.ends_with('\n') {
                line.pop();
                if line.ends_with('\r') {
                    line.pop();
                }
            }
            Some(line)
        }
    }
}

/// Swift `fatalError(_:)`.
#[track_caller]
pub fn fatalError<M: Display>(message: M) -> ! {
    panic!("Fatal error: {message}")
}

/// Swift `fatalError()` (0-argument arity overload).
#[track_caller]
pub fn ts_fatalError_0() -> ! {
    panic!("Fatal error")
}

/// Swift `precondition(_:_:)`: checked in all builds.
#[track_caller]
pub fn precondition<M: Display>(condition: bool, message: M) {
    if !condition {
        panic!("Precondition failed: {message}")
    }
}

/// Swift `precondition(_:)` (1-argument arity overload).
#[track_caller]
pub fn ts_precondition_1(condition: bool) {
    if !condition {
        panic!("Precondition failed")
    }
}

/// Swift `assert(_:_:)`: checked only with debug assertions. The condition is
/// evaluated eagerly, unlike Swift's autoclosure.
#[track_caller]
pub fn assert<M: Display>(condition: bool, message: M) {
    if cfg!(debug_assertions) && !condition {
        panic!("Assertion failed: {message}")
    }
}

/// Swift `assert(_:)` (1-argument arity overload).
#[track_caller]
pub fn ts_assert_1(condition: bool) {
    if cfg!(debug_assertions) && !condition {
        panic!("Assertion failed")
    }
}

/// Swift `zip(_:_:)`, as an Array of pairs. The arguments are consumed (Rust
/// semantics). Pass `borrow xs` (`&xs`) to zip references.
pub fn zip<A: IntoIterator, B: IntoIterator>(a: A, b: B) -> Vec<(A::Item, B::Item)> {
    a.into_iter().zip(b).collect()
}

/// Swift `stride(from:to:by:)` (end excluded), as an Array.
#[track_caller]
pub fn stride__from_to_by<T>(from: T, to: T, by: T) -> Vec<T>
where
    T: Copy + PartialOrd + Add<Output = T> + Default,
{
    stride(from, to, by, false)
}

/// Swift `stride(from:through:by:)` (end included when reached), as an Array.
#[track_caller]
pub fn stride__from_through_by<T>(from: T, through: T, by: T) -> Vec<T>
where
    T: Copy + PartialOrd + Add<Output = T> + Default,
{
    stride(from, through, by, true)
}

#[track_caller]
fn stride<T>(from: T, end: T, by: T, inclusive: bool) -> Vec<T>
where
    T: Copy + PartialOrd + Add<Output = T> + Default,
{
    let zero = T::default();
    if by == zero {
        panic!("Fatal error: Stride size must not be zero");
    }
    let up = by > zero;
    let mut out = Vec::new();
    let mut x = from;
    loop {
        let go_on = match (up, inclusive) {
            (true, false) => x < end,
            (true, true) => x <= end,
            (false, false) => x > end,
            (false, true) => x >= end,
        };
        if !go_on {
            break out;
        }
        out.push(x);
        x = x + by;
    }
}

/// Foundation `sqrt(_:)`.
pub fn sqrt(x: f64) -> f64 {
    x.sqrt()
}

/// Foundation `pow(_:_:)`.
pub fn pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}

/// Foundation `floor(_:)`.
pub fn floor(x: f64) -> f64 {
    x.floor()
}

/// Foundation `ceil(_:)`.
pub fn ceil(x: f64) -> f64 {
    x.ceil()
}

/// Swift `CommandLine.arguments`: the program's path, then its arguments.
pub fn ts_command_line_arguments() -> Vec<String> {
    std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect()
}
