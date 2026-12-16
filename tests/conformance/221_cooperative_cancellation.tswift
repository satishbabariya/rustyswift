// Ownership: `copy` (valid Swift 5.9+) gives each worker task its own reference to the actor.
// Cooperative cancellation: long-running work checks `Task.isCancelled` or calls
// `Task.checkCancellation()` and stops early with a partial result. The parent cancels after
// the worker has made some progress, measured in steps the worker reports through an actor.
actor Progress {
    var steps = 0

    func step() { steps += 1 }
    func value() -> Int { steps }
}

func countPrimes(upTo limit: Int, progress: Progress) async -> (count: Int, finished: Bool) {
    var count = 0
    var n = 2
    while n <= limit {
        if Task.isCancelled {
            return (count, false)
        }
        var prime = true
        var d = 2
        while d * d <= n {
            if n % d == 0 {
                prime = false
                break
            }
            d += 1
        }
        if prime { count += 1 }
        n += 1
        await progress.step()
        await Task.yield()
    }
    return (count, true)
}

// left alone, the worker finishes
let p1 = Progress()
let full = Task { await countPrimes(upTo: 100, progress: copy p1) }
let r1 = await full.value
print("finished:", r1.finished, "primes:", r1.count, "steps:", await p1.value())

// cancelled part way: it stops at its next check, well before the end
let p2 = Progress()
let worker = Task { await countPrimes(upTo: 1_000_000, progress: copy p2) }
while await p2.value() < 50 {
    await Task.yield()
}
worker.cancel()
let r2 = await worker.value
let steps = await p2.value()
print("finished:", r2.finished, "stopped early:", steps < 1_000_000, "made progress:", steps >= 50)

// checkCancellation turns cancellation into an error
func drain(_ items: [Int]) async throws -> Int {
    var total = 0
    for item in items {
        try Task.checkCancellation()
        total += item
        await Task.yield()
    }
    return total
}

let drainer = Task { try await drain(Array(1...10)) }
print("sum:", try await drainer.value)
let cancelled = Task { try await drain(Array(1...10)) }
cancelled.cancel()
do {
    _ = try await cancelled.value
    print("not cancelled?")
} catch is CancellationError {
    print("drain cancelled")
} catch {
    print("unexpected:", error)
}

// a child of a cancelled task group sees the cancellation too
let seen = await withTaskGroup(of: Bool.self) { group in
    group.cancelAll()
    group.addTask { Task.isCancelled }
    var all: [Bool] = []
    for await s in group {
        all.append(s)
    }
    return all
}
print("child saw group cancellation:", seen)
