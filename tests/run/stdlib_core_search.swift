// The element searches written in RustySwift (`stdlib/Sequence.swift`, an `@_arrayLike extension
// Sequence`; docs/design/proposals/stdlib-in-rustyswift.md §2.20, §2.21): `contains(_:)`,
// `firstIndex(of:)`, `lastIndex(of:)` and `index(of:)`, and the comparisons with another
// sequence, `starts(with:)`, `elementsEqual(_:)` and `lexicographicallyPrecedes(_:)`, on arrays,
// slices, ranges and the program's sequences, through generic code and the program's own
// `extension Sequence`. A Set, Dictionary or String keeps its own `contains`.

struct Point: Equatable {
    var x: Int
    var y: Int
}

struct Word: Comparable {
    var text: String
    static func < (a: Word, b: Word) -> Bool { a.text < b.text }
}

struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        n -= 1
        return n >= 0 ? n : nil
    }
}

func has<S: Sequence>(_ s: S, _ x: S.Element) -> Bool where S.Element: Equatable {
    s.contains(x)
}

func same<A: Sequence, B: Sequence>(_ a: A, _ b: B) -> Bool where A.Element == B.Element, A.Element: Equatable {
    a.elementsEqual(b)
}

func before<A: Sequence>(_ a: A, _ b: [A.Element]) -> Bool where A.Element: Comparable {
    a.lexicographicallyPrecedes(b)
}

extension Sequence where Element: Equatable {
    func containsBoth(_ a: Element, _ b: Element) -> Bool {
        contains(a) && contains(b)
    }

    func startsTwice(_ p: [Element]) -> Bool {
        starts(with: p) && starts(with: p + p)
    }
}

let xs = [5, 3, 8, 3, 9, 1]
let words = ["pear", "fig", "apple", "fig"]
let points = [Point(x: 1, y: 2), Point(x: 3, y: 4)]

// Arrays
print(xs.contains(8), xs.contains(7), [Int]().contains(0))
print(xs.firstIndex(of: 3) as Any, xs.lastIndex(of: 3) as Any, xs.firstIndex(of: 7) as Any, xs.lastIndex(of: 7) as Any)
print(xs.index(of: 8)!, xs.index(of: 2) == nil)
print(words.contains("fig"), words.firstIndex(of: "fig")!, words.lastIndex(of: "fig")!, words.firstIndex(of: "kiwi") == nil)
print(points.contains(Point(x: 3, y: 4)), points.firstIndex(of: Point(x: 1, y: 2))!, points.contains(Point(x: 0, y: 0)))
let key = "apple"
print(words.contains(key), words.firstIndex(of: key)!, key)
var found = 0
for w in ["fig", "plum", "pear"] where words.contains(w) {
    found += 1
}
print(found)

// Slices and ranges
let tail = xs[2...]
print(tail.contains(5), tail.contains(9), tail.firstIndex(of: 9)!, tail.lastIndex(of: 3)!)
print((1...10).contains(5), (1..<5).contains(5), (0..<0).contains(0))

// The program's sequences, generic code, the program's own extension
print(Countdown(n: 5).contains(3), Countdown(n: 5).contains(5))
print(has(xs, 9), has(words, "kiwi"), has(Countdown(n: 4), 0), has(1...3, 2))
print(xs.containsBoth(5, 1), words.containsBoth("pear", "kiwi"), Countdown(n: 3).containsBoth(0, 2))

// A Set, Dictionary or String keeps its own `contains`
let set: Set<Int> = [10, 20, 30]
print(set.contains(20), set.contains(25))
var kept: Set<Int> = [1, 2, 3, 4]
kept.formIntersection([2, 4, 6])
print(kept.sorted())
let dict = ["a": 1, "b": 2]
print(dict.contains { $0.value == 2 }, dict.keys.contains("a"))
let text = "hello"
print(text.contains("e"), text.contains("ll"), text.contains("z"))
print(xs.filter { set.contains($0 * 10) || words.contains("x") })

// Comparisons with another sequence: an Array, a range, a stride, a lazy sequence, the program's
let ys = [5, 3]
print(xs.starts(with: ys), xs.starts(with: [3]), xs.starts(with: [Int]()), [Int]().starts(with: [1]), ys.starts(with: xs))
print((0..<10).starts(with: [0, 1]), (1...9).starts(with: stride(from: 1, to: 4, by: 1)), xs.starts(with: xs.lazy.map { $0 }))
print(words.starts(with: ["pear", "fig"]), Countdown(n: 5).starts(with: [4, 3]), xs.startsTwice([5]), [1, 1].startsTwice([1]))
print(xs.elementsEqual(xs), xs.elementsEqual(ys), ys.elementsEqual(xs), [1, 2, 3].elementsEqual(1...3), (1...3).elementsEqual([1, 2]))
print(words.elementsEqual(["pear", "fig", "apple", "fig"]), Countdown(n: 3).elementsEqual([2, 1, 0]), Countdown(n: 3).elementsEqual(Countdown(n: 3)))
print(same(xs, xs.reversed().reversed()), same(points, [Point(x: 1, y: 2)]), same(Countdown(n: 2), 0..<2), same([Int](), [Int]()))
print(xs.lexicographicallyPrecedes(ys), ys.lexicographicallyPrecedes(xs), xs.lexicographicallyPrecedes(xs), [5, 3].lexicographicallyPrecedes(xs))
print(words.lexicographicallyPrecedes(["pear", "kiwi"]), [Word(text: "x")].lexicographicallyPrecedes([Word(text: "y")]), before(1...3, [1, 2, 4]), before(Countdown(n: 2), [1]))
print([Int]().lexicographicallyPrecedes([Int]()), [Int]().lexicographicallyPrecedes([0]), (1...3).lexicographicallyPrecedes(xs.lazy.map { $0 - 4 }))
