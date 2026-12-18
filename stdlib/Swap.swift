// `swap(_:_:)`, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). As in Swift's standard library, `T` suppresses
// the implicit `Copyable` (and here `Escapable`): the values are exchanged, never copied, so any
// Rust type works, references too.

/// Exchanges the values of `a` and `b`.
@inlinable
public func swap<T: ~Copyable & ~Escapable>(_ a: inout T, _ b: inout T) {
    std.mem.swap(&a, &b)
}
