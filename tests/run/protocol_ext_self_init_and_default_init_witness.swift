protocol Maker { init(); init(n: Int); var n: Int { get } }
extension Maker { static func a() -> Self { Self(n: 2) }; static func b() -> Self { Self() }; static func c() -> Self { .init() } }
struct B: Maker { var n = 0; init() {}; init(n: Int) { self.n = n } }
print(B.a().n, B.b().n, B.c().n)
protocol Holder { associatedtype Item; var items: [Item] { get set }; init() }
extension Holder {
    mutating func add(_ x: Item) { items.append(x) }
    var count: Int { items.count }
    static func of(_ xs: Item...) -> Self { var c = Self(); xs.forEach { c.add($0) }; return c }
}
extension Holder where Item: Comparable { var sortedItems: [Item] { items.sorted() } }
extension Holder where Item == String { func joined() -> String { items.joined(separator: "+") } }
struct Bag<T>: Holder { var items: [T] = [] }
struct Words: Holder { var items: [String] = [] }
var b = Bag<Int>.of(3, 1, 2); b.add(0)
print(b.count, b.sortedItems, Words.of("x", "y").joined(), Words.of("b", "a").sortedItems)
protocol Describable { var summary: String { get } }
extension Describable { var summary: String { "<\(Self.self)>" } }
extension Int: Describable {}
extension Array: Describable where Element: Describable { var summary: String { "[" + map(\.summary).joined(separator: ",") + "]" } }
print(5.summary, [1, 2].summary, [[3]].summary)
func largest<C: Collection>(_ c: C) -> C.Element? where C.Element: Comparable { c.max() }
print(largest([4, 9, 2]) ?? 0, largest("hello") ?? "-", largest(Set<Int>()) == nil)
