// A program's own RangeReplaceableCollection: `init()` and `replaceSubrange(_:with:)` give
// append, insert, remove, removeAll(where:), removeLast and generic `C()` (#330 follow-up).
struct Bag: RangeReplaceableCollection {
    var items: [Int]
    init() { items = [] }
    var startIndex: Int { 0 }
    var endIndex: Int { items.count }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { items[i] }
    mutating func replaceSubrange<C: Collection>(_ subrange: Range<Int>, with newElements: C) where C.Element == Int {
        items.replaceSubrange(subrange, with: Array(newElements))
    }
}

struct Line: BidirectionalCollection, RangeReplaceableCollection {
    var chars: [Character] = []
    var startIndex: Int { 0 }
    var endIndex: Int { chars.count }
    func index(after i: Int) -> Int { i + 1 }
    func index(before i: Int) -> Int { i - 1 }
    subscript(i: Int) -> Character { chars[i] }
    mutating func replaceSubrange(_ r: Range<Int>, with xs: [Character]) {
        chars.replaceSubrange(r, with: xs)
    }
}

var b = Bag()
b.append(1)
b.append(contentsOf: [2, 3, 4])
b.insert(0, at: 0)
print(Array(b), b.count)
print(b.remove(at: 1), Array(b))
b.removeFirst()
b.removeAll(where: { $0 % 2 == 0 })
print(Array(b))
b.removeAll()
print(b.isEmpty)

var l = Line()
l.append("h")
l.append(contentsOf: ["i", "!"])
print(String(l.chars), l.removeLast(), l.popLast()!, l.count)

func fill<C: RangeReplaceableCollection>(_ c: inout C, _ x: C.Element, _ n: Int) {
    for _ in 0..<n { c.append(x) }
}
var arr: [Int] = []
fill(&arr, 7, 2)
var s = ""
fill(&s, "a", 3)
fill(&b, 9, 2)
print(arr, s, Array(b))

func evens<C: RangeReplaceableCollection>(_ c: C) -> C where C.Element == Int {
    var out = C()
    for x in c where x % 2 == 0 { out.append(x) }
    return out
}
print(evens([1, 2, 3, 4]))
