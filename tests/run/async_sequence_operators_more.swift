// AsyncSequence operators: captures, chaining, reuse of an operator's sequence, a throwing
// iterator (`for try await`), AsyncStream, generic `S: AsyncSequence`, class methods.
enum FeedError: Error { case broken(Int) }

struct Ticker: AsyncSequence {
    typealias Element = String
    let words: [String]
    let failAt: Int?
    struct AsyncIterator: AsyncIteratorProtocol {
        var i = 0
        let words: [String]
        let failAt: Int?
        mutating func next() async throws -> String? {
            if let f = failAt, i == f { throw FeedError.broken(i) }
            guard i < words.count else { return nil }
            defer { i += 1 }
            return words[i]
        }
    }
    func makeAsyncIterator() -> AsyncIterator { AsyncIterator(words: words, failAt: failAt) }
}

struct Point { var x: Int; var y: Int }

func sum<S: AsyncSequence>(_ s: S) async throws -> Int where S.Element == Int {
    try await s.reduce(0, +)
}

func lengths<S: AsyncSequence>(of s: S) async throws -> [Int] where S.Element == String {
    var out: [Int] = []
    for try await n in s.map({ $0.count }) { out.append(n) }
    return out
}

func run() async throws {
    let t = Ticker(words: ["alpha", "be", "gamma", "pi"], failAt: nil)
    let minLen = 3
    let long = t.filter { $0.count >= minLen }
    for try await w in long { print("long", w) }
    for try await w in long.map({ $0.uppercased() }) { print("again", w) }
    print(try await lengths(of: t))
    let first = try await t.first { $0.hasPrefix("g") }
    print(first ?? "none", try await t.contains("pi"), try await t.allSatisfy { !$0.isEmpty })
    print(try await t.min() ?? "", try await t.max() ?? "")
    let counts = try await t.reduce(into: [String: Int]()) { acc, w in acc[String(w.first!), default: 0] += 1 }
    print(counts.sorted { $0.key < $1.key })
    do {
        for try await w in Ticker(words: ["a", "b", "c"], failAt: 2).map({ $0 + "!" }) { print("got", w) }
    } catch FeedError.broken(let at) {
        print("broken at", at)
    }

    let stream = AsyncStream<Int> { c in
        for i in 1...6 { c.yield(i) }
        c.finish()
    }
    var seen = 0
    let pts = stream.map { Point(x: $0, y: $0 * $0) }.filter { $0.y % 2 == 0 }
    for await p in pts { seen += 1; print("pt", p.x, p.y) }
    print("seen", seen)
    let total = try await sum(Counter(n: 4).dropFirst())
    print("sum", total)
    let ok = await Counter(n: 5).contains { $0 > 4 }
    let none = await Counter(n: 5).drop(while: { $0 < 10 }).first(where: { _ in true })
    print(ok, none == nil)
}

struct Counter: AsyncSequence, AsyncIteratorProtocol {
    typealias Element = Int
    var n: Int
    var i = 0
    init(n: Int) { self.n = n }
    mutating func next() async -> Int? {
        guard i < n else { return nil }
        i += 1
        return i
    }
    func makeAsyncIterator() -> Counter { self }
}


struct Nums: AsyncSequence {
    typealias Element = Int
    let xs: [Int]
    struct AsyncIterator: AsyncIteratorProtocol {
        var xs: [Int]
        mutating func next() async -> Int? { xs.isEmpty ? nil : xs.removeFirst() }
    }
    func makeAsyncIterator() -> AsyncIterator { AsyncIterator(xs: xs) }
}

final class Filterer {
    var threshold = 2
    var prefix = "n"
    func labels(_ s: Nums) async -> [String] {
        var out: [String] = []
        for await l in s.filter({ $0 > self.threshold }).map({ "\(self.prefix)\($0)" }) { out.append(l) }
        return out
    }
}

func run3() async {
    let tag = "item"
    let s = Nums(xs: [1, 2, 3, 4])
    var labels: [String] = []
    for await l in s.map({ "\(tag)-\($0)" }) { labels.append(l) }
    print(labels, tag)
    let f = Filterer()
    print(await f.labels(s))
    f.threshold = 0
    print(await f.labels(Nums(xs: [5])))
    let doubled = s.map { $0 * 2 }
    var a: [Int] = [], b: [Int] = []
    for await x in doubled { a.append(x) }
    for await x in doubled.prefix(2) { b.append(x) }
    print(a, b, await doubled.reduce(0, +))
    let words = Nums(xs: [3, 1, 2]).compactMap { $0 == 1 ? nil : String(repeating: "x", count: $0) }
    for await w in words { print(w) }
    let it = s.dropFirst(2)
    var iter = it.makeAsyncIterator()
    while let v = await iter.next() { print("v", v) }
}
try await run()
await run3()
