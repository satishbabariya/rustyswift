// `fatalError`, `precondition` and `assert`, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions are in its stdlib's
// `Assert.swift`. Each traps through `_trap`, the runtime's `panic!`, with Swift's message; with
// `@track_caller`, the trap is reported at the program's call. The checks are `@inlinable`, so
// a check that holds costs a comparison at the call; the message is formatted out of line.
//
// The arities without a message have the Rust names the call lowering gives them
// (`FREE_ARITY_RENAMES` in rustyswiftc): `fatalError()` is `ts_fatalError_0`.

/// Stops the program with `Fatal error: <message>`.
@track_caller
public func fatalError(_ message: String) -> Never {
    _trap("Fatal error: \(message)")
}

/// Stops the program with `Fatal error`.
@track_caller
@_silgen_name("ts_fatalError_0")
public func fatalError() -> Never {
    _trap("Fatal error")
}

/// Stops the program with `Precondition failed: <message>` unless `condition` holds; checked in
/// every build. The message is evaluated first (Swift's is an autoclosure).
@inlinable
@track_caller
public func precondition(_ condition: Bool, _ message: String) {
    if !condition {
        _preconditionFailure(message)
    }
}

/// Stops the program with `Precondition failed` unless `condition` holds.
@inlinable
@track_caller
@_silgen_name("ts_precondition_1")
public func precondition(_ condition: Bool) {
    if !condition {
        _trap("Precondition failed")
    }
}

/// Stops the program with `Assertion failed: <message>` unless `condition` holds; checked only
/// in builds with debug assertions, as the runtime's version was.
@inlinable
@track_caller
public func assert(_ condition: Bool, _ message: String) {
    if _isDebugAssertConfiguration() && !condition {
        _assertionFailure(message)
    }
}

/// Stops the program with `Assertion failed` unless `condition` holds (debug assertions only).
@inlinable
@track_caller
@_silgen_name("ts_assert_1")
public func assert(_ condition: Bool) {
    if _isDebugAssertConfiguration() && !condition {
        _trap("Assertion failed")
    }
}

// The failing paths, out of line so that an inlined check stays small at its call.

@track_caller
@inline(never)
@cold
func _preconditionFailure(_ message: String) -> Never {
    _trap("Precondition failed: \(message)")
}

@track_caller
@inline(never)
@cold
func _assertionFailure(_ message: String) -> Never {
    _trap("Assertion failed: \(message)")
}
