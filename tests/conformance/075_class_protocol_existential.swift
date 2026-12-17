// A class-constrained protocol: an array of `any Account` shares objects with local references;
// protocol-extension methods, stored-property witnesses, `as?`, `is` and `===` on existentials.
protocol Account: AnyObject {
    var id: String { get }
    var balance: Int { get }
    func deposit(_ amount: Int)
    func monthEnd()
}

extension Account {
    func summary() -> String {
        "\(id): \(balance)"
    }
}

final class Checking: Account {
    let id: String
    var balance = 0
    var fees = 0

    init(id: String) {
        self.id = id
    }

    func deposit(_ amount: Int) {
        balance += amount
    }

    func monthEnd() {
        balance -= 5
        fees += 5
    }
}

final class Savings: Account {
    let id: String
    var balance = 0
    let ratePercent: Int

    init(id: String, ratePercent: Int) {
        self.id = id
        self.ratePercent = ratePercent
    }

    func deposit(_ amount: Int) {
        balance += amount
    }

    func monthEnd() {
        balance += balance * ratePercent / 100
    }
}

func richest(_ xs: borrowing [any Account]) -> String {
    var best = xs[0].id
    var bestBalance = xs[0].balance
    for i in 1..<xs.count where xs[i].balance > bestBalance {
        best = xs[i].id
        bestBalance = xs[i].balance
    }
    return best
}

let chk = Checking(id: "chk")
let sav = Savings(id: "sav", ratePercent: 10)
let accounts: [any Account] = [copy chk, copy sav, Checking(id: "chk2")]
for i in 0..<accounts.count {
    accounts[i].deposit(100 * (i + 1))
}
for _ in 1...2 {
    for i in 0..<accounts.count {
        accounts[i].monthEnd()
    }
}
print(accounts.map { $0.summary() })
print(chk.fees, sav.balance)
var checkingFees = 0
for i in 0..<accounts.count {
    if let c = accounts[i] as? Checking {
        checkingFees += c.fees
    }
    print(accounts[i] is Savings, accounts[i] === chk)
}
print(checkingFees)
print(richest(accounts))
