// A protocol's operator requirement implemented with other parameter types: the method is
// `__op_lt_gt` in Rust, `<>` in the error.
// error: method `<>` does not match the protocol's requirement
// not-error: __op
infix operator <>
protocol Monoid { static func <> (a: Self, b: Self) -> Self }
struct V: Monoid {
    var x: Int
    static func <> (a: V, b: Int) -> V { V(x: a.x + b) }
}
print((V(x: 1) <> V(x: 2)).x)
