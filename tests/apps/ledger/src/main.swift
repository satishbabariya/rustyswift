let bank = Bank(name: "First RustySwift Bank")
bank.open(Account(id: "A1", owner: "Ada", kind: .checking))
bank.open(Account(id: "A2", owner: "Ada", kind: .savings, rate: 400))
bank.open(Account(id: "B1", owner: "Bob", kind: .checking))
bank.open(Account(id: "C1", owner: "Cy", kind: .credit, limit: Money(2_000), rate: 1_999))

func attempt(_ what: String, _ action: () throws(LedgerError) -> Void) {
    do {
        try action()
        print("ok:", what)
    } catch {
        print("failed:", what, "-", error)
    }
}

attempt("deposit A1 1500.00") { try bank.deposit("A1", Money(1_500)) }
attempt("deposit A2 12345.67") { try bank.deposit("A2", Money(12_345, 67)) }
attempt("deposit B1 80.25") { try bank.deposit("B1", Money(80, 25)) }
attempt("deposit Z9") { try bank.deposit("Z9", Money(5)) }
attempt("deposit A1 0") { try bank.deposit("A1", Money.zero) }
attempt("withdraw B1 100") { try bank.withdraw("B1", Money(100)) }
attempt("charge C1 1999.99") { try bank.withdraw("C1", Money(1_999, 99), memo: "laptop") }
attempt("charge C1 0.02") { try bank.withdraw("C1", Money(0, 2), memo: "gum") }

for _ in 1...3 { bank.endDay() }

let batch = [
    Transfer(from: "A2", to: "A1", amount: Money(2_500), memo: "rent"),
    Transfer(from: "A1", to: "C1", amount: Money(1_000), memo: "card payment"),
    Transfer(from: "B1", to: "A1", amount: Money(500), memo: "loan"),
    Transfer(from: "A1", to: "A1", amount: Money(1), memo: "self"),
    Transfer(from: "A1", to: "Q7", amount: Money(10), memo: "ghost"),
    Transfer(from: "C1", to: "B1", amount: Money(900, 50), memo: "cash advance"),
]
print("-- batch --")
for r in bank.run(batch) {
    switch r {
    case .done(let label): print("done     " + label)
    case .rejected(let label, let e): print("rejected " + label + ": \(e)")
    }
}

// freeze an account, then a transfer into it is reversed
(try! bank.account("B1")).frozen = true
attempt("A1 -> B1 frozen") { try bank.transfer(Transfer(from: "A1", to: "B1", amount: Money(50), memo: "gift")) }
attempt("B1 withdraw frozen") { try bank.withdraw("B1", Money(1)) }
(try! bank.account("B1")).frozen = false

// a month passes: interest
for _ in 1...30 { bank.endDay() }

print("")
summary(bank)
print("")
for id in ["A1", "C1"] {
    statement(try! bank.account(id))
    print("")
}
print("failures recorded: \(bank.failures.count)")
var counts: [String: Int] = [:]
for f in bank.failures {
    let key: String
    switch f {
    case .noSuchAccount: key = "noSuchAccount"
    case .insufficientFunds: key = "insufficientFunds"
    case .overLimit: key = "overLimit"
    case .frozen: key = "frozen"
    case .invalidAmount: key = "invalidAmount"
    case .sameAccount: key = "sameAccount"
    }
    counts[key, default: 0] += 1
}
for k in counts.keys.sorted() {
    print("  \(k): \(counts[k]!)")
}
print(Money(1_234_567, 8), Money(-42, 5), Money(cents: 99).scaled(basisPoints: 5_000))
