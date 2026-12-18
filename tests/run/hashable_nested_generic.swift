// synthesized Hashable: a conditional conformance of a generic struct, and sets inside
// dictionaries; a generic class method that calls one that prints a stored `T`
struct Bag<T> { var values: [String: T] }
extension Bag: Hashable where T: Hashable {}
var s = Set<Bag<Int>>()
s.insert(Bag(values: ["a": 1]))
s.insert(Bag(values: ["a": 1]))
print(s.count)
struct S: Hashable {
    var values: [String: Set<Int>]
    var scores: [Double]?
}
let x = S(values: ["x": [1, 2]], scores: [0.5])
let y = S(values: ["x": [2, 1]], scores: [0.5])
print(x == y, Set([x, y]).count)
final class Box<T> {
    var v: T
    init(_ v: T) { self.v = v }
    func show() { print(v) }
    func twice() { show(); show() }
}
Box(3).twice()
