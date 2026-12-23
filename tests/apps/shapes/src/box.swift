/// A wrapper that is as capable as what it wraps.
struct Box<T> {
    var value: T
    func map<U>(_ f: (T) -> U) -> Box<U> { Box<U>(value: f(value)) }
}

extension Box: Equatable where T: Equatable {}
extension Box: Hashable where T: Hashable {}
extension Box: Comparable where T: Comparable {
    static func < (a: Box, b: Box) -> Bool { a.value < b.value }
}
extension Box: CustomStringConvertible where T: CustomStringConvertible {
    var description: String { "Box(\(value))" }
}

/// Pairs that compare when both sides do.
struct Pair<A, B> {
    var first: A
    var second: B
}
extension Pair: Equatable where A: Equatable, B: Equatable {}
extension Pair where A: Numeric, B: Numeric {
    func sum() -> (A, B) { (first + first, second + second) }
}
