// Protocols with associated types: a Container protocol with a subscript requirement, two
// conforming types (one generic), and generic algorithms constrained on the associated type.
protocol Container {
    associatedtype Item
    var count: Int { get }
    mutating func append(_ item: Item)
    subscript(i: Int) -> Item { get }
}

struct IntStack: Container {
    var items: [Int] = []
    var count: Int { items.count }
    mutating func append(_ item: Int) {
        items.append(item)
    }
    subscript(i: Int) -> Int {
        items[i]
    }
}

struct Queue<T>: Container {
    var storage: [T] = []
    var count: Int { storage.count }
    mutating func append(_ item: T) {
        storage.append(item)
    }
    subscript(i: Int) -> T {
        storage[i]
    }
}

func allItems<C: Container>(_ c: borrowing C) -> [C.Item] {
    var out: [C.Item] = []
    for i in 0..<c.count {
        out.append(c[i])
    }
    return out
}

func firstIndex<C: Container>(of x: C.Item, in c: borrowing C) -> Int? where C.Item: Equatable {
    for i in 0..<c.count where c[i] == x {
        return i
    }
    return nil
}

func fill<C: Container>(_ c: inout C, with xs: [C.Item]) {
    for x in xs {
        c.append(x)
    }
}

var s = IntStack()
fill(&s, with: [5, 3, 8, 3])
var q = Queue<String>()
fill(&q, with: ["a", "b"])
q.append("c")
print(allItems(s), s.count)
print(allItems(q), q.count)
print(firstIndex(of: 3, in: s) ?? -1, firstIndex(of: "z", in: q) ?? -1, firstIndex(of: "c", in: q)!)
