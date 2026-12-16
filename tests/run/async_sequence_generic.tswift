// Ownership: `copy` (valid Swift 5.9+) keeps a sequence for a second use.
// `S: AsyncSequence` as a generic constraint: user conformances (a throwing one, a class), a
// generic adapter with a nested iterator over `Base.AsyncIterator`, `some AsyncSequence`,
// streams, and same-type requirements on associated types.
struct Countdown: AsyncSequence {
    typealias Element = Int
    let start: Int

    struct AsyncIterator: AsyncIteratorProtocol {
        var current: Int

        mutating func next() async -> Int? {
            if current <= 0 { return nil }
            current -= 1
            return current + 1
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(current: start)
    }
}

enum ParseError: Error { case bad(String) }

struct Lines: AsyncSequence {
    typealias Element = Int
    let lines: [String]

    struct AsyncIterator: AsyncIteratorProtocol {
        var lines: [String]
        var index = 0

        mutating func next() async throws -> Int? {
            guard index < lines.count else { return nil }
            let line = lines[index]
            index += 1
            guard let n = Int(line) else { throw ParseError.bad(line) }
            return n
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(lines: copy lines)
    }
}

func sum<S: AsyncSequence>(_ s: S) async throws -> Int where S.Element == Int {
    var total = 0
    for try await x in s {
        total += x
    }
    return total
}

func first<S: AsyncSequence>(_ s: S) async throws -> S.Element? {
    var it = s.makeAsyncIterator()
    return try await it.next()
}

func count(_ s: some AsyncSequence) async throws -> Int {
    var n = 0
    for try await _ in s {
        n += 1
    }
    return n
}

struct Doubled<Base: AsyncSequence>: AsyncSequence where Base.Element == Int {
    typealias Element = Int
    let base: Base

    struct AsyncIterator: AsyncIteratorProtocol {
        var inner: Base.AsyncIterator

        mutating func next() async throws -> Int? {
            guard let x = try await inner.next() else { return nil }
            return x * 2
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(inner: base.makeAsyncIterator())
    }
}

func collect<S: AsyncSequence>(_ s: S) async throws -> [S.Element] {
    var out: [S.Element] = []
    for try await x in s {
        out.append(x)
    }
    return out
}

final class Pair: AsyncSequence {
    typealias Element = Int
    let a: Int
    let b: Int
    init(_ a: Int, _ b: Int) {
        self.a = a
        self.b = b
    }

    struct AsyncIterator: AsyncIteratorProtocol {
        var rest: [Int]

        mutating func next() async -> Int? {
            rest.isEmpty ? nil : rest.removeFirst()
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(rest: [a, b])
    }
}

protocol Container {
    associatedtype Item
    func items() -> [Item]
}

struct Bag: Container {
    let v: Int
    func items() -> [Int] { [v, v] }
}

func total<C: Container>(_ c: C) -> Int where C.Item == Int {
    var t = 0
    for x in c.items() { t += x }
    return t
}

let c = Countdown(start: 3)
print(try await first(copy c) ?? -1)
print(try await sum(copy c))
print(try await count(Countdown(start: 4)))
// the concrete loop still needs no `try`
for await x in c {
    print(x)
}
do {
    print(try await count(Lines(lines: ["1", "x"])))
} catch {
    print("error:", error)
}
print(try await sum(Lines(lines: ["4", "5"])))
print(try await collect(Doubled(base: Countdown(start: 3))))
print(try await collect(Doubled(base: Doubled(base: Countdown(start: 2)))))
print(try await collect(Pair(7, 8)))
let stream = AsyncStream<Int> { c in
    c.yield(10)
    c.finish()
}
print(try await collect(Doubled(base: stream)))
let (thrown, sink) = AsyncThrowingStream.makeStream(of: Int.self)
sink.yield(1)
sink.finish(throwing: ParseError.bad("late"))
do {
    _ = try await collect(thrown)
} catch {
    print("error:", error)
}
print(total(Bag(v: 3)))
