//! Swift global functions. The compiler emits these as plain paths
//! (`abs(x)`), resolved through the prelude glob.
//! Arity overloads (Swift's default arguments) get `ts_<name>_<arity>` names.
//!
//! `min`, `max` (and `ts_min_3`, `ts_min_4`, `ts_max_3`, `ts_max_4`), `sqrt`, `pow`, `floor`,
//! `ceil`, `fatalError`, `precondition`, `assert`, `stride`, `readLine` and `zip` are written in
//! RustySwift: `stdlib/*.swift`, the crate `rustyswift_core`
//! (docs/design/proposals/stdlib-in-rustyswift.md). What stays here is `_trap` (their `panic!`),
//! `_strideStep`, and `abs` (over references and unsigned integers too).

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

/// Swift's `_isDebugAssertConfiguration()`: is `assert` checked? As in Swift, this is the
/// *program's* build setting, not this library's: on in a debug build, off with `-O`. It is
/// rustc's `ub_checks()`, which follows `-C debug-assertions` (on by default at opt-level 0) and
/// is evaluated in the crate where an `#[inline]` or generic caller is instantiated (the core's
/// `assert`, inlined into the program). The runtime and the core carry
/// `#![rustc_preserve_ub_checks]`, so their own optimized builds do not fold it to `false`.
#[inline]
pub fn _isDebugAssertConfiguration() -> bool {
    core::intrinsics::ub_checks()
}

/// Swift `CommandLine.arguments`: the program's path, then its arguments.
pub fn ts_command_line_arguments() -> Vec<String> {
    std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect()
}
