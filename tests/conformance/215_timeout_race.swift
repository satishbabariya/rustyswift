// Ownership: `copy` (valid Swift 5.9+) gives the operation closure its own copy of the symbol.
// A timeout built from a throwing task group: the operation races a sleeping child that
// throws. Whichever finishes first decides the result, and `cancelAll` stops the other one.
// The durations are far apart (1 ms against 50 ms), so the winner never depends on timing.
enum TimeoutError: Error, CustomStringConvertible {
    case timedOut(Int)

    var description: String {
        switch self {
        case .timedOut(let ms): return "timed out after \(ms) ms"
        }
    }
}

func withTimeout<T>(milliseconds: Int, _ operation: @escaping @Sendable () async throws -> T) async throws -> T {
    try await withThrowingTaskGroup(of: T.self) { group in
        group.addTask { try await operation() }
        group.addTask {
            try await Task.sleep(nanoseconds: UInt64(milliseconds) * 1_000_000)
            throw TimeoutError.timedOut(milliseconds)
        }
        let first = try await group.next()!
        group.cancelAll()
        return first
    }
}

func fetchQuote(_ symbol: String, delayMs: Int) async throws -> Int {
    try await Task.sleep(nanoseconds: UInt64(delayMs) * 1_000_000)
    return symbol.count * 100
}

func report(_ symbol: String, delayMs: Int, limitMs: Int) async {
    do {
        let price = try await withTimeout(milliseconds: limitMs) {
            try await fetchQuote(copy symbol, delayMs: delayMs)
        }
        print("\(symbol): \(price)")
    } catch let e as TimeoutError {
        print("\(symbol): \(e)")
    } catch {
        print("\(symbol): failed with \(error)")
    }
}

await report("ACME", delayMs: 1, limitMs: 50)
await report("GLOBEX", delayMs: 50, limitMs: 1)
await report("INITECH", delayMs: 0, limitMs: 50)

// the loser is cancelled, not left running: the slow fetch sees the cancellation before the
// group returns (a group waits for all of its children)
actor Log {
    var entries: [String] = []

    func add(_ entry: String) {
        entries.append(entry)
    }
}

let log = Log()
do {
    _ = try await withTimeout(milliseconds: 2) { [log] in
        do {
            return try await fetchQuote("SLOW", delayMs: 10_000)
        } catch is CancellationError {
            await log.add("slow fetch cancelled")
            throw CancellationError()
        }
    }
} catch {
    print("slow fetch: \(error)")
}
print(await log.entries)
