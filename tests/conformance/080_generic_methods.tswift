// Generic methods on generic types: a method introduces its own type parameters.
// Ownership: `retagged` moves the value into the result, so it is `consuming` (valid Swift 5.9+).
struct Bag<Element> {
    var items: [Element]

    func mapped<U>(_ f: (Element) -> U) -> Bag<U> {
        Bag<U>(items: items.map(f))
    }

    func reduced<R>(_ initial: R, _ f: (R, Element) -> R) -> R {
        var acc = initial
        for i in 0..<items.count {
            acc = f(acc, items[i])
        }
        return acc
    }

    func paired<Other>(with other: borrowing Bag<Other>) -> [(Element, Other)] {
        var out: [(Element, Other)] = []
        for i in 0..<min(items.count, other.items.count) {
            out.append((items[i], other.items[i]))
        }
        return out
    }

    func count(where pred: (Element) -> Bool) -> Int {
        var n = 0
        for i in 0..<items.count where pred(items[i]) {
            n += 1
        }
        return n
    }
}

extension Bag where Element: Comparable {
    func sortedItems() -> [Element] {
        items.sorted()
    }

    func isSorted() -> Bool {
        for i in 1..<max(items.count, 1) where items[i - 1] > items[i] {
            return false
        }
        return true
    }
}

struct Tagged<Tag, Value> {
    let tag: Tag
    let value: Value

    consuming func retagged<NewTag>(_ t: NewTag) -> Tagged<NewTag, Value> {
        Tagged<NewTag, Value>(tag: t, value: value)
    }
}

let nums = Bag(items: [4, 1, 3])
let strs = nums.mapped { "#\($0)" }
print(strs.items)
print(nums.reduced(0) { $0 + $1 }, nums.reduced("") { $0 + String($1) })
print(nums.paired(with: strs))
print(nums.paired(with: Bag(items: [true])))
print(nums.count { $0 > 2 }, strs.count { $0.hasPrefix("#1") })
print(nums.sortedItems(), nums.isSorted(), Bag(items: ["a", "b"]).isSorted())
let lengths = Bag(items: ["kiwi", "fig", "banana"]).mapped { $0.count }
print(lengths.sortedItems(), lengths.reduced(1) { $0 * $1 })
let t = Tagged(tag: "id", value: 42)
let t2 = t.retagged(7)
print(t2.tag + 1, t2.value)
