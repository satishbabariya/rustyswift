struct Entry: Sendable, CustomStringConvertible {
    enum Kind: String, Sendable {
        case deposit, withdrawal, interest, fee, reversal
    }
    let kind: Kind
    let amount: Cents
    let balance: Cents
    let memo: String

    var description: String {
        let name = kind.rawValue + String(repeating: " ", count: max(0, 10 - kind.rawValue.count))
        return "\(name) \(amount) -> \(balance)\(memo.isEmpty ? "" : " (\(memo))")"
    }
}

/// One account; its balance is only touched through the actor.
actor Account {
    let id: String
    let owner: String
    private(set) var balance: Cents
    private(set) var entries: [Entry] = []
    private(set) var isFrozen = false
    let overdraft: Cents

    init(id: String, owner: String, opening: Cents, overdraft: Cents = .zero) {
        self.id = id
        self.owner = owner
        self.balance = opening
        self.overdraft = overdraft
    }

    func deposit(_ amount: Cents, kind: Entry.Kind = .deposit, memo: String = "") throws {
        guard amount > .zero else { throw ClearingError.invalidAmount(amount) }
        guard !isFrozen || kind == .reversal else { throw ClearingError.frozen(id) }
        balance += amount
        entries.append(Entry(kind: kind, amount: amount, balance: balance, memo: memo))
    }

    func withdraw(_ amount: Cents, kind: Entry.Kind = .withdrawal, memo: String = "") throws {
        guard amount > .zero else { throw ClearingError.invalidAmount(amount) }
        guard !isFrozen else { throw ClearingError.frozen(id) }
        let available = balance + overdraft
        guard amount <= available else {
            throw ClearingError.insufficientFunds(account: id, needed: amount, available: available)
        }
        balance = balance - amount
        entries.append(Entry(kind: kind, amount: amount, balance: balance, memo: memo))
    }

    func freeze() { isFrozen = true }

    /// Monthly interest on a positive balance, or a fee on a negative one.
    func settleMonth(rateBasisPoints: Int, overdraftFee: Cents) throws -> Cents {
        guard rateBasisPoints >= 0 else { throw ClearingError.invalidAmount(Cents(rateBasisPoints)) }
        // a frozen account earns nothing and pays nothing
        if isFrozen { return .zero }
        if balance > .zero {
            let interest = balance.percent(basisPoints: rateBasisPoints)
            if interest > .zero { try deposit(interest, kind: .interest) }
            return interest
        } else if balance < .zero {
            balance = balance - overdraftFee
            entries.append(Entry(kind: .fee, amount: overdraftFee, balance: balance, memo: "overdraft"))
            return Cents.zero - overdraftFee
        }
        return .zero
    }

    var summary: String { "\(id) \(owner): \(balance)\(isFrozen ? " [frozen]" : "")" }
}

/// Every attempted operation, in the order it completed.
actor AuditLog {
    private var lines: [String] = []
    private var failures = 0

    func record(_ line: String, failed: Bool = false) {
        lines.append(line)
        if failed { failures += 1 }
    }

    var count: Int { lines.count }
    var failureCount: Int { failures }
    func all() -> [String] { lines }
}
