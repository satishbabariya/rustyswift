// Ownership: `copy` (valid Swift 5.9+) keeps the region for the line it builds.
// An `AsyncSequence` with its iterator nested, as Swift code usually writes it, and a protocol
// whose associated type is bound by a nested type of the same name.
struct Ticker: AsyncSequence {
    typealias Element = Int
    let count: Int
    let step: Int

    struct AsyncIterator: AsyncIteratorProtocol {
        let step: Int
        var remaining: Int
        var value = 0

        mutating func next() async -> Int? {
            guard remaining > 0 else { return nil }
            remaining -= 1
            await Task.yield()
            value += step
            return value
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(step: step, remaining: count)
    }
}

protocol Report {
    associatedtype Line: CustomStringConvertible
    func lines() -> [Line]
}

struct Sales: Report {
    struct Line: CustomStringConvertible {
        let total: Int
        let region: String
        var description: String { "\(region): \(total)" }
    }

    let totals: [String: Int]

    func lines() -> [Line] {
        var out: [Line] = []
        for region in totals.keys.sorted() {
            out.append(Line(total: totals[copy region]!, region: region))
        }
        return out
    }
}

func render<R: Report>(_ r: R) -> String {
    r.lines().map { "\($0)" }.joined(separator: ", ")
}

var collected: [Int] = []
for await v in Ticker(count: 4, step: 5) {
    collected.append(v)
}
print(collected)

var sum = 0
for await v in Ticker(count: 3, step: 2) where v > 2 {
    sum += v
}
print(sum)

let sales = Sales(totals: ["west": 30, "east": 12])
print(render(sales))
let line: Sales.Line = Sales.Line(total: 7, region: "north")
print(line)
