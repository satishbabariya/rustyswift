// `withCheckedContinuation` / `withCheckedThrowingContinuation`: the body runs at once, and
// the call waits until the continuation is resumed (here by another task, or by the body).
// Resuming twice traps, as in Swift.
// trap: SWIFT TASK CONTINUATION MISUSE
enum Bad: Error { case boom }

func fetch(_ id: Int) async -> String {
    await withCheckedContinuation { continuation in
        Task {
            await Task.yield()
            continuation.resume(returning: "item \(id)")
        }
    }
}

func load(_ ok: Bool) async throws -> Int {
    try await withCheckedThrowingContinuation { c in
        if ok { c.resume(returning: 5) } else { c.resume(throwing: Bad.boom) }
    }
}

func pause() async {
    await withCheckedContinuation { (c: CheckedContinuation<Void, Never>) in
        c.resume()
    }
}

print(await fetch(7))
print(try await load(true))
do {
    _ = try await load(false)
} catch {
    print("load failed:", error)
}
await pause()
print("resumed")
let n: Int = await withCheckedContinuation { c in
    c.resume(returning: 1)
    c.resume(returning: 2)
}
print("unreachable", n)
