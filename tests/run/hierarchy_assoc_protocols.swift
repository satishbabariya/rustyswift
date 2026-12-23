class Shape: Identifiable {
    let id: Int
    init(id: Int) { self.id = id }
    func area() -> Double { 0 }
}
class Circle: Shape {
    let r: Double
    init(id: Int, r: Double) { self.r = r; super.init(id: id) }
    override func area() -> Double { 3.0 * r * r }
}
let shapes: [Shape] = [Circle(id: 1, r: 2), Shape(id: 2)]
for s in shapes { print(s.id, s.area()) }
func ids<T: Identifiable>(_ xs: [T]) -> [T.ID] { xs.map(\.id) }
print(ids(shapes))
protocol Container {
    associatedtype Item
    var items: [Item] { get }
    func first() -> Item?
}
class Bag: Container {
    var items: [String] = ["a", "b"]
    func first() -> String? { items.first }
    func describe() -> String { "Bag(\(items.count))" }
}
class BigBag: Bag {
    override init() { super.init(); items.append("c") }
    override func describe() -> String { "BigBag(\(items.count))" }
}
func dump<C: Container>(_ c: C) -> String { "\(c.items.count) first=\(String(describing: c.first()))" }
let bags: [Bag] = [Bag(), BigBag()]
for b in bags { print(b.describe(), dump(b)) }
print(dump(BigBag()))
class Node: Identifiable, CustomStringConvertible {
    let id: String
    init(_ id: String) { self.id = id }
    var description: String { "Node(\(id))" }
}
final class Leaf: Node {}
var seen: [String: Node] = [:]
for n in [Node("x"), Leaf("y")] { seen[n.id] = n }
print(seen.keys.sorted(), seen["y"]!)
func byID<T: Identifiable>(_ xs: [T]) -> [T.ID: T] { var d: [T.ID: T] = [:]; for x in xs { d[x.id] = x }; return d }
print(byID([Leaf("q")]).count)
