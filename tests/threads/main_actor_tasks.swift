// `Task { }` in top-level code inherits the main actor (Swift 6), so in threaded mode it runs
// on the main thread, where the global variables live; nonisolated work still goes to the
// workers.

var log: [Int] = []
var total = 0

@MainActor func record(_ i: Int) {
    log.append(i)
    total += i
}

func square(_ i: Int) async -> Int { i * i }

var tasks: [Task<Void, Never>] = []
for i in 1...50 {
    tasks.append(Task {
        let s = await square(i)
        record(s)
    })
}
for t in tasks { await t.value }
print(log.count, total, log.sorted() == (1...50).map { $0 * $0 })
