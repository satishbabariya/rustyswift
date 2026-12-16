// The collection protocols (#330): a program's own collections, generic code over
// `C: Collection` / `BidirectionalCollection`, and `extension Collection` constrained by
// its `Element`, across Arrays, Strings, ranges, Sets and Dictionaries.
struct Countdown: Collection {
    let n: Int
    var startIndex: Int { 0 }
    var endIndex: Int { n }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { n - i }
}

extension Collection where Element: Equatable {
    func countOf(_ x: Element) -> Int {
        var c = 0
        for e in self { if e == x { c += 1 } }
        return c
    }
}

func total<C: Collection>(_ c: borrowing C) -> Int where C.Element == Int {
    var s = 0
    for x in c { s += x }
    return s
}

let c = Countdown(n: 4)
for x in borrow c { print(x) }
print(total(c))
print(c.count, c.isEmpty)
print(c.first ?? -1)
print(c.map { $0 * 2 })
print(c.countOf(2))
print([1, 2, 2, 3].countOf(2))
print("hello".countOf("l"))
print(c[c.startIndex])
print(c.contains(3))
print(Array(c))
print(c.sorted())
print(c.firstIndex(of: 2) ?? -1)
print(total([1, 2, 3]))
print(total(1...4))
for x in c { print(x, terminator: " ") }
print()

struct Ring<T>: BidirectionalCollection, MutableCollection {
    var items: [T]
    var startIndex: Int { 0 }
    var endIndex: Int { items.count }
    func index(after i: Int) -> Int { i + 1 }
    func index(before i: Int) -> Int { i - 1 }
    subscript(i: Int) -> T {
        get { items[i] }
        set { items[i] = newValue }
    }
}

struct Bag {
    var xs: [String]
}
extension Bag: RandomAccessCollection {
    var startIndex: Int { 0 }
    var endIndex: Int { xs.count }
    func index(after i: Int) -> Int { i + 1 }
    func index(before i: Int) -> Int { i - 1 }
    subscript(i: Int) -> String { xs[i] }
}

func lastTwo<C: BidirectionalCollection>(_ c: borrowing C) -> [C.Element] {
    var out: [C.Element] = []
    var i = c.endIndex
    while i != c.startIndex && out.count < 2 {
        i = c.index(before: i)
        out.append(c[i])
    }
    return out
}

func middle<C: Collection>(_ c: borrowing C) -> C.Element? {
    if c.isEmpty { return nil }
    let i = c.index(c.startIndex, offsetBy: c.count / 2)
    return c[i]
}

func firstIdx<C: Collection>(_ c: borrowing C, _ x: C.Element) -> C.Index? where C.Element: Equatable {
    var i = c.startIndex
    while i != c.endIndex {
        if c[i] == x { return i }
        i = c.index(after: i)
    }
    return nil
}

var r = Ring(items: [1, 2, 3])
r[0] = 10
r.swapAt(1, 2)
print(Array(r))
print(r.last ?? 0)
print(lastTwo(r))
print(middle(r) ?? 0)
let b = Bag(xs: ["a", "b", "c"])
print(b.last ?? "")
print(lastTwo(b))
print(middle("hello") ?? "?")
print(middle([1, 2, 3, 4, 5]) ?? 0)
print(middle(0..<10) ?? 0)
print(lastTwo("swift"))
print(firstIdx("hello", "l") ?? -1)
print(firstIdx([5, 6, 7], 7) ?? -1)
let s: Set<Int> = [42]
print(middle(s) ?? 0)
let d = ["k": 1]
print(middle(d)?.value ?? 0)
print(b.reversed())
print(r.indices)

// a class conforms too: its object is reached through the shared reference
final class Store: Collection {
    var xs: [Int] = [1, 2]
    var startIndex: Int { 0 }
    var endIndex: Int { xs.count }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { xs[i] }
}
let store = Store()
store.xs.append(3)
print(store.count, Array(store), total(store))
