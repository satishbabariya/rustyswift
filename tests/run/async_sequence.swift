// Ownership: `consuming` (valid Swift 5.9+) lets `makeAsyncIterator` move the lines out.
// A user `AsyncSequence`: `for await` calls `makeAsyncIterator()` and the iterator's async
// `next()`; a throwing `next()` is read with `for try await`.
struct CountdownIterator: AsyncIteratorProtocol {
    var current: Int

    mutating func next() async -> Int? {
        if current <= 0 { return nil }
        await Task.yield()
        current -= 1
        return current + 1
    }
}

struct Countdown: AsyncSequence {
    typealias Element = Int
    typealias AsyncIterator = CountdownIterator
    let start: Int

    func makeAsyncIterator() -> CountdownIterator {
        CountdownIterator(current: start)
    }
}

for await x in Countdown(start: 3) where x != 2 {
    print(x)
}

outer: for await a in Countdown(start: 2) {
    for await b in Countdown(start: 3) {
        if b == 2 { continue outer }
        print(a, b)
    }
}

enum ParseError: Error { case bad(String) }

struct LineIterator: AsyncIteratorProtocol {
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

struct Lines: AsyncSequence {
    typealias Element = Int
    let lines: [String]

    consuming func makeAsyncIterator() -> LineIterator {
        LineIterator(lines: lines)
    }
}

func sum(_ lines: [String]) async -> String {
    var total = 0
    do {
        for try await n in Lines(lines: lines) {
            total += n
        }
        return "sum \(total)"
    } catch ParseError.bad(let l) {
        return "bad line '\(l)' after \(total)"
    } catch {
        return "error"
    }
}

print(await sum(["1", "2", "3"]))
print(await sum(["1", "x", "3"]))

// `for x in await f()` is an ordinary loop over an awaited array
func load() async -> [Int] { [7, 8] }
for x in await load() {
    print(x)
}
