// `prefix(_:)`, `suffix(_:)`, `dropFirst`, `dropLast` and `underestimatedCount`, written in
// RustySwift (`stdlib/Sequence.swift`; docs/design/proposals/stdlib-in-rustyswift.md §2.24), on
// arrays, ranges, strides and the program's sequences, through generic code and the program's own
// `extension Sequence`. The slices are Arrays here (`Array(…)` prints Swift's `ArraySlice`s
// alike); an Array's own return `ArraySlice`s.

struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        n -= 1
        return n >= 0 ? n : nil
    }
}

func ends<S: Sequence>(_ s: S) -> ([Int], [Int], [Int], [Int]) where S.Element == Int {
    (Array(s.prefix(2)), Array(s.suffix(2)), Array(s.dropFirst(2)), Array(s.dropLast(2)))
}

func estimate<S: Sequence>(_ s: S) -> Int {
    s.underestimatedCount
}

extension Sequence where Element == Int {
    func middle() -> [Int] {
        Array(dropFirst().dropLast())
    }
    func estimated() -> Int {
        underestimatedCount
    }
}

let xs = [1, 4, 2, 7, 3, 8, 5]
let words = ["pear", "fig", "apple", "kiwi"]

let r = 1...6
print(Array(r.prefix(3)), Array(r.prefix(0)), Array(r.prefix(10)), Array(r.suffix(2)), Array(r.suffix(0)), Array(r.suffix(9)))
print(Array(r.dropFirst()), Array(r.dropFirst(4)), Array(r.dropFirst(0)), Array(r.dropFirst(10)))
print(Array(r.dropLast()), Array(r.dropLast(4)), Array(r.dropLast(0)), Array(r.dropLast(10)))
print(Array((0..<0).dropFirst()), Array((0..<0).dropLast()), Array((0..<0).prefix(1)), Array((0..<0).suffix(1)))
print(Array((1...).prefix(4)), Array((1...).prefix(0)), Array(stride(from: 0, to: 20, by: 5).dropFirst()), Array(stride(from: 0, to: 20, by: 5).suffix(3)))
print(Array(Countdown(n: 5).prefix(2)), Array(Countdown(n: 5).suffix(2)), Array(Countdown(n: 5).dropFirst(3)), Array(Countdown(n: 5).dropLast(3)))
print(Array(Countdown(n: 3).dropFirst()), Array(Countdown(n: 3).dropLast()), Array(Countdown(n: 0).dropFirst()), Array(Countdown(n: 0).dropLast()))
print(ends(xs), ends(1...5), ends(Countdown(n: 4)), ends(Countdown(n: 1)))
print(ends(words.map { $0.count }), xs.middle(), (1...5).middle(), Countdown(n: 2).middle())
print(Array(xs.prefix(3)), Array(words.suffix(2)), Array(words.dropFirst(3)), Array(words.dropLast(3)))

// underestimatedCount: the count of a collection, 0 for a sequence that does not know its length
print(xs.underestimatedCount, (1...6).underestimatedCount, (0..<4).underestimatedCount, Set([1, 2, 3]).underestimatedCount, "héllo".underestimatedCount)
print(estimate(xs), estimate(1...3), estimate(Countdown(n: 3)), xs.estimated(), (5..<9).estimated(), [1: "a"].underestimatedCount)
