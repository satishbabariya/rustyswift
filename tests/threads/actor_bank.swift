// Transfers between actors on several workers: each account is an actor, so its balance is
// touched by one job at a time on whatever worker runs it; a transfer withdraws on one actor,
// then deposits on the other after a suspension. The total is conserved, and no transfer
// overdraws an account.

actor Account {
    let id: Int
    var balance: Int
    var history: [Int] = []
    init(id: Int, balance: Int) {
        self.id = id
        self.balance = balance
    }
    func withdraw(_ amount: Int) -> Bool {
        if balance < amount { return false }
        balance -= amount
        history.append(-amount)
        return true
    }
    func deposit(_ amount: Int) {
        balance += amount
        history.append(amount)
    }
    func transfer(_ amount: Int, to other: Account) async -> Bool {
        guard withdraw(amount) else { return false }
        await Task.yield()
        await other.deposit(amount)
        return true
    }
}

let accounts = (0..<8).map { Account(id: $0, balance: 1000) }
let done = await withTaskGroup(of: Int.self) { group in
    for t in 0..<64 {
        group.addTask {
            var ok = 0
            for k in 0..<50 {
                let from = accounts[(t + k) % 8]
                let to = accounts[(t * 3 + k + 1) % 8]
                if from === to { continue }
                if await from.transfer((t + k) % 17 + 1, to: to) { ok += 1 }
            }
            return ok
        }
    }
    var n = 0
    for await ok in group { n += ok }
    return n
}
var total = 0
var moves = 0
var negative = false
for a in accounts {
    let b = await a.balance
    total += b
    if b < 0 { negative = true }
    moves += await a.history.count
}
print("total:", total)
print("no overdraft:", !negative)
print("moves match:", moves == 2 * done)
