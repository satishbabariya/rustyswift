// The Sequence algorithms written in RustySwift (`stdlib/Sequence.swift`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.13, §2.18, §2.19): `contains(where:)`,
// `allSatisfy(_:)`, `first(where:)`, `count(where:)`, `reduce(_:_:)`, `reduce(into:_:)`, `min()`,
// `max()`, `forEach(_:)`, `firstIndex(where:)`, `first`, `min(by:)`, `max(by:)`, `sorted()` and
// `sorted(by:)` on every kind of sequence, through generic code and in the program's own
// `extension Sequence`.

struct Item: Comparable {
    var name: String
    var rank: Int
    static func < (a: Item, b: Item) -> Bool { a.rank < b.rank }
}

struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        n -= 1
        return n >= 0 ? n : nil
    }
}

let xs = [5, 3, 8, 3, 9, 1]
let words = ["pear", "fig", "apple", "kiwi"]
let set: Set<Int> = [10, 20, 30]
let dict = ["a": 1, "b": 2]

// Arrays, ranges, Sets, Dictionaries, Strings, the program's sequences
print(xs.contains(where: { $0 > 8 }), xs.contains(where: { $0 > 9 }), [Int]().contains(where: { _ in true }))
print((1...10).contains(where: { $0 * $0 == 49 }), (0..<5).allSatisfy { $0 < 5 }, set.allSatisfy { $0 % 10 == 0 })
print(xs.first(where: { $0 > 4 })!, words.first(where: { $0.count == 5 })!, words.first(where: { $0.isEmpty }) == nil)
print(xs.count(where: { $0 == 3 }), "banana".count(where: { $0 == "a" }), set.count(where: { $0 > 15 }), (1...100).count(where: { $0 % 7 == 0 }))
print(xs.reduce(0, +), words.reduce("") { $0 + String($1.prefix(1)) }, (1...5).reduce(1, *), dict.reduce(0) { $0 + $1.value })
print(words.reduce(into: [:]) { (m: inout [Int: Int], w: String) in m[w.count, default: 0] += 1 }.sorted { $0.key < $1.key }.map { "\($0.key):\($0.value)" })
print(xs.min()!, xs.max()!, words.min()!, words.max()!, (3...7).min()!, set.max()!, "hello".max()!, [Double]().min() == nil)
print(Countdown(n: 4).contains(where: { $0 == 0 }), Countdown(n: 4).reduce(0, +), Countdown(n: 4).max()!, AnySequence([4, 2]).min()!)

// ties: the first of the equal elements, as Swift's
let items = [Item(name: "a", rank: 2), Item(name: "b", rank: 1), Item(name: "c", rank: 2), Item(name: "d", rank: 1)]
print(items.min()!.name, items.max()!.name)

// a predicate that stops early is not called again
var calls = 0
_ = xs.contains(where: { calls += 1; return $0 == 8 })
print("contains called", calls)
calls = 0
_ = (1...10).allSatisfy { calls += 1; return $0 != 4 }
print("allSatisfy called", calls)
calls = 0
_ = (1...1_000_000).first(where: { calls += 1; return $0 == 3 })
print("first called", calls)

// throwing closures
struct Stop: Error {}
func check(_ x: Int) throws -> Bool {
    if x == 8 { throw Stop() }
    return x == 1
}
do {
    print(try xs.contains(where: { try check($0) }))
} catch {
    print("caught", error is Stop)
}
do {
    print(try [5, 1, 8].first(where: { try check($0) })!)
} catch {
    print("caught")
}
// generic code
func summary<S: Sequence>(_ s: S) -> String where S.Element == Int {
    "\(s.contains(where: { $0 > 4 })) \(s.first(where: { $0 > 2 }) ?? -1) \(s.count(where: { $0 % 2 == 1 })) \(s.reduce(0, +)) \(s.min() ?? -1) \(s.max() ?? -1)"
}
print(summary(xs))
print(summary(1...6))
print(summary(Set([7])))
func smallest<C: Collection>(_ c: C) -> C.Element? where C.Element: Comparable { c.min() }
print(smallest(words)!, smallest(xs)!)

// the program's own `extension Sequence`
extension Sequence where Element == Int {
    func positives() -> Int { count(where: { $0 > 0 }) }
    func biggest() -> Int? { self.max() }
    func hasZero() -> Bool { contains(where: { $0 == 0 }) }
    func sum() -> Int { reduce(0, +) }
}
print(xs.positives(), (0...3).biggest()!, Countdown(n: 3).hasZero(), set.sum())

