public struct Line {
    public let sku: String
    public let name: String
    public let category: Category
    public let quantity: Int
    public let unitPrice: Int

    public var subtotal: Int { quantity * unitPrice }
}

/// A pricing rule: given the lines of an order, the discount it grants, with a note.
public protocol Discount {
    var title: String { get }
    func apply(to lines: borrowing [Line]) -> Int
}

extension Discount {
    public func describe(_ lines: borrowing [Line]) -> String? {
        let d = apply(to: lines)
        return d > 0 ? "\(title): -\(cents(d))" : nil
    }
}

/// A percentage off one category.
public struct CategorySale: Discount {
    public let category: Category
    public let percent: Int

    public init(category: Category, percent: Int) {
        self.category = category
        self.percent = percent
    }

    public var title: String { "\(percent)% off \(category.rawValue)" }

    public func apply(to lines: borrowing [Line]) -> Int {
        var total = 0
        for l in borrow lines where l.category == category { total += l.subtotal }
        return total * percent / 100
    }
}

/// Buy `buy` of a SKU, get `free` more of it free.
public struct BuyGetFree: Discount {
    public let sku: String
    public let buy: Int
    public let free: Int

    public init(sku: String, buy: Int, free: Int) {
        self.sku = sku
        self.buy = buy
        self.free = free
    }

    public var title: String { "buy \(buy) get \(free) free on \(sku)" }

    public func apply(to lines: borrowing [Line]) -> Int {
        var off = 0
        for l in borrow lines where l.sku == sku {
            off += (l.quantity / (buy + free)) * free * l.unitPrice
        }
        return off
    }
}

/// A flat amount off an order whose subtotal reaches a threshold.
public struct SpendThreshold: Discount {
    public let threshold: Int
    public let amount: Int

    public init(threshold: Int, amount: Int) {
        self.threshold = threshold
        self.amount = amount
    }

    public var title: String { "\(cents(amount)) off orders over \(cents(threshold))" }

    public func apply(to lines: borrowing [Line]) -> Int {
        var total = 0
        for l in borrow lines { total += l.subtotal }
        return total >= threshold ? amount : 0
    }
}

public enum Tier: Int, Comparable {
    case standard = 0, silver = 1, gold = 2

    public static func < (a: Tier, b: Tier) -> Bool { a.rawValue < b.rawValue }

    /// Loyalty discount in percent.
    public var percent: Int {
        switch self {
        case .standard: return 0
        case .silver: return 3
        case .gold: return 5
        }
    }
}
