enum AccountKind: String {
    case checking, savings, credit
}

enum LedgerError: Error, Equatable, CustomStringConvertible {
    case noSuchAccount(String)
    case insufficientFunds(account: String, balance: Money, wanted: Money)
    case overLimit(account: String, limit: Money)
    case frozen(String)
    case invalidAmount(Money)
    case sameAccount

    var description: String {
        switch self {
        case .noSuchAccount(let id): return "no account \(id)"
        case .insufficientFunds(let id, let balance, let wanted): return "\(id) has \(balance), needs \(wanted)"
        case .overLimit(let id, let limit): return "\(id) would pass its limit of \(limit)"
        case .frozen(let id): return "\(id) is frozen"
        case .invalidAmount(let m): return "invalid amount \(m)"
        case .sameAccount: return "cannot transfer to the same account"
        }
    }
}

struct Entry {
    let day: Int
    let memo: String
    let amount: Money
    let balance: Money
}

final class Account {
    let id: String
    let owner: String
    let kind: AccountKind
    private(set) var balance: Money = .zero
    private(set) var entries: [Entry] = []
    var frozen = false
    /// how far below zero a credit account may go
    let limit: Money
    /// yearly interest in basis points (savings earn, credit pays)
    let rate: Int

    init(id: String, owner: String, kind: AccountKind, limit: Money = .zero, rate: Int = 0) {
        self.id = id
        self.owner = owner
        self.kind = kind
        self.limit = limit
        self.rate = rate
    }

    /// Applies a signed amount, checking the account's rules first.
    func post(_ amount: Money, day: Int, memo: String) throws(LedgerError) {
        if frozen { throw LedgerError.frozen(copy id) }
        let next = balance + amount
        if amount.isNegative {
            switch kind {
            case .credit:
                if next < Money.zero - limit { throw LedgerError.overLimit(account: copy id, limit: limit) }
            case .checking, .savings:
                if next.isNegative {
                    throw LedgerError.insufficientFunds(account: copy id, balance: balance, wanted: Money.zero - amount)
                }
            }
        }
        balance = next
        entries.append(Entry(day: day, memo: memo, amount: amount, balance: next))
    }

    /// Monthly interest on the current balance: savings earn on a positive balance, credit is
    /// charged on a negative one.
    func monthlyInterest() -> Money {
        switch kind {
        case .savings where !balance.isNegative:
            return balance.scaled(basisPoints: rate).scaled(basisPoints: 10_000 / 12)
        case .credit where balance.isNegative:
            return balance.scaled(basisPoints: rate).scaled(basisPoints: 10_000 / 12)
        default:
            return .zero
        }
    }
}
