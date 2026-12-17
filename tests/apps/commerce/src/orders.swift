public enum OrderStatus: String {
    case open, placed, shipped, cancelled
}

public enum OrderError: Error, CustomStringConvertible {
    case stock(StockError)
    case wrongStatus(id: Int, status: OrderStatus, action: String)
    case empty(Int)

    public var description: String {
        switch self {
        case .stock(let e): return "stock: \(e)"
        case .wrongStatus(let id, let status, let action): return "order #\(id) is \(status.rawValue); cannot \(action)"
        case .empty(let id): return "order #\(id) has no lines"
        }
    }
}

public final class Customer {
    public let name: String
    public private(set) var tier: Tier
    public private(set) var lifetimeSpend = 0

    public init(name: String, tier: Tier = .standard) {
        self.name = name
        self.tier = tier
    }

    /// Records spend; crossing $50 makes a customer silver, $150 gold. Tiers never drop.
    public func record(_ amount: Int) {
        lifetimeSpend += amount
        let earned: Tier = lifetimeSpend >= 15_000 ? .gold : lifetimeSpend >= 5_000 ? .silver : .standard
        if earned > tier { tier = earned }
    }
}

public struct Receipt {
    public let lines: [String]
    public let total: Int
}

public final class Order {
    public let id: Int
    public let customer: Customer
    public private(set) var status: OrderStatus = .open
    public private(set) var lines: [Line] = []

    public init(id: Int, customer: Customer) {
        self.id = id
        self.customer = customer
    }

    private func require(_ s: OrderStatus, to action: String) throws(OrderError) {
        if status != s { throw OrderError.wrongStatus(id: id, status: status, action: action) }
    }

    /// Adds units of a product, reserving them; repeated SKUs merge into one line.
    public func add(_ sku: String, _ quantity: Int, from inv: borrowing Inventory, day: Int) throws(OrderError) {
        try require(.open, to: "add items")
        let p: any Stockable
        do {
            p = try inv.product(sku)
            try inv.reserve(copy sku, quantity, day: day)
        } catch {
            throw OrderError.stock(error)
        }
        let price = p.priceOn(day: day)
        if let i = lines.firstIndex(where: { $0.sku == sku }) {
            let old = lines[i]
            lines[i] = Line(sku: copy sku, name: copy old.name, category: old.category, quantity: old.quantity + quantity, unitPrice: old.unitPrice)
        } else {
            lines.append(Line(sku: sku, name: copy p.name, category: p.category, quantity: quantity, unitPrice: price))
        }
    }

    public var subtotal: Int { lines.reduce(0) { $0 + $1.subtotal } }

    /// The total after the best combination of rules: every rule applies, but the discounts
    /// together never exceed half the subtotal; then the loyalty percentage.
    public func price(with rules: borrowing [any Discount]) -> Receipt {
        var out: [String] = []
        for l in borrow lines {
            out.append("\(l.quantity) x \(l.name) @ \(cents(l.unitPrice)) = \(cents(l.subtotal))")
        }
        var off = 0
        for r in borrow rules {
            if let note = r.describe(lines) {
                out.append("  " + note)
                off += r.apply(to: lines)
            }
        }
        let cap = subtotal / 2
        if off > cap {
            out.append("  discounts capped at \(cents(cap))")
            off = cap
        }
        var total = subtotal - off
        if customer.tier.percent > 0 {
            let loyalty = total * customer.tier.percent / 100
            out.append("  \(customer.tier) loyalty \(customer.tier.percent)%: -\(cents(loyalty))")
            total -= loyalty
        }
        out.append("total \(cents(total))")
        return Receipt(lines: out, total: total)
    }

    public func place() throws(OrderError) {
        try require(.open, to: "place")
        if lines.isEmpty { throw OrderError.empty(id) }
        status = .placed
    }

    public func ship(_ inv: borrowing Inventory, rules: borrowing [any Discount]) throws(OrderError) -> Receipt {
        try require(.placed, to: "ship")
        for l in borrow lines { inv.ship(copy l.sku, l.quantity) }
        status = .shipped
        let r = price(with: rules)
        customer.record(r.total)
        return r
    }

    public func cancel(_ inv: borrowing Inventory) throws(OrderError) {
        if status == .shipped || status == .cancelled {
            throw OrderError.wrongStatus(id: id, status: status, action: "cancel")
        }
        for l in borrow lines { inv.release(copy l.sku, l.quantity) }
        status = .cancelled
    }
}
