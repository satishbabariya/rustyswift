// Ownership: account ids used again are passed as `copy id` (valid Swift 5.9+ on locals).
// A bank with error handling: typed errors with payloads and descriptions, transfers that
// validate before mutating, a batch that stops at the first failure and reports it, defer for
// audit logging, try? for optional lookups, and monthly interest in integer cents.
enum BankError: Error, CustomStringConvertible, Equatable {
    case noSuchAccount(String)
    case insufficientFunds(account: String, balance: Int, needed: Int)
    case frozen(String)
    case invalidAmount(Int)

    var description: String {
        switch self {
        case .noSuchAccount(let id): return "no account \(id)"
        case let .insufficientFunds(id, balance, needed): return "\(id) has \(balance), needs \(needed)"
        case .frozen(let id): return "\(id) is frozen"
        case .invalidAmount(let a): return "invalid amount \(a)"
        }
    }
}

struct Account {
    let id: String
    var balance: Int
    var overdraftLimit = 0
    var frozen = false
}

enum Op {
    case deposit(String, Int)
    case withdraw(String, Int)
    case transfer(String, String, Int)
    case freeze(String)
}

struct Bank {
    var accounts: [String: Account] = [:]
    var audit: [String] = []

    mutating func open(_ id: String, _ initial: Int, overdraft: Int = 0) {
        accounts[copy id] = Account(id: id, balance: initial, overdraftLimit: overdraft)
    }

    func account(_ id: String) throws(BankError) -> Account {
        guard let a = accounts[copy id] else {
            throw .noSuchAccount(id)
        }
        return a
    }

    func checkWithdrawal(_ a: Account, _ amount: Int) throws(BankError) {
        if amount <= 0 {
            throw .invalidAmount(amount)
        }
        if a.frozen {
            throw .frozen(a.id)
        }
        if a.balance + a.overdraftLimit < amount {
            throw .insufficientFunds(account: a.id, balance: a.balance, needed: amount)
        }
    }

    mutating func apply(_ op: Op) throws(BankError) {
        let label = "\(op)"
        var outcome = "failed"
        defer {
            audit.append("\(label) -> \(outcome)")
        }
        switch op {
        case .deposit(let id, let amount):
            guard amount > 0 else { throw .invalidAmount(amount) }
            var a = try account(copy id)
            a.balance += amount
            accounts[id] = a
        case .withdraw(let id, let amount):
            var a = try account(copy id)
            try checkWithdrawal(copy a, amount)
            a.balance -= amount
            accounts[id] = a
        case .transfer(let from, let to, let amount):
            var src = try account(copy from)
            var dst = try account(copy to)
            try checkWithdrawal(copy src, amount)
            src.balance -= amount
            dst.balance += amount
            accounts[from] = src
            accounts[to] = dst
        case .freeze(let id):
            var a = try account(copy id)
            a.frozen = true
            accounts[id] = a
        }
        outcome = "ok"
    }

    mutating func runBatch(_ ops: [Op]) -> (applied: Int, error: BankError?) {
        var applied = 0
        for op in ops {
            do {
                try apply(op)
                applied += 1
            } catch {
                return (applied, error)
            }
        }
        return (applied, nil)
    }

    mutating func addInterest(basisPoints: Int) {
        for id in accounts.keys.sorted() {
            let balance = accounts[copy id]!.balance
            if balance > 0 {
                accounts[id]!.balance += balance * basisPoints / 10_000
            }
        }
    }

    func statement() -> String {
        accounts.keys.sorted().map { "\($0)=\(accounts[$0]!.balance)" }.joined(separator: " ")
    }
}

var bank = Bank()
bank.open("alice", 10_000)
bank.open("bob", 2_500, overdraft: 1_000)
bank.open("carol", 0)
let batch1: [Op] = [
    .deposit("carol", 700), .transfer("alice", "bob", 4_000), .withdraw("bob", 7_000),
    .transfer("bob", "carol", 400), .withdraw("carol", 50),
]
let r1 = bank.runBatch(batch1)
print(r1.applied, r1.error.map { "\($0)" } ?? "none")
print(bank.statement())
let batch2: [Op] = [.withdraw("bob", 100), .freeze("carol"), .withdraw("carol", 10), .deposit("alice", 1)]
let r2 = bank.runBatch(batch2)
print(r2.applied, r2.error?.description ?? "none", r2.error == .frozen("carol"))
let r3 = bank.runBatch([.deposit("dave", 5), .deposit("alice", -3)])
print(r3.applied, r3.error!)
print((try? bank.account("bob"))?.balance ?? 0, (try? bank.account("zed")) == nil)
bank.addInterest(basisPoints: 150)
print(bank.statement())
for line in bank.audit {
    print(line)
}
