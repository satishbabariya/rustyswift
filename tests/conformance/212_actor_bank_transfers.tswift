// An actor bank: accounts live inside one actor, transfers are validated and logged, and
// several tasks move money concurrently. Each transfer runs without suspending inside the
// actor, so it is atomic; the final balances and totals do not depend on task order.
// Ownership: tasks get their own reference with `copy`; lookups take `borrowing` names
// (valid Swift 5.9+).
enum BankError: Error, CustomStringConvertible {
    case unknownAccount(String)
    case insufficientFunds(account: String, needed: Int, available: Int)

    var description: String {
        switch self {
        case .unknownAccount(let name): return "unknown account \(name)"
        case .insufficientFunds(let account, let needed, let available):
            return "\(account) needs \(needed) but has \(available)"
        }
    }
}

actor Bank {
    private var balances: [String: Int] = [:]
    private(set) var transferCount = 0

    func open(_ name: String, with amount: Int) {
        balances[name] = amount
    }

    func balance(of name: borrowing String) throws -> Int {
        guard let b = balances[name] else { throw BankError.unknownAccount(copy name) }
        return b
    }

    func transfer(_ amount: Int, from: String, to: String) throws {
        let available = try balance(of: from)
        _ = try balance(of: to)
        guard available >= amount else {
            throw BankError.insufficientFunds(account: from, needed: amount, available: available)
        }
        balances[from] = available - amount
        balances[to, default: 0] += amount
        transferCount += 1
    }

    func total() -> Int {
        balances.values.reduce(0, +)
    }

    func report() -> [String] {
        balances.keys.sorted().map { "\($0): \(balances[$0]!)" }
    }
}

let bank = Bank()
await bank.open("alice", with: 100)
await bank.open("bob", with: 50)
await bank.open("carol", with: 0)

// many small transfers in both directions from several tasks
var tasks: [Task<Int, Never>] = []
for i in 0..<10 {
    let b = copy bank
    tasks.append(Task {
        var failures = 0
        do {
            if i % 2 == 0 {
                try await b.transfer(5, from: "alice", to: "carol")
            } else {
                try await b.transfer(3, from: "bob", to: "carol")
            }
        } catch {
            failures += 1
        }
        return failures
    })
}
var failed = 0
for t in tasks {
    failed += await t.value
}
print("failed transfers: \(failed)")
print(await bank.report())
print("total: \(await bank.total())")
print("transfers: \(await bank.transferCount)")

do {
    try await bank.transfer(1000, from: "bob", to: "alice")
} catch {
    print("rejected: \(error)")
}
do {
    try await bank.transfer(1, from: "dave", to: "alice")
} catch {
    print("rejected: \(error)")
}
print("total still: \(await bank.total())")
