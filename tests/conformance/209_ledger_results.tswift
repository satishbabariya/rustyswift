// Data modelling without Codable: a ledger of typed transactions validated into
// Result values, balances accumulated per account, and a report of rejected entries.
// Ownership: each transaction is passed with `copy t` (valid Swift 5.9+).
enum Kind {
    case deposit
    case withdrawal
    case transfer(to: String)
}

struct Txn {
    let id: Int
    let account: String
    let kind: Kind
    let amount: Int
}

enum LedgerError: Error {
    case nonPositive(Int)
    case overdrawn(Int, needed: Int)
    case selfTransfer(Int)
}

struct Ledger {
    var balances: [String: Int] = [:]

    mutating func apply(_ t: Txn) -> Result<Int, LedgerError> {
        if t.amount <= 0 {
            return .failure(.nonPositive(t.id))
        }
        let have = balances[t.account] ?? 0
        switch t.kind {
        case .deposit:
            balances[t.account] = have + t.amount
        case .withdrawal:
            if have < t.amount {
                return .failure(.overdrawn(t.id, needed: t.amount - have))
            }
            balances[t.account] = have - t.amount
        case .transfer(let dest):
            if dest == t.account {
                return .failure(.selfTransfer(t.id))
            }
            if have < t.amount {
                return .failure(.overdrawn(t.id, needed: t.amount - have))
            }
            balances[t.account] = have - t.amount
            balances[dest, default: 0] += t.amount
        }
        return .success(balances[t.account]!)
    }
}

let txns = [
    Txn(id: 1, account: "ann", kind: .deposit, amount: 500),
    Txn(id: 2, account: "bob", kind: .deposit, amount: 120),
    Txn(id: 3, account: "ann", kind: .transfer(to: "bob"), amount: 200),
    Txn(id: 4, account: "bob", kind: .withdrawal, amount: 400),
    Txn(id: 5, account: "cat", kind: .deposit, amount: 0),
    Txn(id: 6, account: "bob", kind: .transfer(to: "bob"), amount: 10),
    Txn(id: 7, account: "bob", kind: .withdrawal, amount: 320),
    Txn(id: 8, account: "ann", kind: .transfer(to: "cat"), amount: 50),
]

var ledger = Ledger()
var rejected: [String] = []
for t in txns {
    switch ledger.apply(copy t) {
    case .success(let bal):
        print("#\(t.id) ok, \(t.account) now \(bal)")
    case .failure(.nonPositive(let id)):
        rejected.append("#\(id) non-positive")
    case .failure(.overdrawn(let id, let needed)):
        rejected.append("#\(id) short by \(needed)")
    case .failure(.selfTransfer(let id)):
        rejected.append("#\(id) self transfer")
    }
}
print(rejected.joined(separator: "; "))
for name in ledger.balances.keys.sorted() {
    print(name, ledger.balances[name]!)
}
print(ledger.balances.values.reduce(0, +))
