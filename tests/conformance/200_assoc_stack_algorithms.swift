// Protocols with associated types and generic algorithms: a Container protocol with an
// Item associated type, two conforming types, and generic functions constrained on
// Item: Comparable and Item: Equatable.
// Ownership: generic algorithms take `borrowing` containers (valid Swift 5.9+).
protocol Container {
    associatedtype Item
    var count: Int { get }
    func item(at i: Int) -> Item
    mutating func push(_ x: Item)
}

struct Stack<T>: Container {
    var items: [T] = []
    var count: Int { items.count }
    func item(at i: Int) -> T { items[items.count - 1 - i] }
    mutating func push(_ x: T) { items.append(x) }
}

struct Ring: Container {
    var slots: [Int]
    var head = 0
    var filled = 0
    init(capacity: Int) {
        slots = Array(repeating: 0, count: capacity)
    }
    var count: Int { filled }
    func item(at i: Int) -> Int { slots[(head + i) % slots.count] }
    mutating func push(_ x: Int) {
        if filled < slots.count {
            slots[(head + filled) % slots.count] = x
            filled += 1
        } else {
            slots[head] = x
            head = (head + 1) % slots.count
        }
    }
}

func largest<C: Container>(_ c: borrowing C) -> C.Item? where C.Item: Comparable {
    if c.count == 0 {
        return nil
    }
    var best = c.item(at: 0)
    for i in 1..<c.count {
        let x = c.item(at: i)
        if x > best {
            best = x
        }
    }
    return best
}

func occurrences<C: Container>(of target: C.Item, in c: borrowing C) -> Int where C.Item: Equatable {
    var n = 0
    for i in 0..<c.count where c.item(at: i) == target {
        n += 1
    }
    return n
}

func listed<C: Container>(_ c: borrowing C) -> String {
    var parts: [String] = []
    for i in 0..<c.count {
        parts.append("\(c.item(at: i))")
    }
    return parts.joined(separator: " ")
}

var s = Stack<Int>()
for v in [4, 9, 2, 9, 1] {
    s.push(v)
}
var r = Ring(capacity: 3)
for v in [5, 1, 8, 3, 8] {
    r.push(v)
}
var w = Stack<String>()
w.push("kiwi")
w.push("fig")
w.push("plum")
print(listed(s), "|", listed(r), "|", listed(w))
print(largest(s)!, largest(r)!, largest(w)!)
print(occurrences(of: 9, in: s), occurrences(of: 8, in: r), occurrences(of: "fig", in: w))
print(largest(Stack<Int>()) == nil, r.head, r.count)
