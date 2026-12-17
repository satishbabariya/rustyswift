// #115: where-clause extensions on generic classes and protocols; conditional conformances
final class Stack<Element> {
    var items: [Element] = []
    func push(_ x: Element) { items.append(x) }
}
extension Stack where Element: Comparable {
    func largest() -> Element? { items.max() }
}
extension Stack where Element: Equatable {
    func holds(_ x: Element) -> Bool { items.contains(x) }
}

struct Pair<A, B> {
    let a: A
    let b: B
}
extension Pair: Equatable where A: Equatable, B: Equatable {}

struct Tagged<T> {
    let value: T
}
extension Tagged: Hashable where T: Hashable {}

protocol Container {
    associatedtype Item
    var items: [Item] { get }
}
extension Container where Item: Comparable {
    func smallest() -> Item? { items.min() }
    func isSorted() -> Bool {
        var i = 1
        while i < items.count {
            if items[i] < items[i - 1] { return false }
            i += 1
        }
        return true
    }
}
extension Container {
    func size() -> Int { items.count }
}
struct Bag: Container {
    var items: [Int]
}
struct Shelf: Container {
    var items: [String]
}

let s = Stack<Int>()
s.push(3)
s.push(9)
s.push(2)
print(s.largest()!)
let w = Stack<String>()
w.push("a")
w.push("b")
print(w.holds("b"), w.holds("z"), w.largest()!)
print(Pair(a: 1, b: "x") == Pair(a: 1, b: "x"), Pair(a: 1, b: "x") == Pair(a: 2, b: "x"))
let tags: Set<Tagged<Int>> = [Tagged(value: 1), Tagged(value: 1), Tagged(value: 2)]
print(tags.count)
print(Bag(items: [4, 2]).smallest()!, Bag(items: [1, 2]).isSorted(), Shelf(items: ["b", "a"]).isSorted(), Shelf(items: ["x"]).size())
