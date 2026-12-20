// Code isolated to a global actor, reached with `await` from tasks on other workers: in
// threaded mode the task moves to the main thread for it (stage 3 runs every global actor's
// code there), so the actor's state is only ever touched by one job at a time.

@globalActor actor Ledger {
    static let shared = Ledger()
}

enum Stats {
    @MainActor static var hits = 0
    @MainActor static func hit() -> Int {
        hits += 1
        return hits
    }
}

enum Book {
    @Ledger static var entries: [Int] = []
}
@Ledger func post(_ v: Int) { Book.entries.append(v) }
@Ledger func posted() -> Int { Book.entries.count }

func work(_ i: Int) async -> Int {
    var x = i
    for _ in 0..<1000 { x = (x * 31 + 7) % 1009 }
    _ = await Stats.hit()
    await post(x)
    return x
}

let sum = await withTaskGroup(of: Int.self) { group in
    for i in 0..<200 {
        group.addTask { await work(i) }
    }
    var s = 0
    for await v in group { s += v }
    return s
}
let detached = (0..<50).map { i in Task.detached { await work(i) } }
var more = 0
for d in detached { more += await d.value }
let total = await MainActor.run { Stats.hits }
print(sum, more, total, await posted(), await Stats.hit())
