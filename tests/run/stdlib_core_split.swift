// `split` written in RustySwift (`stdlib/Sequence.swift`, an `@_arrayLike extension Sequence`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.22): by a separator element or a predicate,
// with `maxSplits` and `omittingEmptySubsequences`, on arrays, slices, ranges and the program's
// sequences, through generic code and the program's own `extension Sequence`. The pieces are
// Arrays (Swift's are `ArraySlice`s; `Array($0)` prints them alike).

struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        n -= 1
        return n >= 0 ? n : nil
    }
}

func pieceCount<S: Sequence>(_ s: S, _ sep: S.Element) -> Int where S.Element: Equatable {
    s.split(separator: sep).count
}

extension Sequence where Element == Int {
    func evenSplitCount() -> Int {
        split(whereSeparator: { $0 % 2 == 0 }).count
    }
}

let xs = [1, 0, 2, 3, 0, 0, 4, 0]
print(xs.split(separator: 0).map { Array($0) }, xs.split(separator: 0, maxSplits: 1).map { Array($0) })
print(xs.split(separator: 0, omittingEmptySubsequences: false).map { Array($0) }, xs.split(separator: 0, maxSplits: 2, omittingEmptySubsequences: false).map { Array($0) })
print(xs.split(separator: 9).map { Array($0) }, [Int]().split(separator: 0).map { Array($0) }, [Int]().split(separator: 0, omittingEmptySubsequences: false).map { Array($0) })
print(xs.split(separator: 0, maxSplits: 0).map { Array($0) }, [0, 0].split(separator: 0, omittingEmptySubsequences: false).map { Array($0) })

let words = ["a", "-", "b", "c", "-", "-"]
let dash = "-"
print(words.split(separator: "-").map { Array($0) }, words.split(separator: dash, omittingEmptySubsequences: false).map { Array($0) })

print(xs.split(whereSeparator: { $0 == 0 }).map { Array($0) }, xs.split(maxSplits: 1, whereSeparator: { $0 > 2 }).map { Array($0) })
print(xs.split(omittingEmptySubsequences: false, whereSeparator: { $0 == 0 }).map { Array($0) })
print(xs.split(maxSplits: 1, omittingEmptySubsequences: false, whereSeparator: { $0 == 0 }).map { Array($0) })
let isZero: (Int) -> Bool = { $0 == 0 }
print(xs.split(whereSeparator: isZero).map { Array($0) }, words.split(whereSeparator: { $0 == "-" || $0 == "c" }).map { Array($0) })

// Ranges, slices, the program's sequences, generic code, the program's own extension
print((1...10).split(separator: 5).count, (1...10).split(whereSeparator: { $0 % 3 == 0 }).count, (0..<0).split(separator: 1).count)
print(xs[1...].split(separator: 0).count, Countdown(n: 6).split(separator: 3).map { $0.count })
print(pieceCount(xs, 0), pieceCount(1...9, 4), pieceCount(words, "b"), xs.evenSplitCount(), (1...7).evenSplitCount())
var total = 0
for piece in xs.split(separator: 0) {
    total += piece.count
}
print(total)
