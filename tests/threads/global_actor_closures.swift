// A global actor's own instance (`Ledger.shared`) and code isolated to it run on one executor,
// as in Swift; so do `{ @Ledger in … }` closures, closures for a `@Ledger () async` function type
// and `Task { @Ledger in … }`. A `static let shared` is one instance, made once.

@globalActor actor Ledger {
    static let shared = Ledger()
    var hits = 0
    func bump() { hits += 1 }
    func count() -> Int { hits }
}

enum Book { @Ledger static var total = 0 }

@Ledger func post() { Book.total += 1 }

let viaType: @Sendable @Ledger () async -> Void = { Book.total += 1 }
let viaAttr = { @Sendable @Ledger () async -> Void in Book.total += 1 }

func run(_ body: @escaping @Sendable @Ledger () async -> Void) async { await body() }

actor Tally {
    var seen = 0
    func add() { seen += 1 }
    // a child task is not isolated to the actor: `async let` reads `self`'s state through it
    func snapshot() async -> Int {
        async let n = self.seen
        return await n
    }
}

let tally = Tally()
await withTaskGroup(of: Void.self) { group in
    for _ in 1...100 {
        group.addTask { await post() }
        group.addTask { await Ledger.shared.bump() }
        group.addTask { await viaType() }
        group.addTask { await viaAttr() }
        group.addTask { await run { Book.total += 1 } }
        group.addTask { await Task { @Ledger in Book.total += 1 }.value }
        group.addTask { await tally.add() }
    }
}
print(await Ledger.shared.count(), await Book.total, await tally.snapshot())