// a program's own member of the same name shadows the standard library's
extension Array where Element == Int {
    func allSatisfy(_ p: (Int) -> Bool) -> Bool { false }
}
print(xs.allSatisfy { _ in true }, (1...3).allSatisfy { _ in true })

// `forEach(_:)`, `firstIndex(where:)` and `first` (§2.18)
var total = 0
xs.forEach { total += $0 }
(1...4).forEach { total += $0 }
set.forEach { total += $0 }
dict.forEach { total += $0.value }
"abc".forEach { total += $0 == "b" ? 100 : 0 }
Countdown(n: 3).forEach { total += $0 }
print(total)
print(xs.firstIndex(where: { $0 == 3 })!, words.firstIndex(where: { $0.hasPrefix("k") })!, xs.firstIndex(where: { $0 > 100 }) == nil, (0..<10).firstIndex(where: { $0 * $0 > 50 })!)
print(xs.first!, words.first!, (4...9).first!, "swift".first!, [Int]().first == nil, Countdown(n: 2).first(where: { _ in true })!, AnySequence([7, 8]).first(where: { _ in true })!)
func firsts<S: Sequence>(_ s: S) -> String where S.Element == Int {
    var seen: [Int] = []
    s.forEach { seen.append($0) }
    return "\(seen) \(s.first(where: { $0 > 4 }) ?? -1)"
}
print(firsts(xs), firsts(1...6))
extension Sequence where Element == Int {
    func evens() -> [Int] {
        var out: [Int] = []
        forEach { if $0 % 2 == 0 { out.append($0) } }
        return out
    }
}
extension Array where Element == Int {
    func firstNegative() -> Int? { firstIndex(where: { $0 < 0 }) }
}
print(xs.evens(), Countdown(n: 5).evens(), [3, -1, -2].firstNegative()!)
// a throwing `forEach` stops at the element that threw, even on an endless sequence
struct Naturals: Sequence, IteratorProtocol {
    var n = 0
    mutating func next() -> Int? {
        n += 1
        return n
    }
}
var visited: [Int] = []
do {
    try Naturals().forEach {
        visited.append($0)
        _ = try check($0 + 5)
    }
} catch {
    print("caught", visited)
}
do {
    try (1...).forEach { _ = try check($0 * 2 + 4) }
} catch {
    print("caught endless range")
}

// `min(by:)`, `max(by:)`, `sorted()` and `sorted(by:)` (§2.19): the comparator borrows the
// elements it orders
let people = [Item(name: "a", rank: 3), Item(name: "b", rank: 1), Item(name: "c", rank: 3), Item(name: "d", rank: 1)]
print(people.min(by: { $0.rank < $1.rank })!.name, people.max(by: { $0.rank < $1.rank })!.name, [Int]().min(by: <) == nil)
print([3, 1, 2].min(by: >)!, (1...9).max(by: { $0 % 4 < $1 % 4 })!, set.min(by: <)!, "hello".max(by: <)!, dict.max(by: { $0.value < $1.value })!.key)
func byLength(_ a: String, _ b: String) -> Bool { a.count < b.count }
print(words.min(by: byLength)!, words.max(by: byLength)!, words.sorted(by: byLength))
print(xs.sorted(), (1...5).sorted(by: >), set.sorted(), "hello".sorted(), dict.sorted(by: { $0.key > $1.key }).map { $0.key }, [2.5, -1.0, 0.0].sorted())
print(people.sorted(by: { $0.rank < $1.rank }).map { $0.name }, people.sorted().map { $0.name }, Countdown(n: 4).sorted(), AnySequence([3, 1]).sorted(by: >))
func ordered<S: Sequence>(_ s: S) -> String where S.Element == Int {
    "\(s.sorted()) \(s.sorted(by: >)) \(s.min(by: >)!) \(s.max(by: >)!)"
}
print(ordered(xs), ordered(4...6))
extension Sequence where Element == String {
    func byLengthThenName() -> [String] { sorted(by: { $0.count != $1.count ? $0.count < $1.count : $0 < $1 }) }
    func longest() -> String? { self.max(by: { $0.count < $1.count }) }
}
print(["ccc", "bb", "a", "aa"].byLengthThenName(), Set(["x"]).longest()!)
