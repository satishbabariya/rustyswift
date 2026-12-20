// Each global actor has its own queue in threaded mode: code isolated to `Ledger` and code
// isolated to `Audit` run one job at a time each, on any worker, and the main actor's on the
// main thread. Their isolated variables live behind their actor.

@globalActor actor Ledger {
    static let shared = Ledger()
}

@globalActor actor Audit {
    static let shared = Audit()
}

enum Book {
    @Ledger static var entries: [Int] = []
    @Ledger static var sum = 0
    @Audit static var checks = 0
    @MainActor static var mainHits = 0
}

@Ledger func post(_ v: Int) {
    Book.entries.append(v)
    Book.sum += v
}

@Ledger func postSlowly(_ v: Int) async {
    let before = Book.sum
    await Task.yield()
    // reentrant: other `Ledger` jobs may have run meanwhile
    Book.sum += v
    Book.entries.append(v)
    _ = before
    await audit()
}

@Audit func audit() {
    Book.checks += 1
}

@MainActor func hitMain() {
    Book.mainHits += 1
}

@Ledger func ledgerTotals() -> (Int, Int) { (Book.entries.count, Book.sum) }
@Audit func auditCount() -> Int { Book.checks }

func work(_ i: Int) async {
    await post(i)
    await postSlowly(i)
    await hitMain()
}

await withTaskGroup(of: Void.self) { group in
    for i in 1...200 {
        group.addTask { await work(i) }
    }
}
let detached = (1...50).map { i in Task.detached { await work(i) } }
for d in detached { await d.value }
let (count, total) = await ledgerTotals()
print(count, total, await auditCount(), Book.mainHits)
