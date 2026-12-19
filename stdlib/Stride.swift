// `stride(from:to:by:)` and `stride(from:through:by:)`, written in RustySwift (the crate
// `rustyswift_core`; docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions return
// a lazy `StrideTo`/`StrideThrough` of a `Strideable`; these return the values as an Array, as
// the runtime's did, for any `Strideable`: the numbers and a program's own types (#481).
//
// Each step is `T._step` (Swift's `Strideable._step`, `Numeric.swift`): an integer stride ends
// where the next value would overflow (`stride(from: Int8(125), through: .max, by: 1)` is 125,
// 126, 127), a floating-point stride computes `start + n * stride`, so rounding errors do not
// accumulate, and any other type advances by `advanced(by:)`.

/// The values from `start` up to, and not including, `end`, `stride` apart.
@track_caller
public func stride<T: Strideable>(from start: T, to end: T, by stride: T.Stride) -> [T] {
    if stride == T.Stride.zero {
        _trap("Fatal error: Stride size must not be zero")
    }
    var out: [T] = []
    var x = start
    var n = 0
    if stride > T.Stride.zero {
        while x < end {
            out.append(x)
            n += 1
            guard let next = T._step(after: x, from: start, by: stride, index: n) else { break }
            x = next
        }
    } else {
        while x > end {
            out.append(x)
            n += 1
            guard let next = T._step(after: x, from: start, by: stride, index: n) else { break }
            x = next
        }
    }
    return out
}

/// The values from `start` up to `end`, `stride` apart, and `end` itself if a step lands on it.
@track_caller
public func stride<T: Strideable>(from start: T, through end: T, by stride: T.Stride) -> [T] {
    if stride == T.Stride.zero {
        _trap("Fatal error: Stride size must not be zero")
    }
    var out: [T] = []
    var x = start
    var n = 0
    if stride > T.Stride.zero {
        while x <= end {
            out.append(x)
            n += 1
            guard let next = T._step(after: x, from: start, by: stride, index: n) else { break }
            x = next
        }
    } else {
        while x >= end {
            out.append(x)
            n += 1
            guard let next = T._step(after: x, from: start, by: stride, index: n) else { break }
            x = next
        }
    }
    return out
}
