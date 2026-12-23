// error: an `AsyncSequence` operator's closure cannot `await` in rustyswift
// not-error: E0
struct Ticks: AsyncSequence {
    typealias Element = Int
    struct AsyncIterator: AsyncIteratorProtocol {
        var n = 0
        mutating func next() async -> Int? { n += 1; return n <= 3 ? n : nil }
    }
    func makeAsyncIterator() -> AsyncIterator { AsyncIterator() }
}

func slow(_ x: Int) async -> Int { x * 2 }

func run() async {
    for await x in Ticks().map({ await slow($0) }) { print(x) }
}
await run()
