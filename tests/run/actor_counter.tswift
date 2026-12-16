// Actors: state reached with `await` from outside, `nonisolated` members, and re-entrancy:
// while a method is suspended at an `await`, other tasks run on the same actor.
func fetch(_ amount: Int) async -> Int {
    await Task.yield()
    return amount
}

func slowFetch(_ amount: Int) async -> Int {
    for _ in 0..<3 {
        await Task.yield()
    }
    return amount
}

actor Account {
    let owner: String
    var balance = 0
    var log: [String] = []

    init(owner: String) {
        self.owner = owner
    }

    // `balance += await …` reads `balance` after the suspension: no update is lost
    func deposit(_ amount: Int, from who: String) async {
        log.append("\(who) starts")
        balance += await fetch(amount)
        log.append("\(who) done, balance \(balance)")
    }

    // reads `balance`, suspends, then writes from the stale copy: another task's deposit
    // made in between is overwritten (Swift's actors are re-entrant)
    func staleDeposit(_ amount: Int) async -> String {
        let before = balance
        let extra = await slowFetch(amount)
        let now = balance
        balance = before + extra
        return "saw \(before), then \(now), wrote \(balance)"
    }

    func count() -> Int { log.count }

    nonisolated func describe() -> String {
        "account of \(owner)"
    }
}

let account = Account(owner: "kim")
print(account.describe(), account.owner)

let a = copy account
let b = copy account
let first = Task { await a.deposit(10, from: "a") }
let second = Task { await b.deposit(5, from: "b") }
await first.value
await second.value
print(await account.balance)
print(await account.log)
print(await account.count())

let c = copy account
let racer = Task { await c.deposit(100, from: "racer") }
print(await account.staleDeposit(1))
await racer.value
print(await account.balance)

// actor methods calling each other on `self` need no `await`; another actor's state does
actor Ledger {
    var entries: [Int] = []
    func record(_ n: Int) { entries.append(n) }
    func recordAll(_ ns: [Int]) {
        for n in ns { record(n) }
    }
    func total(with other: Ledger) async -> Int {
        let mine = entries.reduce(0, +)
        let theirs = await other.entries.reduce(0, +)
        return mine + theirs
    }
}
let l1 = Ledger()
let l2 = Ledger()
await l1.recordAll([1, 2, 3])
await l2.record(10)
print(await l1.total(with: l2))
