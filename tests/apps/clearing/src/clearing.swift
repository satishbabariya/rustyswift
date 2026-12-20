enum Request: Sendable, CustomStringConvertible {
    case transfer(id: Int, from: String, to: String, amount: Cents)
    case deposit(id: Int, account: String, amount: Cents)
    case withdraw(id: Int, account: String, amount: Cents)
    case freeze(id: Int, account: String)

    var id: Int {
        switch self {
        case .transfer(let id, _, _, _), .deposit(let id, _, _), .withdraw(let id, _, _), .freeze(let id, _):
            return id
        }
    }

    var description: String {
        switch self {
        case let .transfer(id, from, to, amount): return "#\(id) transfer \(amount) \(from) -> \(to)"
        case let .deposit(id, account, amount): return "#\(id) deposit \(amount) to \(account)"
        case let .withdraw(id, account, amount): return "#\(id) withdraw \(amount) from \(account)"
        case let .freeze(id, account): return "#\(id) freeze \(account)"
        }
    }
}

struct Outcome: Sendable {
    let request: Request
    let result: Result<String, ClearingError>
}

/// The bank: it owns the accounts and applies requests to them.
actor ClearingHouse {
    private var accounts: [String: Account] = [:]
    private var order: [String] = []
    let audit = AuditLog()
    private(set) var processed = 0

    func open(_ id: String, owner: String, opening: Cents, overdraft: Cents = .zero) {
        let a = Account(id: id, owner: owner, opening: opening, overdraft: overdraft)
        accounts[id] = a
        order.append(id)
    }

    func account(_ id: String) throws -> Account {
        guard let a = accounts[id] else { throw ClearingError.unknownAccount(id) }
        return a
    }

    var allAccounts: [Account] { order.compactMap { accounts[$0] } }

    func transfer(from: String, to: String, amount: Cents, ref: Int) async throws {
        guard from != to else { throw ClearingError.sameAccount(from) }
        let source = try account(from)
        let target = try account(to)
        try await source.withdraw(amount, memo: "to \(to) #\(ref)")
        do {
            try await target.deposit(amount, memo: "from \(from) #\(ref)")
        } catch {
            // put the money back, then report why the transfer failed
            try await source.deposit(amount, kind: .reversal, memo: "#\(ref) bounced")
            throw error
        }
    }

    func apply(_ request: Request) async -> Outcome {
        processed += 1
        do {
            switch request {
            case let .transfer(id, from, to, amount):
                try await transfer(from: from, to: to, amount: amount, ref: id)
                await audit.record("ok   \(request)")
                return Outcome(request: request, result: .success("moved \(amount)"))
            case let .deposit(_, account, amount):
                let a = try self.account(account)
                try await a.deposit(amount)
                await audit.record("ok   \(request)")
                return Outcome(request: request, result: .success("balance \(await a.balance)"))
            case let .withdraw(_, account, amount):
                let a = try self.account(account)
                try await a.withdraw(amount)
                await audit.record("ok   \(request)")
                return Outcome(request: request, result: .success("balance \(await a.balance)"))
            case let .freeze(_, account):
                await (try self.account(account)).freeze()
                await audit.record("ok   \(request)")
                return Outcome(request: request, result: .success("frozen"))
            }
        } catch let e as ClearingError {
            await audit.record("FAIL \(request): \(e)", failed: true)
            return Outcome(request: request, result: .failure(e))
        } catch {
            fatalError("unexpected \(error)")
        }
    }

    /// The total of every balance, read concurrently.
    func totalDeposits() async -> Cents {
        await withTaskGroup(of: Cents.self) { group in
            for a in allAccounts {
                group.addTask { await a.balance }
            }
            var total = Cents.zero
            for await b in group { total += b }
            return total
        }
    }

    /// Interest or fees on every account at once; the amounts by account.
    func settleMonth(rateBasisPoints: Int, overdraftFee: Cents) async throws -> [(String, Cents)] {
        try await withThrowingTaskGroup(of: (String, Cents).self) { group in
            for a in allAccounts {
                group.addTask {
                    let amount = try await a.settleMonth(rateBasisPoints: rateBasisPoints, overdraftFee: overdraftFee)
                    return (a.id, amount)
                }
            }
            var out: [(String, Cents)] = []
            for try await r in group { out.append(r) }
            return out.sorted { $0.0 < $1.0 }
        }
    }
}
