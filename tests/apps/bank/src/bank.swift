final class Bank {
    let name: String
    private var accounts: [String: Account] = [:]
    private var order: [String] = []
    private(set) var log: [String] = []
    private var nextNumber = 100

    init(name: String) {
        self.name = name
    }

    private func newID(_ prefix: String) -> String {
        nextNumber += 1
        return "\(prefix)-\(nextNumber)"
    }

    @discardableResult
    func open(checking owner: String, deposit: Money, overdraft: Money = .zero) -> Account {
        add(CheckingAccount(id: newID("CHK"), owner: owner, opening: deposit, overdraft: overdraft))
    }

    @discardableResult
    func open(savings owner: String, deposit: Money, rate: Int) -> Account {
        add(SavingsAccount(id: newID("SAV"), owner: owner, opening: deposit, rate: rate))
    }

    @discardableResult
    func open(credit owner: String, limit: Money) -> Account {
        add(CreditAccount(id: newID("CRD"), owner: owner, limit: limit, rate: 1800))
    }

    private func add(_ account: Account) -> Account {
        accounts[account.id] = copy account
        order.append(account.id)
        log.append("opened \(account)")
        return account
    }

    func account(_ id: borrowing String) throws(BankError) -> Account {
        guard let a = accounts[id] else { throw BankError.unknownAccount(copy id) }
        return a
    }

    var all: [Account] { order.compactMap { accounts[$0] } }

    func transfer(_ amount: Money, from: borrowing String, to: borrowing String) throws(BankError) {
        let source = try account(from)
        let target = try account(to)
        guard target.isOpen else { throw BankError.closed(copy to) }
        try source.withdraw(amount)
        target.apply(.transferIn, amount)
        log.append("transfer \(amount) \(from) -> \(to)")
    }

    func attempt(_ label: String, _ action: () throws(BankError) -> Void) {
        do {
            try action()
            log.append("ok: \(label)")
        } catch {
            log.append("failed: \(label): \(error)")
        }
    }

    func endOfMonth() {
        for a in all where a.isOpen {
            a.endOfMonth()
        }
    }

    /// Accounts grouped by owner, owners sorted.
    func byOwner() -> [(String, [Account])] {
        let groups = Dictionary(grouping: all, by: { $0.owner })
        return groups.keys.sorted().map { (copy $0, groups[$0] ?? []) }
    }

    var totalDeposits: Money {
        all.reduce(Money.zero) { $0 + ($1.balance.isNegative ? .zero : $1.balance) }
    }

    var totalDebt: Money {
        all.reduce(Money.zero) { $0 + ($1.balance.isNegative ? -$1.balance : .zero) }
    }
}
