// Ownership: `copy` (valid Swift 5.9+) shares the predicate with the iterator and lets the filter
// test an element it then returns.
// Generic async adapters: a filter and a running total that work over any `AsyncSequence`.
// Each one nests its iterator over `Base.AsyncIterator`. They are driven by a stream and by a
// custom sequence, and a generic `describe` consumes them.
struct Filtered<Base: AsyncSequence>: AsyncSequence {
    typealias Element = Base.Element
    let base: Base
    let isIncluded: (Base.Element) -> Bool

    struct AsyncIterator: AsyncIteratorProtocol {
        var inner: Base.AsyncIterator
        let isIncluded: (Base.Element) -> Bool

        mutating func next() async throws -> Base.Element? {
            while let x = try await inner.next() {
                if isIncluded(copy x) {
                    return x
                }
            }
            return nil
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(inner: base.makeAsyncIterator(), isIncluded: copy isIncluded)
    }
}

struct RunningTotal<Base: AsyncSequence>: AsyncSequence where Base.Element == Int {
    typealias Element = Int
    let base: Base

    struct AsyncIterator: AsyncIteratorProtocol {
        var inner: Base.AsyncIterator
        var total = 0

        mutating func next() async throws -> Int? {
            guard let x = try await inner.next() else { return nil }
            total += x
            return total
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(inner: base.makeAsyncIterator())
    }
}

struct Words: AsyncSequence {
    typealias Element = String
    let text: String

    struct AsyncIterator: AsyncIteratorProtocol {
        var words: [String]

        mutating func next() async -> String? {
            words.isEmpty ? nil : words.removeFirst()
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(words: text.split(separator: " ").map { String($0) })
    }
}

func describe<S: AsyncSequence>(_ label: String, _ s: S) async throws -> String {
    var parts: [String] = []
    for try await x in s {
        parts.append("\(x)")
    }
    return label + ": " + parts.joined(separator: " ")
}

let readings = AsyncStream<Int> { continuation in
    for r in [3, -1, 4, -1, 5, 9, -2, 6] {
        continuation.yield(r)
    }
    continuation.finish()
}
let positive = Filtered(base: readings, isIncluded: { $0 > 0 })
print(try await describe("totals", RunningTotal(base: positive)))

let words = Words(text: "the quick brown fox jumps over the lazy dog")
print(try await describe("long words", Filtered(base: words, isIncluded: { $0.count > 3 })))

// a non-generic loop over the custom sequence needs no `try`
var letters = 0
for await w in Words(text: "async sequences compose") {
    letters += w.count
}
print("letters:", letters)
