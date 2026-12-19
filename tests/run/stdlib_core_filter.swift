// `filter`, written in RustySwift (`stdlib/Sequence.swift`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.25), on arrays, slices, ranges and the program's
// sequences, with a closure and a function value, through generic code and the program's own
// `extension Sequence`, and with a predicate that throws.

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

func hasFourLetters(_ w: String) -> Bool {
    w.count == 4
}

func evens<S: Sequence>(_ s: S) -> [Int] where S.Element == Int {
    s.filter { $0 % 2 == 0 }
}

extension Sequence where Element == Int {
    func odds() -> [Int] {
        filter { $0 % 2 == 1 }
    }
}

let xs = [1, 4, 2, 7, 3, 8, 5]
let words = ["pear", "fig", "apple", "kiwi"]
let items = [Item(name: "a", rank: 2), Item(name: "b", rank: 9), Item(name: "c", rank: 4)]

print(xs.filter { $0 > 3 }, words.filter { $0.count == 4 }, items.filter { $0.rank > 3 }.map { $0.name })
print((1...10).filter { $0 % 3 == 0 }, (0..<0).filter { _ in true }, Countdown(n: 6).filter { $0 > 2 }, xs[2...].filter { $0 < 5 })
print(Array(stride(from: 0, to: 20, by: 5)).filter { $0 != 10 }, [Int]().filter { _ in true }, xs.filter { _ in false })
let isBig: (Int) -> Bool = { $0 > 3 }
print(xs.filter(isBig), evens(xs), evens(1...9), evens(Countdown(n: 5)), xs.odds(), (1...6).odds())
print(stride(from: 0, to: 20, by: 5).filter { $0 != 10 }, words.filter(hasFourLetters), (1...).prefix(9).filter { $0 > 6 })
var calls = 0
let kept = (1...5).filter { x in
    calls += 1
    return x != 3
}
print(kept, calls)

// a throwing predicate stops the loop, even over an endless sequence
enum Stop: Error {
    case at(Int)
}
var seen = 0
do {
    let kept = try (1...).filter { (x: Int) throws -> Bool in
        seen += 1
        if x > 3 {
            throw Stop.at(x)
        }
        return x % 2 == 1
    }
    print(kept)
} catch {
    print("stopped:", error, seen)
}
do {
    print(try Countdown(n: 5).filter { (x: Int) throws -> Bool in
        if x == 1 {
            throw Stop.at(x)
        }
        return x > 2
    })
} catch {
    print("stopped:", error)
}
