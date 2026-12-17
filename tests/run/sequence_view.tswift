// `extension Sequence` members lowered once, for every `__S: SequenceView` (#372): they reach
// Arrays, Strings, ranges, Sets, Dictionaries, lazy and type-erased sequences, class sequences,
// the program's own sequences, and generic code, without copying the receiver.

extension Sequence where Element == String {
    func csv() -> String { joined(separator: ",") }
}
extension Sequence where Element: Comparable {
    func top() -> Element? { sorted().last }
    func biggest() -> Element? { self.max() }
}
extension Sequence where Element: Hashable {
    func uniq() -> Int { Set(self).count }
    func groups() -> Int { Dictionary(grouping: self, by: { $0 }).count }
}
extension Sequence where Element == Character {
    func vowels() -> Int {
        var n = 0
        for c in self where "aeiou".contains(c) { n += 1 }
        return n
    }
}
extension Sequence {
    var size: Int {
        var n = 0
        for _ in self { n += 1 }
        return n
    }
    func me() -> Self { self }
    func steps() -> Int {
        var it = makeIterator()
        var n = 0
        while let _ = it.next() { n += 1 }
        return n
    }
    func offsets() -> [Int] {
        var r: [Int] = []
        for (i, _) in enumerated() { r.append(i) }
        return r
    }
    func tail() -> [Element] { Array(dropFirst()) }
    func any(_ p: (Element) -> Bool) -> Bool { contains(where: p) }
    func zipped<T: Sequence>(_ o: T) -> Int {
        var n = 0
        for _ in zip(self, o) { n += 1 }
        return n
    }
    func firstLazily() -> Element? { lazy.filter { _ in true }.first(where: { _ in true }) }
    func estimate() -> Int { underestimatedCount }
}

print(["a", "b"].csv(), [3, 1, 2].top()!, "zebra".biggest()!, [1, 1, 2].uniq(), (1...4).groups())
print([1, 2, 3].size, "abc".size, (1..<4).me(), [1, 2].steps(), "xyz".offsets(), (1...3).tail(), [1, 2].any { $0 > 1 })
print([1, 2, 3].zipped(["a", "b"]), [7, 8].firstLazily()!, [1, 2].estimate(), "education".vowels())

// the same member on every kind of sequence
let set: Set<Int> = [4]
print(set.size, ["k": 1].size, AnySequence([1, 2]).size, AnyIterator([1].makeIterator()).size, [1, 2, 3].lazy.map { $0 }.size)

final class Bag: Sequence {
    var items = [10, 20]
    func makeIterator() -> IndexingIterator<[Int]> { items.makeIterator() }
}
struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        n -= 1
        return n >= 0 ? n : nil
    }
}
print(Bag().size, Countdown(n: 3).size, Countdown(n: 3).tail())

// generic code
extension Sequence where Element == Int {
    func total() -> Int { reduce(0, +) }
}
func twice<S: Sequence>(_ s: S) -> Int where S.Element == Int { s.total() * 2 }
func sizeOf<C: Collection>(_ c: C) -> Int { c.size }
print(twice([1, 2]), twice(1...3), sizeOf("abcd"), sizeOf([1]))

// a member of the same name in `extension Collection` wins on a collection, as in Swift
extension Sequence {
    func kind() -> String { "sequence" }
    func showKind() -> String { "<" + kind() + ">" }
}
extension Collection {
    func kind() -> String { "collection" }
}
extension Array {
    func kind() -> String { "array" }
}
print([1].kind(), "a".kind(), (1...2).kind(), Countdown(n: 1).kind(), AnySequence([1]).kind(), [1].showKind())
