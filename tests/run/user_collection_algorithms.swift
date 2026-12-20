// A program's own MutableCollection gets `sort()`, `sort(by:)`, `reverse()` and `swapAt`
// (whose arguments read the collection), and a collection of strings `joined(separator:)`.
// Its index is a plain struct, which becomes `Copy`; a conditional `Equatable` is written
// with `==`.
struct Slot: Comparable {
    let i: Int
    static func < (a: Slot, b: Slot) -> Bool { a.i < b.i }
}

struct Shelf<Item> {
    var items: [Item]
    var count: Int { items.count }
}

extension Shelf: RandomAccessCollection, MutableCollection {
    var startIndex: Slot { Slot(i: 0) }
    var endIndex: Slot { Slot(i: items.count) }
    func index(after s: Slot) -> Slot { Slot(i: s.i + 1) }
    func index(before s: Slot) -> Slot { Slot(i: s.i - 1) }
    subscript(s: Slot) -> Item {
        get { items[s.i] }
        set { items[s.i] = newValue }
    }
}

extension Shelf: Equatable where Item: Equatable {
    static func == (a: Shelf, b: Shelf) -> Bool { a.elementsEqual(b) }
}

// `sorted()` with an implicit `self` is an Array, even beside a type with a stored `count`
struct Tally { var count: Int }

extension RandomAccessCollection where Element: BinaryInteger {
    func median() -> Element? {
        guard !isEmpty else { return nil }
        let s = sorted()
        return s[(s.count - 1) / 2]
    }
}

var shelf = Shelf(items: [5, 3, 9, 1])
shelf.swapAt(shelf.startIndex, shelf.index(before: shelf.endIndex))
print(Array(shelf))
shelf.sort()
print(Array(shelf))
shelf.sort(by: >)
print(Array(shelf))
shelf.reverse()
print(Array(shelf), shelf.median()!, [4, 8, 1].median()!, Tally(count: 2).count)
print(shelf == Shelf(items: [1, 3, 5, 9]), shelf == Shelf(items: [9]))
var words = Shelf(items: ["pear", "fig", "apple"])
words.sort()
print(words.joined(separator: ", "), words.joined())
