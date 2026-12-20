// `any P` of a protocol that refines others: protocols with and without associated types, Hashable, CustomStringConvertible; converting to the parents' existentials
protocol Named { var name: String { get } }
protocol Container<Item> {
    associatedtype Item
    var count: Int { get }
    func first() -> Item?
}
protocol Stack<Item>: Container, Named {
    mutating func push(_ x: Item)
    func top() -> Item?
}
struct IntStack: Stack {
    var xs: [Int]
    var name: String { "ints" }
    var count: Int { xs.count }
    func first() -> Int? { xs.first }
    mutating func push(_ x: Int) { xs.append(x) }
    func top() -> Int? { xs.last }
}
func describe<S: Stack>(_ s: S) -> String { "\(s.name) \(s.count) \(s.top() as Any)" }
func size<C: Container>(_ c: C) -> Int { c.count }
let s: any Stack = IntStack(xs: [1, 2])
print(s.name, s.count, s.first() ?? "none", s.top() ?? "none", describe(s), size(s))
var t: any Stack<Int> = IntStack(xs: [5])
t.push(6)
print(t.count, (t.top() ?? 0) + 1, t.name)
let c: any Container = IntStack(xs: [9])
print(c.count)
protocol Shape: Hashable, CustomStringConvertible {
    associatedtype Unit
    var area: Double { get }
    func unit() -> Unit
}
struct Sq: Shape, Hashable {
    var s: Double
    var area: Double { s * s }
    func unit() -> String { "cm" }
    var description: String { "Sq(\(s))" }
}
struct Circ: Shape, Hashable, Comparable {
    var r: Int
    var area: Double { Double(r * r * 3) }
    func unit() -> Int { 1 }
    var description: String { "Circ(\(r))" }
    static func < (a: Circ, b: Circ) -> Bool { a.r < b.r }
}
func same<T: Shape>(_ a: T, _ b: T) -> Bool { a == b }
func tag<T: Shape>(_ a: T) -> String { "\(a) \(a.hashValue == a.hashValue)" }
let shapes: [any Shape] = [Sq(s: 2), Circ(r: 1)]
for s in shapes {
    print(s, s.area, s.unit(), tag(s), s.description)
}
let asNamed: any Named = s
let asContainer: any Container = s
print(asNamed.name, asContainer.count)
