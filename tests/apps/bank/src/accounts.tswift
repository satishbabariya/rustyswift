enum BankError: Error, Equatable, CustomStringConvertible {
    case insufficientFunds(needed: Money, available: Money)
    case limitExceeded(limit: Money)
    case withdrawalsExhausted(Int)
    case unknownAccount(String)
    case closed(String)

    var description: String {
        switch self {
        case .insufficientFunds(let needed, let available):
            return "insufficient funds: needed \(needed), available \(available)"
        case .limitExceeded(let limit):
            return "credit limit of \(limit) exceeded"
        case .withdrawalsExhausted(let n):
            return "only \(n) withdrawals allowed per month"
        case .unknownAccount(let id):
            return "no account \(id)"
        case .closed(let id):
            return "account \(id) is closed"
        }
    }
}

struct Transaction: CustomStringConvertible {
    enum Kind: String {
        case deposit, withdrawal, interest, fee, transferIn = "transfer in", transferOut = "transfer out"
    }
    let kind: Kind
    let amount: Money
    let balanceAfter: Money

    var description: String { "\(kind.rawValue) \(amount) -> \(balanceAfter)" }
}

class Account: Hashable, CustomStringConvertible {
    let id: String
    let owner: String
    private(set) var balance: Money
    private(set) var history: [Transaction] = []
    var isOpen = true

    init(id: String, owner: String, opening: Money) {
        self.id = id
        self.owner = owner
        self.balance = opening
    }

    convenience init(id: String, owner: String) {
        self.init(id: id, owner: owner, opening: .zero)
    }

    var typeName: String { "account" }

    /// How much can be withdrawn right now.
    var available: Money { balance }

    func canWithdraw(_ amount: Money) throws(BankError) {
        if amount > available {
            throw BankError.insufficientFunds(needed: amount, available: available)
        }
    }

    func deposit(_ amount: Money) throws(BankError) {
        guard isOpen else { throw BankError.closed(copy id) }
        apply(.deposit, amount)
    }

    func deposit(_ dollars: Int) throws(BankError) {
        try deposit(Money(dollars))
    }

    func withdraw(_ amount: Money) throws(BankError) {
        guard isOpen else { throw BankError.closed(copy id) }
        try canWithdraw(amount)
        apply(.withdrawal, -amount)
    }

    /// Month-end processing: interest, fees, counters.
    func endOfMonth() {}

    func apply(_ kind: Transaction.Kind, _ delta: Money) {
        balance = balance + delta
        let shown = delta.isNegative ? -delta : delta
        history.append(Transaction(kind: kind, amount: shown, balanceAfter: balance))
    }

    static func == (lhs: Account, rhs: Account) -> Bool {
        lhs.id == rhs.id
    }

    func hash(into hasher: inout Hasher) {
        hasher.combine(id)
    }

    var description: String { "\(typeName) \(id) (\(owner)): \(balance)" }
}

final class CheckingAccount: Account {
    let overdraft: Money
    let monthlyFee: Money

    init(id: String, owner: String, opening: Money, overdraft: Money, monthlyFee: Money = Money(5)) {
        self.overdraft = overdraft
        self.monthlyFee = monthlyFee
        super.init(id: id, owner: owner, opening: opening)
    }

    override var typeName: String { "checking" }
    override var available: Money { balance + overdraft }

    override func endOfMonth() {
        // the fee is waived while the balance is at least $1000
        if balance < Money(1000) {
            apply(.fee, -monthlyFee)
        }
    }
}

final class SavingsAccount: Account {
    /// yearly rate in basis points
    let rate: Int
    let maxWithdrawals: Int
    private(set) var withdrawalsThisMonth = 0

    init(id: String, owner: String, opening: Money, rate: Int, maxWithdrawals: Int = 2) {
        self.rate = rate
        self.maxWithdrawals = maxWithdrawals
        super.init(id: id, owner: owner, opening: opening)
    }

    override var typeName: String { "savings" }

    override func withdraw(_ amount: Money) throws(BankError) {
        if withdrawalsThisMonth >= maxWithdrawals {
            throw BankError.withdrawalsExhausted(maxWithdrawals)
        }
        try super.withdraw(amount)
        withdrawalsThisMonth += 1
    }

    override func endOfMonth() {
        let interest = balance.basisPoints(rate).basisPoints(10000 / 12)
        if interest > .zero {
            apply(.interest, interest)
        }
        withdrawalsThisMonth = 0
    }
}

final class CreditAccount: Account {
    let limit: Money
    /// yearly rate in basis points, charged on a negative balance
    let rate: Int

    init(id: String, owner: String, limit: Money, rate: Int) {
        self.limit = limit
        self.rate = rate
        super.init(id: id, owner: owner, opening: .zero)
    }

    override var typeName: String { "credit" }
    override var available: Money { balance + limit }

    override func canWithdraw(_ amount: Money) throws(BankError) {
        if amount > available {
            throw BankError.limitExceeded(limit: limit)
        }
    }

    override func endOfMonth() {
        if balance.isNegative {
            let charge = (-balance).basisPoints(rate).basisPoints(10000 / 12)
            apply(.interest, -charge)
        }
    }
}
