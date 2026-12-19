// The array-like slices and searches from the end, written in RustySwift (`stdlib/Sequence.swift`,
// an `@_arrayLike extension Sequence`; docs/design/proposals/stdlib-in-rustyswift.md §2.23):
// `last`, `last(where:)`, `lastIndex(where:)`, `prefix(while:)`, `drop(while:)`, `reversed()` and
// `chunks(ofCount:)` on arrays, slices, ranges and the program's sequences, through generic code
// and the program's own `extension Sequence`. They return Arrays (`Array(…)` prints Swift's
// slices alike).

struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        n -= 1
        return n >= 0 ? n : nil
    }
}

struct Item {
    var name: String
    var rank: Int
}

func lastEven<S: Sequence>(_ s: S) -> S.Element? where S.Element == Int {
    s.last(where: { $0 % 2 == 0 })
}

func leadingSmall<S: Sequence>(_ s: S) -> [Int] where S.Element == Int {
    Array(s.prefix(while: { $0 < 5 }))
}

extension Sequence where Element == Int {
    func afterSmall() -> [Int] {
        Array(drop(while: { $0 < 5 }))
    }
}

let xs = [1, 4, 2, 7, 3, 8, 5]
let words = ["pear", "fig", "apple", "kiwi"]
let items = [Item(name: "a", rank: 2), Item(name: "b", rank: 9), Item(name: "c", rank: 4)]

print(xs.last!, [Int]().last == nil, words.last!, (1...5).last!, xs[2...].last!)
print(xs.last(where: { $0 > 4 })!, xs.last(where: { $0 > 9 }) == nil, words.last(where: { $0.count == 4 })!, items.last(where: { $0.rank > 3 })!.name)
print(lastEven(xs)!, lastEven(1...9)!, lastEven(Countdown(n: 6))!, lastEven([1, 3]) == nil)
print(xs.lastIndex(where: { $0 < 4 })!, words.lastIndex(where: { $0.hasPrefix("p") })!, xs.lastIndex(where: { $0 > 100 }) == nil)
print(Array(xs.prefix(while: { $0 < 7 })), Array(xs.drop(while: { $0 < 7 })), Array(words.prefix(while: { $0.count > 3 })), Array(words.drop(while: { $0 != "apple" })))
print(Array(xs.prefix(while: { _ in true })), Array(xs.drop(while: { _ in true })), Array([Int]().prefix(while: { _ in true })), Array(xs.drop(while: { _ in false })))
print(Array((1...10).prefix(while: { $0 < 4 })), Array((1...10).drop(while: { $0 < 8 })), Array(xs[1...].drop(while: { $0 != 7 })))
print(leadingSmall(xs), leadingSmall(1...9), leadingSmall(Countdown(n: 3)), xs.afterSmall(), (3...7).afterSmall())
print(Array(xs.reversed()), Array(words.reversed()), Array((1...4).reversed()), Array([Int]().reversed()), Array(xs[4...].reversed()))
let isBig: (Int) -> Bool = { $0 > 3 }
print(xs.last(where: isBig)!, Array(xs.prefix(while: isBig)), Array(xs.drop(while: { !isBig($0) })))
for w in words.reversed() {
    print(w, terminator: " ")
}
print()

// swift-algorithms' `chunks(ofCount:)`
print(xs.chunks(ofCount: 3), words.chunks(ofCount: 2), (1...5).chunks(ofCount: 5), [Int]().chunks(ofCount: 2), Countdown(n: 3).chunks(ofCount: 1))
