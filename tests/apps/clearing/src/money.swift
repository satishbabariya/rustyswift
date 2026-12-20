/// An amount of money in cents.
struct Cents: Comparable, Hashable, Sendable, CustomStringConvertible {
    let value: Int

    init(_ value: Int) { self.value = value }
    init(dollars: Int, cents: Int = 0) { self.value = dollars * 100 + cents }

    static let zero = Cents(0)

    static func + (a: Cents, b: Cents) -> Cents { Cents(a.value + b.value) }
    static func - (a: Cents, b: Cents) -> Cents { Cents(a.value - b.value) }
    static func < (a: Cents, b: Cents) -> Bool { a.value < b.value }
    static func += (a: inout Cents, b: Cents) { a = a + b }

    /// `rate` in basis points (1/100 of a percent), rounded half up.
    func percent(basisPoints rate: Int) -> Cents {
        Cents((value * rate + 5_000) / 10_000)
    }

    var description: String {
        let sign = value < 0 ? "-" : ""
        let v = abs(value)
        let c = v % 100
        return "\(sign)$\(v / 100).\(c < 10 ? "0" : "")\(c)"
    }
}

enum ClearingError: Error, Equatable, CustomStringConvertible {
    case unknownAccount(String)
    case insufficientFunds(account: String, needed: Cents, available: Cents)
    case frozen(String)
    case invalidAmount(Cents)
    case sameAccount(String)

    var description: String {
        switch self {
        case .unknownAccount(let id): return "unknown account \(id)"
        case let .insufficientFunds(account, needed, available):
            return "\(account) has \(available), needs \(needed)"
        case .frozen(let id): return "account \(id) is frozen"
        case .invalidAmount(let a): return "invalid amount \(a)"
        case .sameAccount(let id): return "transfer from \(id) to itself"
        }
    }
}
