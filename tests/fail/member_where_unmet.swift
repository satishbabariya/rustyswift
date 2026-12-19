// error: instance method `same()` requires the types `Int` and `String` be equivalent
// error: instance method `same()` requires the types `First` and `Second` be equivalent
// error: instance method `describeFirst()` requires that `Opaque` conform to `CustomStringConvertible`
// error: initializer `init(both:)` requires the types `Int` and `String` be equivalent
// error: static method `twin(_:)` requires the types `Int` and `Bool` be equivalent
// error: subscript requires the types `Int` and `String` be equivalent
// error: instance method `total()` requires the types `String` and `Int` be equivalent
// error: instance method `hashed()` requires that `Opaque` conform to `Hashable`
// not-error: was found for
// not-error: i64
struct Pair<First, Second> {
    var first: First
    var second: Second
    init(first: First, second: Second) { self.first = first; self.second = second }
    init(both: First) where First == Second { first = both; second = both }
    func same() -> Bool where First == Second, First: Equatable { first == second }
    func describeFirst() -> String where First: CustomStringConvertible { first.description }
    static func twin(_ x: First) -> Pair where First == Second { Pair(first: x, second: x) }
    subscript(i: Int) -> First where First == Second { i == 0 ? first : second }
    // outside a constrained context, `First` and `Second` are not one type
    func check() -> Bool { same() }
}
extension Pair where First: Hashable {
    func hashed() -> Int { first.hashValue }
}
extension Array {
    func total() -> Int where Element == Int { 0 }
}
struct Opaque {}
let q = Pair(first: 1, second: "one")
print(q.same())
print(Pair(first: Opaque(), second: 1).describeFirst())
print(Pair<Int, String>(both: 1).first)
print(Pair<Int, Bool>.twin(1).first)
print(q[0])
print(["a"].total())
print(Pair(first: Opaque(), second: 1).hashed())
