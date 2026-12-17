let bank = Bank(name: "First Swift Bank")

let alice = bank.open(checking: "Alice", deposit: Money(1200), overdraft: Money(200))
let aliceSavings = bank.open(savings: "Alice", deposit: Money(5000), rate: 240)
let bob = bank.open(checking: "Bob", deposit: Money(300))
let bobCard = bank.open(credit: "Bob", limit: Money(1000))
let carol = bank.open(savings: "Carol", deposit: Money(250, 50), rate: 120)

bank.attempt("bob deposits 45") { try bob.deposit(45) }
bank.attempt("bob deposits $12.34") { try bob.deposit(Money(12, 34)) }
bank.attempt("alice pays bob") { try bank.transfer(Money(150), from: alice.id, to: bob.id) }
bank.attempt("bob overdraws") { try bob.withdraw(Money(600)) }
bank.attempt("alice uses overdraft") { try alice.withdraw(Money(1100)) }
bank.attempt("bob charges card") { try bobCard.withdraw(Money(800)) }
bank.attempt("bob charges more") { try bobCard.withdraw(Money(300)) }
bank.attempt("carol withdraws 1") { try carol.withdraw(Money(20)) }
bank.attempt("carol withdraws 2") { try carol.withdraw(Money(30)) }
bank.attempt("carol withdraws 3") { try carol.withdraw(Money(1)) }
bank.attempt("unknown account") { try bank.transfer(Money(1), from: "CHK-999", to: bob.id) }
bank.attempt("savings to card") { try bank.transfer(Money(400), from: aliceSavings.id, to: bobCard.id) }

print("== log ==")
for line in bank.log { print(line) }

print("== month end ==")
bank.endOfMonth()
for account in bank.all {
    print(account)
}

print("== history of \(bob.id) ==")
for t in bob.history { print(" ", t) }

print("== by owner ==")
for (owner, accounts) in bank.byOwner() {
    let total = accounts.reduce(Money.zero) { $0 + $1.balance }
    let kinds = accounts.map { $0.typeName }.joined(separator: ", ")
    print("\(owner): \(accounts.count) accounts (\(kinds)), net \(total)")
}
print("deposits \(bank.totalDeposits), debt \(bank.totalDebt)")

print("== sets and dictionaries ==")
var flagged: Set<Account> = []
for account in bank.all where account.balance < Money(600) {
    flagged.insert(account)
}
// the same account found again is not inserted twice
if let again = try? bank.account(bob.id) {
    let (inserted, _) = flagged.insert(again)
    print("inserted bob again:", inserted)
}
print("flagged:", flagged.map { $0.id }.sorted())
print("contains carol:", flagged.contains(carol), "contains alice savings:", flagged.contains(aliceSavings))

var reviews: [Account: String] = [:]
reviews[bob] = "watch overdraft"
reviews[bobCard] = "high utilization"
reviews[bob] = "overdraft cleared"
for account in bank.all {
    if let note = reviews[account] {
        print("\(account.id): \(note)")
    }
}
print("same account equal:", bob == (try? bank.account(bob.id)), "different:", alice == bob)

print("== downcasts ==")
for account in bank.all {
    if let savings = account as? SavingsAccount {
        print("\(savings.id) earns \(savings.rate) bp")
    } else if let credit = account as? CreditAccount {
        print("\(credit.id) limit \(credit.limit), available \(credit.available)")
    } else if account is CheckingAccount {
        print("\(account.id) is checking, available \(account.available)")
    }
}
let closing = bank.all.filter { $0 is SavingsAccount && $0.balance < Money(1000) }
for account in closing {
    account.isOpen = false
}
bank.attempt("deposit to closed") { try carol.deposit(10) }
print(bank.log.last ?? "")

let walkIn = Account(id: "TMP-1", owner: "Dan")
print(walkIn, "is", walkIn.typeName, "open:", walkIn.isOpen)
