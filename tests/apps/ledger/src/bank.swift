struct Transfer {
    let from: String
    let to: String
    let amount: Money
    let memo: String
}

/// What happened to one request of the day's batch.
enum Result2 {
    case done(String)
    case rejected(String, LedgerError)
}

final class Bank {
    private var accounts: [String: Account] = [:]
    private(set) var day = 1
    private(set) var failures: [LedgerError] = []
    let name: String

    init(name: String) {
        self.name = name
    }

    func open(_ account: Account) {
        accounts[account.id] = account
    }

    func account(_ id: borrowing String) throws(LedgerError) -> Account {
        guard let a = accounts[id] else { throw LedgerError.noSuchAccount(copy id) }
        return a
    }

    func deposit(_ id: String, _ amount: Money, memo: String = "deposit") throws(LedgerError) {
        if amount.cents <= 0 { throw LedgerError.invalidAmount(amount) }
        try account(id).post(amount, day: day, memo: memo)
    }

    func withdraw(_ id: String, _ amount: Money, memo: String = "withdrawal") throws(LedgerError) {
        if amount.cents <= 0 { throw LedgerError.invalidAmount(amount) }
        try account(id).post(Money.zero - amount, day: day, memo: memo)
    }

    /// Moves money between two accounts; if the deposit fails, the withdrawal is undone.
    func transfer(_ t: Transfer) throws(LedgerError) {
        if t.from == t.to { throw LedgerError.sameAccount }
        if t.amount.cents <= 0 { throw LedgerError.invalidAmount(t.amount) }
        let source = try account(t.from)
        let target = try account(t.to)
        try source.post(Money.zero - t.amount, day: day, memo: "to \(t.to): \(t.memo)")
        do {
            try target.post(t.amount, day: day, memo: "from \(t.from): \(t.memo)")
        } catch {
            try source.post(t.amount, day: day, memo: "reversal")
            throw error
        }
    }

    func run(_ batch: [Transfer]) -> [Result2] {
        var out: [Result2] = []
        for t in batch {
            let label = "\(t.from)->\(t.to) \(t.amount)"
            do {
                try transfer(t)
                out.append(.done(label))
            } catch {
                failures.append(error)
                out.append(.rejected(label, error))
            }
        }
        return out
    }

    /// Ends the day; at the end of a month (every 30 days) posts interest.
    func endDay() {
        day += 1
        if day % 30 == 1 {
            for id in accounts.keys.sorted() {
                let a = accounts[id]!
                let i = a.monthlyInterest()
                if i.cents != 0 {
                    do {
                        try a.post(i, day: day, memo: "interest")
                    } catch {
                        failures.append(error)
                    }
                }
            }
        }
    }

    var total: Money {
        accounts.values.reduce(Money.zero) { $0 + $1.balance }
    }

    func ids() -> [String] {
        accounts.keys.sorted()
    }
}
