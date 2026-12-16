// `Task { }`: its value, cancellation, `Task.isCancelled`, `Task.checkCancellation()`.
enum JobError: Error {
    case invalid(Int)
}

func square(_ n: Int) async -> Int {
    await Task.yield()
    return n * n
}

func validated(_ n: Int) async throws -> Int {
    try Task.checkCancellation()
    if n < 0 { throw JobError.invalid(n) }
    return await square(n)
}

class Journal {
    var entries: [String] = []
    func note(_ s: String) { entries.append(s) }
}

// a task started from synchronous code runs once the main task suspends
func record(_ journal: Journal, _ s: String) {
    Task {
        journal.note(s)
    }
}

let t = Task {
    await square(7)
}
print("started")
print(await t.value)
print(await t.value + 1)

let failing = Task {
    try await validated(-2)
}
do {
    _ = try await failing.value
} catch JobError.invalid(let n) {
    print("invalid \(n)")
} catch {
    print("other")
}

let early = Task {
    try await validated(3)
}
early.cancel()
print(early.isCancelled)
do {
    print(try await early.value)
} catch is CancellationError {
    print("cancelled before it ran")
} catch {
    print("other")
}

let sleeper = Task {
    do {
        try await Task.sleep(nanoseconds: 60_000_000_000)
        return "woke up"
    } catch {
        return "interrupted: \(error)"
    }
}
await Task.yield()
sleeper.cancel()
print(await sleeper.value)

let poller = Task {
    var rounds = 0
    while !Task.isCancelled {
        rounds += 1
        await Task.yield()
    }
    return rounds > 0
}
await Task.yield()
poller.cancel()
print(await poller.value)

let journal = Journal()
record(copy journal, "first")
record(copy journal, "second")
let detached = Task.detached(priority: .background) {
    "detached done"
}
print(await detached.value)
print(journal.entries)
