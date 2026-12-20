// MARK: - Pricing rules

protocol PricingRule {
    var label: String { get }
    func adjustment(for order: Order) -> Money
}

struct BulkRule: PricingRule {
    let minQuantity: Int
    let off: Money
    var label: String { "bulk \(minQuantity)+" }
    func adjustment(for order: Order) -> Money {
        let n = order.lines.reduce(0) { $0 + $1.quantity }
        return n >= minQuantity ? Money.zero - off : .zero
    }
}

struct CategoryRule: PricingRule {
    let category: Category
    let percentOff: Int
    var label: String { "\(percentOff)% off \(category)" }
    func adjustment(for order: Order) -> Money {
        let base = order.lines.filter { $0.product.category == category }.reduce(Money.zero) { $0 + $1.total }
        return Money.zero - base.percent(percentOff)
    }
}

func bestRule(_ rules: [any PricingRule], for order: Order) -> (String, Money)? {
    rules.map { ($0.label, $0.adjustment(for: order)) }
        .filter { $0.1 < .zero }
        .min { $0.1 < $1.1 }
}

func makeDefaultRule() -> some PricingRule {
    CategoryRule(category: .service, percentOff: 15)
}

// MARK: - Fulfilment

final class Fulfilment {
    var warehouse: Warehouse
    let catalog: Catalog
    let rules: [any PricingRule]
    private var nextInvoice = 1000
    private(set) var orders: [Order] = []
    private var spent: [String: Money] = [:]

    init(catalog: Catalog, warehouse: Warehouse, rules: [any PricingRule]) {
        self.catalog = catalog
        self.warehouse = warehouse
        self.rules = rules
    }

    func place(number: Int, customer: Customer, items: [(String, Int)]) -> Result<Int, FulfilmentError> {
        do {
            let invoice = try fulfil(number: number, customer: customer, items: items)
            return .success(invoice)
        } catch {
            var order = Order(number: number, customer: customer, lines: [])
            order.state = .rejected(reason: error.description)
            orders.append(order)
            return .failure(error)
        }
    }

    private func fulfil(number: Int, customer: Customer, items: [(String, Int)]) throws(FulfilmentError) -> Int {
        guard !items.isEmpty else { throw .emptyOrder }
        var lines: [Line] = []
        for (id, qty) in items {
            guard let p = catalog.find(id) else { throw .unknownProduct(id) }
            lines.append(Line(product: p, quantity: qty))
        }
        var order = Order(number: number, customer: customer, lines: lines)
        let already = spent[customer.name] ?? .zero
        if already + order.total > customer.creditLimit {
            throw .creditLimit(already + order.total - customer.creditLimit)
        }
        // check every line before taking any stock
        for line in lines where line.product.category != .service {
            let have = warehouse.stock[line.product.id] ?? 0
            if have < line.quantity {
                throw .outOfStock(id: line.product.id, wanted: line.quantity, have: have)
            }
        }
        for line in lines where line.product.category != .service {
            try warehouse.take(line.product.id, line.quantity)
        }
        nextInvoice += 1
        order.state = .fulfilled(invoice: nextInvoice)
        spent[customer.name, default: .zero] += order.total
        orders.append(order)
        return nextInvoice
    }
}

// MARK: - Reports

extension Sequence {
    func sum<N: AdditiveArithmetic>(_ f: (Element) -> N) -> N {
        reduce(.zero) { $0 + f($1) }
    }
}

extension Money: AdditiveArithmetic {}

func pad(_ s: String, _ n: Int) -> String {
    s.count >= n ? s : s + String(repeating: " ", count: n - s.count)
}

func lpad(_ s: String, _ n: Int) -> String {
    s.count >= n ? s : String(repeating: " ", count: n - s.count) + s
}

func invoice(_ o: Order) -> [String] {
    var out = ["Order #\(o.number) for \(o.customer.name) (\(o.customer.tier))"]
    for l in o.lines {
        out.append("  " + pad(l.product.name, 18) + lpad("\(l.quantity)", 3) + " x "
            + lpad("\(l.product.price)", 9) + lpad("\(l.total)", 11))
    }
    out.append("  " + pad("subtotal", 33) + lpad("\(o.subtotal)", 11))
    if o.discount > .zero {
        out.append("  " + pad("discount", 33) + lpad("-\(o.discount)", 11))
    }
    out.append("  " + pad("tax", 33) + lpad("\(o.tax)", 11))
    out.append("  " + pad("total", 33) + lpad("\(o.total)", 11))
    return out
}
