// An async processing pipeline with retries: each stage is an async throwing function,
// a flaky stage fails a fixed number of times before succeeding, and a retry helper takes
// an async closure. Everything runs sequentially, so the output is fixed.
// Ownership: the retried closure passes `copy` of what it captures (valid Swift 5.9+).
enum StageError: Error, CustomStringConvertible {
    case transient(stage: String, attempt: Int)
    case fatal(String)

    var description: String {
        switch self {
        case .transient(let stage, let attempt): return "transient failure in \(stage) (attempt \(attempt))"
        case .fatal(let why): return "fatal: \(why)"
        }
    }
}

final class FlakyCounter {
    var failuresLeft: Int
    var attempts = 0
    init(failures: Int) { failuresLeft = failures }
}

func parse(_ line: String) async throws -> [Int] {
    await Task.yield()
    var out: [Int] = []
    for part in line.split(separator: ",") {
        guard let n = Int(part) else { throw StageError.fatal("bad number '\(part)'") }
        out.append(n)
    }
    return out
}

func enrich(_ values: [Int], _ counter: FlakyCounter) async throws -> [Int] {
    counter.attempts += 1
    if counter.failuresLeft > 0 {
        counter.failuresLeft -= 1
        throw StageError.transient(stage: "enrich", attempt: counter.attempts)
    }
    return values.map { $0 * 10 }
}

func summarize(_ values: [Int]) async -> String {
    let total = values.reduce(0, +)
    return "\(values.count) values, total \(total)"
}

func retry<T>(_ limit: Int, _ op: () async throws -> T) async throws -> T {
    var lastError: StageError? = nil
    for _ in 0..<limit {
        do {
            return try await op()
        } catch StageError.transient(let stage, let attempt) {
            print("  retrying after \(stage) attempt \(attempt)")
            lastError = StageError.transient(stage: stage, attempt: attempt)
        }
    }
    throw lastError ?? StageError.fatal("no attempts")
}

func run(_ line: String, failures: Int, limit: Int) async -> String {
    let counter = FlakyCounter(failures: failures)
    do {
        let parsed = try await parse(line)
        let enriched = try await retry(limit) { try await enrich(copy parsed, copy counter) }
        return await summarize(enriched)
    } catch {
        return "pipeline failed: \(error)"
    }
}

print(await run("1,2,3", failures: 0, limit: 3))
print(await run("4,5", failures: 2, limit: 3))
print(await run("6", failures: 5, limit: 2))
print(await run("7,x,9", failures: 0, limit: 3))
