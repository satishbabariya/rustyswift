// `fatalError`, `precondition`, `preconditionFailure`, `assert` and `assertionFailure`, written in
// RustySwift (the crate `rustyswift_core`; docs/design/proposals/stdlib-in-rustyswift.md). Swift's
// own versions are in its stdlib's `Assert.swift`. Each traps through `_trap`, the runtime's
// `panic!`, with Swift's message; with `@track_caller`, the trap is reported at the program's
// call.
//
// The conditions and messages are `@autoclosure`s, as in Swift: a message is built only when the
// check fails, and `assert`'s condition is not evaluated at all where asserts are off. The checks
// are `@inlinable`, so a check that holds costs a comparison at the call; the message is
// formatted out of line.
//
// `assert` and `assertionFailure` follow the program's build, as in Swift: they are checked in a
// debug build and removed in an optimized one (`-O`, `--release`). `_isDebugAssertConfiguration()`
// is evaluated where the check is inlined, in the program, not when this library is built.

/// Stops the program with `Fatal error: <message>` (`Fatal error` when the message is empty).
@track_caller
public func fatalError(_ message: @autoclosure () -> String = String()) -> Never {
    _fatalErrorMessage("Fatal error", message())
}

/// Stops the program with `Precondition failed: <message>` unless `condition` holds; checked in
/// every build.
@inlinable
@track_caller
public func precondition(_ condition: @autoclosure () -> Bool, _ message: @autoclosure () -> String = String()) {
    if !condition() {
        _fatalErrorMessage("Precondition failed", message())
    }
}

/// Stops the program with `Fatal error: <message>`; in every build.
@inlinable
@track_caller
public func preconditionFailure(_ message: @autoclosure () -> String = String()) -> Never {
    _fatalErrorMessage("Fatal error", message())
}

/// Stops the program with `Assertion failed: <message>` unless `condition` holds; checked only in
/// a debug build of the program.
@inlinable
@track_caller
public func assert(_ condition: @autoclosure () -> Bool, _ message: @autoclosure () -> String = String()) {
    if _isDebugAssertConfiguration() {
        if !condition() {
            _fatalErrorMessage("Assertion failed", message())
        }
    }
}

/// Stops the program with `Fatal error: <message>` in a debug build of the program; does nothing in
/// an optimized one.
@inlinable
@track_caller
public func assertionFailure(_ message: @autoclosure () -> String = String()) {
    if _isDebugAssertConfiguration() {
        _fatalErrorMessage("Fatal error", message())
    }
}

// The failing path, out of line so that an inlined check stays small at its call: `<prefix>: <message>`,
// or the prefix alone for an empty message.

@track_caller
@inline(never)
@cold
func _fatalErrorMessage(_ prefix: String, _ message: String) -> Never {
    if message.isEmpty {
        _trap(prefix)
    }
    _trap("\(prefix): \(message)")
}
