// Associated types inferred from witnesses, generic algorithms over them, and a constrained
// protocol extension that uses the associated type.
protocol Container {
    associatedtype Item
    var size: Int { get }
    mutating func add(_ item: Item)
    func item(at i: Int) -> Item
}

extension Container where Item: Comparable {
    func maxItem() -> Item? {
        if size == 0 {
            return nil
        }
        var best = item(at: 0)
        for i in 1..<size {
            let x = item(at: i)
            if x > best {
                best = x
            }
        }
        return best
    }
}

struct IntList: Container {
    var xs: [Int] = []
    var size: Int { xs.count }
    mutating func add(_ item: Int) { xs.append(item) }
    func item(at i: Int) -> Int { xs[i] }
}

struct Ring<T>: Container {
    var buf: [T] = []
    let capacity: Int

    init(capacity: Int) {
        self.capacity = capacity
    }

    var size: Int { buf.count }

    mutating func add(_ item: T) {
        if buf.count == capacity {
            buf.removeFirst()
        }
        buf.append(item)
    }

    func item(at i: Int) -> T { buf[i] }
}

func allItems<C: Container>(_ c: borrowing C) -> [C.Item] {
    var out: [C.Item] = []
    for i in 0..<c.size {
        out.append(c.item(at: i))
    }
    return out
}

func fill<C: Container>(_ c: inout C, with items: [C.Item]) {
    for x in items {
        c.add(x)
    }
}

func firstIndex<C: Container>(in c: borrowing C, where pred: (C.Item) -> Bool) -> Int? {
    for i in 0..<c.size where pred(c.item(at: i)) {
        return i
    }
    return nil
}

var list = IntList()
fill(&list, with: [5, 9, 2])
print(allItems(list), list.maxItem()!)
var ring = Ring<String>(capacity: 3)
fill(&ring, with: ["a", "b", "c", "d", "e"])
print(allItems(ring), ring.maxItem()!, ring.size)
print(firstIndex(in: ring) { $0 == "d" }!, firstIndex(in: list) { $0 > 100 } == nil)
var empty = Ring<Int>(capacity: 2)
print(empty.maxItem() == nil)
empty.add(7)
print(empty.maxItem()!)
