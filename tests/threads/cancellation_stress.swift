// Cancellation under load: every round's counts are the same whatever the interleaving.

// cancelAll reaches every child, wherever it runs, and the children added after it
func cancelAllRound(_ children: Int) async -> (Int, Int) {
    await withTaskGroup(of: Bool.self) { group in
        for _ in 0..<children {
            group.addTask {
                while !Task.isCancelled {
                    await Task.yield()
                }
                return true
            }
        }
        group.cancelAll()
        group.addTask { Task.isCancelled }
        var seen = 0
        var cancelled = 0
        for await c in group {
            seen += 1
            if c { cancelled += 1 }
        }
        return (seen, cancelled)
    }
}

// a child's error cancels its siblings, which are asleep for a minute
struct Stop: Error {}
func errorRound(_ children: Int) async -> String {
    do {
        _ = try await withThrowingTaskGroup(of: Int.self) { group in
            for i in 0..<children {
                group.addTask {
                    if i == children / 2 { throw Stop() }
                    try await Task.sleep(nanoseconds: 60_000_000_000)
                    return i
                }
            }
            var n = 0
            for try await _ in group { n += 1 }
            return n
        }
        return "finished"
    } catch is Stop {
        return "stopped"
    } catch {
        return "other: \(error)"
    }
}

// cancelling a task handle wakes its sleep at once
func handleRound() async -> Bool {
    let t = Task.detached {
        do {
            try await Task.sleep(nanoseconds: 60_000_000_000)
            return false
        } catch {
            return error is CancellationError
        }
    }
    t.cancel()
    return await t.value
}

var totals = (0, 0)
for _ in 0..<20 {
    let (seen, cancelled) = await cancelAllRound(200)
    totals.0 += seen
    totals.1 += cancelled
}
print("cancelAll: \(totals.0) children finished, \(totals.1) saw the cancellation")

var stops = 0
for _ in 0..<20 {
    if await errorRound(100) == "stopped" { stops += 1 }
}
print("errors: \(stops) of 20 groups stopped")

var woken = 0
for _ in 0..<50 {
    if await handleRound() { woken += 1 }
}
print("handles: \(woken) of 50 sleeps cancelled")

// async let children are cancelled when their scope ends without awaiting them
func unawaited() async -> Int {
    async let slow: Int = {
        do {
            try await Task.sleep(nanoseconds: 60_000_000_000)
            return 1
        } catch {
            return 0
        }
    }()
    return 7
}
var sevens = 0
for _ in 0..<20 { sevens += await unawaited() }
print("async let: \(sevens)")
