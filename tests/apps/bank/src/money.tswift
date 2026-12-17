/// An amount of money in cents.
struct Money: Hashable, Comparable, Copyable, CustomStringConvertible {
    let cents: Int

    init(cents: Int) {
        self.cents = cents
    }

    init(_ dollars: Int) {
        self.cents = dollars * 100
    }

    init(_ dollars: Int, _ cents: Int) {
        self.cents = dollars * 100 + (dollars < 0 ? -cents : cents)
    }

    static let zero = Money(cents: 0)

    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static func - (a: Money, b: Money) -> Money { Money(cents: a.cents - b.cents) }
    static func * (a: Money, factor: Int) -> Money { Money(cents: a.cents * factor) }
    static func < (a: Money, b: Money) -> Bool { a.cents < b.cents }
    static prefix func - (a: Money) -> Money { Money(cents: -a.cents) }

    var isNegative: Bool { cents < 0 }

    /// The share of this amount given in basis points, rounded half away from zero.
    func basisPoints(_ bp: Int) -> Money {
        let raw = cents * bp
        let rounded = raw >= 0 ? (raw + 5000) / 10000 : (raw - 5000) / 10000
        return Money(cents: rounded)
    }

    var description: String {
        let sign = cents < 0 ? "-" : ""
        let a = abs(cents)
        let frac = a % 100
        return "\(sign)$\(a / 100).\(frac < 10 ? "0" : "")\(frac)"
    }
}
