// The standard library's global `min` and `max`, written in RustySwift (the crate
// `rustyswift_core`; docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions are in
// its stdlib's `Algorithm.swift`.
//
// `@_silgen_name` gives a declaration the Rust name the compiler's call lowering expects: a call
// `min(a, b, c)` is lowered as `ts_min_3(a, b, c)` (`FREE_ARITY_RENAMES` in rustyswiftc). It is
// accepted only while the compiler builds this library.

/// Returns the lesser of two comparable values; `x` when they are equal.
@inlinable
public func min<T: Comparable>(_ x: T, _ y: T) -> T {
    y < x ? y : x
}

/// Returns the greater of two comparable values; `y` when they are equal.
@inlinable
public func max<T: Comparable>(_ x: T, _ y: T) -> T {
    y >= x ? y : x
}

/// The least of three values: the first one of the least ones.
@inlinable
@_silgen_name("ts_min_3")
public func min<T: Comparable>(_ x: T, _ y: T, _ z: T) -> T {
    min(min(x, y), z)
}

/// The least of four values.
@inlinable
@_silgen_name("ts_min_4")
public func min<T: Comparable>(_ x: T, _ y: T, _ z: T, _ w: T) -> T {
    min(min(min(x, y), z), w)
}

/// The greatest of three values: the last one of the greatest ones.
@inlinable
@_silgen_name("ts_max_3")
public func max<T: Comparable>(_ x: T, _ y: T, _ z: T) -> T {
    max(max(x, y), z)
}

/// The greatest of four values.
@inlinable
@_silgen_name("ts_max_4")
public func max<T: Comparable>(_ x: T, _ y: T, _ z: T, _ w: T) -> T {
    max(max(max(x, y), z), w)
}
