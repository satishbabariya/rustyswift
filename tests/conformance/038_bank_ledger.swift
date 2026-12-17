// A small bank ledger: enums, structs, throwing mutation, formatting money.
enum TransactionKind {
    case deposit, withdrawal, fee
}

struct Transaction {
    let id: Int
    let kind: TransactionKind
    let amount: Int
    let memo: String
}

enum LedgerError: Error {
    case insufficientFunds(balance: Int, requested: Int)
}

struct Account {
    let owner: String
    var balance = 0
    var history: [Transaction] = []
    var nextId = 1

    init(owner: String) {
        self.owner = owner
    }

    mutating func record(_ kind: TransactionKind, _ amount: Int, memo: String) throws {
        switch kind {
        case .deposit:
            balance += amount
        case .withdrawal, .fee:
            guard amount <= balance else {
                throw LedgerError.insufficientFunds(balance: balance, requested: amount)
            }
            balance -= amount
        }
        history.append(Transaction(id: nextId, kind: kind, amount: amount, memo: memo))
        nextId += 1
    }
}

func formatCents(_ c: Int) -> String {
    let sign = c < 0 ? "-" : ""
    let v = abs(c)
    let cents = v % 100
    return "\(sign)$\(v / 100).\(cents < 10 ? "0" : "")\(cents)"
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    var acct = Account(owner: "Ada")
    let ops: [(TransactionKind, Int, String)] = [
        (.deposit, 10000, "salary"),
        (.withdrawal, 2550, "groceries"),
        (.fee, 150, "monthly fee"),
        (.withdrawal, 9000, "rent"),
        (.deposit, 505, "refund"),
    ]
    for (kind, amount, memo) in ops {
        do {
            try acct.record(kind, amount, memo: copy memo)
            print("ok   \(memo): \(formatCents(acct.balance))")
        } catch LedgerError.insufficientFunds(let balance, let requested) {
            print("FAIL \(memo): need \(formatCents(requested)), have \(formatCents(balance))")
        } catch {
            print("FAIL \(memo): \(error)")
        }
    }
    print("\(acct.owner) has \(acct.history.count) transactions")
    var deposits = 0, withdrawals = 0
    for i in 0..<acct.history.count {
        let t = acct.history[i]
        switch t.kind {
        case .deposit: deposits += t.amount
        case .withdrawal, .fee: withdrawals += t.amount
        }
    }
    print("in \(formatCents(deposits)) out \(formatCents(withdrawals)) net \(formatCents(deposits - withdrawals))")
    print(acct.history.map { $0.id })
    print(acct.history.last!.memo)
    print(formatCents(-1234))
}

run()
