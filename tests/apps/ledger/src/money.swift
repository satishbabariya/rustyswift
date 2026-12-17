/// An amount in cents. Arithmetic traps on overflow, as Swift's does.
struct Money: Copyable, Comparable, Hashable, CustomStringConvertible {
    let cents: Int

    init(cents: Int) {
        self.cents = cents
    }

    init(_ dollars: Int, _ cents: Int = 0) {
        self.cents = dollars * 100 + (dollars < 0 ? -cents : cents)
    }

    static let zero = Money(cents: 0)

    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static func - (a: Money, b: Money) -> Money { Money(cents: a.cents - b.cents) }
    static func < (a: Money, b: Money) -> Bool { a.cents < b.cents }

    /// Multiplies by a rate in basis points (1/100 of a percent), rounding half away from zero.
    func scaled(basisPoints: Int) -> Money {
        let raw = cents * basisPoints
        let q = raw / 10_000
        let r = raw % 10_000
        if r * 2 >= 10_000 { return Money(cents: q + 1) }
        if r * 2 <= -10_000 { return Money(cents: q - 1) }
        return Money(cents: q)
    }

    var isNegative: Bool { cents < 0 }

    var description: String {
        let sign = cents < 0 ? "-" : ""
        let a = abs(cents)
        let frac = a % 100
        var whole = String(a / 100)
        // thousands separators
        var groups: [String] = []
        while whole.count > 3 {
            groups.insert(String(whole.suffix(3)), at: 0)
            whole = String(whole.dropLast(3))
        }
        groups.insert(whole, at: 0)
        return sign + "$" + groups.joined(separator: ",") + "." + (frac < 10 ? "0" : "") + String(frac)
    }
}
