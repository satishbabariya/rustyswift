//! Swift global functions. The compiler emits these as plain paths
//! (`abs(x)`, `zip(a, b)`), resolved through the prelude glob.
//! Arity overloads (Swift's default arguments) get `ts_<name>_<arity>` names.
//!
//! `min`, `max` (and `ts_min_3`, `ts_min_4`, `ts_max_3`, `ts_max_4`), `sqrt`, `pow`, `floor`,
//! `ceil`, `fatalError`, `precondition`, `assert`, `stride` and `readLine` are written in
//! RustySwift: `stdlib/*.swift`, the crate `rustyswift_core`
//! (docs/design/proposals/stdlib-in-rustyswift.md). What stays here is `_trap` (their `panic!`),
//! `abs` (over references and unsigned integers too) and `zip` (over borrowed sequences).

use std::fmt::Display;

use crate::numeric::SwiftAbs;

/// Swift `abs(_:)`.
#[track_caller]
pub fn abs<T: SwiftAbs>(x: T) -> T::Output {
    x.ts_abs()
}

/// The standard library's trap: stops the program with `message`, reported at the caller of the
/// `@track_caller` function that called it. Swift's stdlib traps through `Builtin.int_trap`
/// after printing its message; RustySwift code (the core, `stdlib/*.swift`) cannot invoke
/// `panic!`, so it calls this: `_trap("Fatal error: \(message)")`
/// (docs/design/proposals/stdlib-in-rustyswift.md §5.7).
#[track_caller]
#[cold]
#[inline(never)]
pub fn _trap<M: Display>(message: M) -> ! {
    panic!("{message}")
}

/// The value after `current` in a stride from `start`, `index` steps in; `None` when an integer
/// stride would overflow (Swift's `Strideable._step`). Used by the core's `stride`.
#[inline]
pub fn _strideStep<T: crate::AdditiveArithmetic>(start: T, stride: T, index: i64, current: T) -> Option<T> {
    T::ts_stride_step(start, stride, index, current)
}

/// Swift's `_isDebugAssertConfiguration()`: is `assert` checked? As before `assert` moved to the
/// core, this is the runtime's own build setting (`cfg!(debug_assertions)`).
#[inline]
pub fn _isDebugAssertConfiguration() -> bool {
    cfg!(debug_assertions)
}

/// Swift `zip(_:_:)`, as an Array of pairs. The arguments are consumed (Rust
/// semantics). Pass `borrow xs` (`&xs`) to zip references.
pub fn zip<A: IntoIterator, B: IntoIterator>(a: A, b: B) -> Vec<(A::Item, B::Item)> {
    a.into_iter().zip(b).collect()
}

/// Swift `CommandLine.arguments`: the program's path, then its arguments.
pub fn ts_command_line_arguments() -> Vec<String> {
    std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect()
}
