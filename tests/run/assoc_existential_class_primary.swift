// `any P<…>` of a class-constrained protocol with primary associated types: a shared reference
protocol Store<Item>: AnyObject {
    associatedtype Item
    var items: [Item] { get set }
    var label: String { get }
    func first() -> Item?
    func add(_ x: Item)
}
final class Ints: Store {
    var items: [Int] = [1, 2]
    var label: String { "ints" }
    func first() -> Int? { items.first }
    func add(_ x: Int) { items.append(x) }
}
final class Words: Store {
    var items: [String] = []
    var label: String { "words" }
    func first() -> String? { items.first }
    func add(_ x: String) { items.append(x + "!") }
}
let s: any Store<Int> = Ints()
s.items.append(3)
s.add(4)
print(s.items, s.first() ?? -1, s.label)
let t = s
t.add(5)
print(s.items.count)
func total(_ st: any Store<Int>) -> Int { st.items.reduce(0, +) }
print(total(s))
let ws: [any Store<String>] = [Words(), Words()]
for w in ws { w.add("hi") }
print(ws.map { $0.items }, ws[0].first() ?? "-")
let any1: any Store = Ints()
print(any1.label)
let u: any Store = s
print(u.label, (s as AnyObject) === (u as AnyObject))
