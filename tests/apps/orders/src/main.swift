// An order-fulfilment system: catalog, warehouse stock, orders, invoices and reports.

let products = [
    Product(id: "HW-100", name: "Keyboard", category: .hardware, price: Money(dollars: 49, cents: 99)),
    Product(id: "HW-200", name: "Monitor", category: .hardware, price: Money(dollars: 219)),
    Product(id: "HW-300", name: "Cable", category: .hardware, price: Money(dollars: 4, cents: 50)),
    Product(id: "SW-100", name: "Editor licence", category: .software, price: Money(dollars: 89), taxable: false),
    Product(id: "SW-200", name: "Backup suite", category: .software, price: Money(dollars: 35, cents: 25), taxable: false),
    Product(id: "SV-100", name: "Setup visit", category: .service, price: Money(dollars: 120)),
]

let catalog = Catalog(products)
print("catalog: \(catalog.count) products")
print("found:", catalog.findAll(["HW-200", "XX-1", "SV-100"]).map(\.name))

var wh = Warehouse()
for (id, n) in [("HW-100", 10), ("HW-200", 4), ("HW-300", 25), ("SW-100", 6), ("SW-200", 2)] {
    wh.receive(id, n)
}

let alice = Customer(name: "Alice", tier: .gold, creditLimit: Money(dollars: 2000))
let bob = Customer(name: "Bob", tier: .bronze, creditLimit: Money(dollars: 300))
let carol = Customer(name: "Carol", tier: .silver, creditLimit: Money(dollars: 1000))

let rules: [any PricingRule] = [
    BulkRule(minQuantity: 10, off: Money(dollars: 20)),
    makeDefaultRule(),
    CategoryRule(category: .hardware, percentOff: 3),
]
let shop = Fulfilment(catalog: catalog, warehouse: wh, rules: rules)

let requests: [(Customer, [(String, Int)])] = [
    (alice, [("HW-200", 2), ("HW-300", 4), ("SV-100", 1)]),
    (bob, [("HW-100", 1), ("SW-200", 1)]),
    (bob, [("HW-200", 1)]),
    (carol, [("SW-200", 2)]),
    (carol, []),
    (alice, [("ZZ-9", 1)]),
    (carol, [("HW-100", 3), ("HW-300", 10), ("SW-100", 2)]),
    (alice, [("HW-200", 3)]),
]

var number = 1
for (customer, items) in requests {
    switch shop.place(number: number, customer: customer, items: items) {
    case .success(let inv):
        print("order \(number): invoice \(inv)")
    case .failure(let err):
        print("order \(number): rejected, \(err)")
    }
    number += 1
}

print("")
for o in shop.orders {
    if case .fulfilled = o.state {
        for line in invoice(o) { print(line) }
        if let (label, amount) = bestRule(shop.rules, for: o) {
            print("  best promotion: \(label) \(amount)")
        }
    }
}

print("")
print("== by state")
let byState = Dictionary(grouping: shop.orders) { (o: Order) -> String in
    switch o.state {
    case .pending: return "pending"
    case .fulfilled: return "fulfilled"
    case .rejected: return "rejected"
    }
}
for key in byState.keys.sorted() {
    print(key, byState[key]!.map(\.number))
}

print("== revenue by customer")
let revenue = shop.orders.reduce(into: [String: Money]()) { acc, o in
    if case .fulfilled = o.state { acc[o.customer.name, default: .zero] += o.total }
}
for (name, m) in revenue.sorted(by: { $0.value > $1.value }) {
    print(pad(name, 8), m)
}

print("== units by category")
let fulfilledLines = shop.orders.filter { $0.state != .pending && $0.lines.count > 0 }.flatMap(\.lines)
let units = Dictionary(grouping: fulfilledLines, by: \.product.category).mapValues { $0.sum { $0.quantity } }
for c in Category.allCases.sorted() {
    print(c.rawValue, units[c] ?? 0)
}

print("== stock")
for (id, n) in shop.warehouse.stock.sorted(by: { $0.key < $1.key }) {
    print(id, n)
}
print("low:", shop.warehouse.lowItems)
print("moves:", shop.warehouse.log.count)
let total = shop.orders.sum { o -> Money in
    if case .fulfilled = o.state { return o.total }
    return .zero
}
print("grand total:", total)
print("history of #1:", shop.orders.first { $0.number == 1 }!.history)
print("history of #3:", shop.orders.first { $0.number == 3 }!.history)
let tiers = Set(shop.orders.map(\.customer.tier)).sorted()
print("tiers:", tiers.map { "\($0)" }.joined(separator: ","))
