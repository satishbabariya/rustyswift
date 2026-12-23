// error: type `Box<T>` does not conform to protocol `Measured`
// error: `size()` would satisfy the requirement if `T` conformed to `Equatable`
// error: type `Pair<A, B>` does not conform to protocol `Swappable`
// error: `swapped()` would satisfy the requirement if `A` was the same type as `B`
protocol Measured { func size() -> Int }
struct Box<T>: Measured {
    var value: T
    func size() -> Int where T: Equatable { 1 }
}
protocol Swappable { func swapped() -> Self }
struct Pair<A, B> {
    var a: A
    var b: B
    func swapped() -> Pair where A == B { Pair(a: b, b: a) }
}
extension Pair: Swappable {}
