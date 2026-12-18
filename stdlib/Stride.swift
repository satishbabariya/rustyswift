// `stride(from:to:by:)` and `stride(from:through:by:)`, written in RustySwift (the crate
// `rustyswift_core`; docs/design/proposals/stdlib-in-rustyswift.md). Swift's own versions return
// a lazy `StrideTo`/`StrideThrough` of a `Strideable`; these return the values as an Array, as
// the runtime's did, for any number type (`AdditiveArithmetic & Comparable`).
//
// Each step is `_strideStep` (Swift's `Strideable._step`): an integer stride ends where the next
// value would overflow (`stride(from: Int8(125), through: .max, by: 1)` is 125, 126, 127), and a
// floating-point stride computes `start + n * stride`, so rounding errors do not accumulate.

/// The values from `start` up to, and not including, `end`, `stride` apart.
@track_caller
public func stride<T: AdditiveArithmetic & Comparable>(from start: T, to end: T, by stride: T) -> [T] {
    if stride == T.zero {
        _trap("Fatal error: Stride size must not be zero")
    }
    var out: [T] = []
    var x = start
    var n = 0
    if stride > T.zero {
        while x < end {
            out.append(x)
            n += 1
            guard let next = _strideStep(start, stride, n, x) else { break }
            x = next
        }
    } else {
        while x > end {
            out.append(x)
            n += 1
            guard let next = _strideStep(start, stride, n, x) else { break }
            x = next
        }
    }
    return out
}

/// The values from `start` up to `end`, `stride` apart, and `end` itself if a step lands on it.
@track_caller
public func stride<T: AdditiveArithmetic & Comparable>(from start: T, through end: T, by stride: T) -> [T] {
    if stride == T.zero {
        _trap("Fatal error: Stride size must not be zero")
    }
    var out: [T] = []
    var x = start
    var n = 0
    if stride > T.zero {
        while x <= end {
            out.append(x)
            n += 1
            guard let next = _strideStep(start, stride, n, x) else { break }
            x = next
        }
    } else {
        while x >= end {
            out.append(x)
            n += 1
            guard let next = _strideStep(start, stride, n, x) else { break }
            x = next
        }
    }
    return out
}
