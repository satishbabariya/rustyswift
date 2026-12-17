// Typing gaps found by the round-2 apps (tests/apps/{scenegraph,bank,treelang,eventbus,warehouse,buildbot})

// a synthesized Hashable with Double stored properties (0.0 and -0.0 are equal and hash alike)
struct P: Hashable { var x: Double; var y: Double; var n: Int }
let ps: Set<P> = [P(x: 1, y: -0.0, n: 1), P(x: 1, y: 0.0, n: 1), P(x: 2, y: 1, n: 1)]
print(ps.count, P(x: 1, y: 2, n: 3) == P(x: 1, y: 2, n: 3))

// `Array(repeating:count:)` typed by the context
final class Grid {
    var cells: [[Character]]
    init(w: Int, h: Int) { cells = Array(repeating: Array(repeating: ".", count: w), count: h) }
}
print(Grid(w: 3, h: 2).cells)

// `allCases`, a `Double` default in `dict[k, default:]`, a closure with `return nil`
enum Color: Character, CaseIterable {
    case red = "R", blue = "B"
    var name: String { self == .red ? "red" : "blue" }
}
var byColor: [Color: Double] = [:]
byColor[.red, default: 0] += 1.5
let report = Color.allCases.compactMap { color in
    guard let total = byColor[color] else { return nil }
    return "\(color.name): \(total)"
}
print(report)

// `f(_:)` beside `f(_:_:)`, `init(_:)` beside `init(_:_:)`
struct Money {
    let cents: Int
    init(_ dollars: Int) { cents = dollars * 100 }
    init(_ dollars: Int, _ cents: Int) { self.cents = dollars * 100 + cents }
}
func total(_ a: Int) -> Int { a }
func total(_ a: Int, _ b: Int) -> Int { a + b }
print(Money(1).cents, Money(1, 2).cents, total(1), total(1, 2))

// Sets and Dictionaries of class objects; Set algebra keeps the element type
class Account: Hashable, CustomStringConvertible {
    let id: String
    let owner: String
    init(id: String, owner: String) { self.id = id; self.owner = owner }
    var kind: String { "account" }
    var description: String { "\(kind) \(id)" }
    static func == (l: Account, r: Account) -> Bool { l.id == r.id }
    func hash(into h: inout Hasher) { h.combine(id) }
}
final class Savings: Account {
    override var kind: String { "savings" }
    override var description: String { "*" + super.description }
}
let all: [Account] = [Account(id: "a", owner: "x"), Savings(id: "b", owner: "y"), Account(id: "c", owner: "x")]
let some: [Account] = [Account(id: "b", owner: "?"), Account(id: "d", owner: "z")]
let sa = Set(all)
let sb = Set(some)
print(sa.map { $0.id }.sorted(), sa.intersection(sb).map { $0.description })
print(sb.subtracting(sa).map { $0.owner }, sa.union(sb).count, sa.filter { $0.owner == "x" }.count)
let grouped = Dictionary(grouping: all, by: { $0.owner })
print(grouped.keys.sorted(), grouped["x"]!.map { $0.id })

// a dictionary's elements in closures and loops are `(key:, value:)`
let counts = ["b": 2, "a": 1, "c": 2]
print(counts.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.map { "\($0.key)=\($0.value)" })
for (k, v) in counts.sorted(by: { $0.key < $1.key }) { print(k, v) }

// an optional chain compared with a plain value
struct Item { let sku: String; let color: Color }
struct Slot { let item: Item }
let slots: [Slot?] = [nil, Slot(item: Item(sku: "x", color: .blue))]
let sku = "x"
print(slots[1]?.item.sku == sku, slots[0]?.item.sku == sku, slots.firstIndex { $0?.item.color == .blue } ?? -1)

// the elements of a program's own collection in closures
struct Row: Collection {
    var slots: [Slot?]
    var startIndex: Int { 0 }
    var endIndex: Int { slots.count }
    func index(after i: Int) -> Int { i + 1 }
    subscript(position: Int) -> Slot? { slots[position] }
}
let row = Row(slots: slots)
print(row.firstIndex { $0?.item.sku == sku } ?? -1, row.contains { $0?.item.color == .red }, row.filter { $0 == nil }.count)

// an Array of a generic `CustomStringConvertible` parameter prints
func show<T: CustomStringConvertible>(_ xs: [T], _ one: T?) -> String { "\(xs) \(String(describing: one))" }
print(show([1, 2], 3), show(["s"], nil))

// a type conforming to a protocol that refines CustomStringConvertible prints its description
protocol Named: CustomStringConvertible { var name: String { get } }
struct Tag: Named {
    let name: String
    var description: String { "#\(name)" }
}
let tags: [any Named] = [Tag(name: "a")]
print(Tag(name: "b"), [Tag(name: "c")], tags[0])
