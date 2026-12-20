// Swift's AsyncSequence operators and reductions on a program's own AsyncSequence.
// warning: no calls to throwing functions occur within 'try' expression
struct Counter: AsyncSequence {
    typealias Element = Int
    let limit: Int
    struct AsyncIterator: AsyncIteratorProtocol {
        var n = 0
        let limit: Int
        mutating func next() async -> Int? {
            guard n < limit else { return nil }
            n += 1
            return n
        }
    }
    func makeAsyncIterator() -> AsyncIterator { AsyncIterator(limit: limit) }
}

func run() async throws {
    for await x in Counter(limit: 3) { print("plain", x) }
    for await x in Counter(limit: 10).filter({ $0 % 2 == 0 }) { print("even", x) }
    for await s in Counter(limit: 3).map({ "#\($0)" }) { print(s) }
    for await x in Counter(limit: 6).compactMap({ $0 % 3 == 0 ? $0 * 10 : nil }) { print("cm", x) }
    for await x in Counter(limit: 100).prefix(2) { print("prefix", x) }
    for await x in Counter(limit: 5).dropFirst(3) { print("drop", x) }
    for await x in Counter(limit: 10).prefix(while: { $0 < 3 }) { print("pw", x) }
    let total = try await Counter(limit: 4).reduce(0, +)
    let found = await Counter(limit: 9).first(where: { $0 > 4 })
    let has = await Counter(limit: 3).contains(2)
    print(total, found ?? -1, has)
    var collected: [Int] = []
    for await x in Counter(limit: 20).filter({ $0 % 3 == 0 }).map({ $0 * 2 }).prefix(3) { collected.append(x) }
    print(collected)
}
try await run()
