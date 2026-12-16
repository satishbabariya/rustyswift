import Commerce

let inv = Inventory()
inv.add(Product(sku: "APL", name: "Apples (kg)", category: .produce, unitPrice: 320), quantity: 40)
inv.add(Product(sku: "BRD", name: "Sourdough", category: .bakery, unitPrice: 550), quantity: 12)
inv.add(Perishable(sku: "MLK", name: "Milk", category: .dairy, unitPrice: 189, sellBy: 3), quantity: 20)
inv.add(Perishable(sku: "YOG", name: "Yogurt", category: .dairy, unitPrice: 99, sellBy: 2), quantity: 30)
inv.add(Product(sku: "SOP", name: "Soap", category: .household, unitPrice: 425), quantity: 6)

let rules: [any Discount] = [
    CategorySale(category: .dairy, percent: 10),
    BuyGetFree(sku: "BRD", buy: 2, free: 1),
    SpendThreshold(threshold: 5_000, amount: 500),
]

print("catalog:")
for sku in inv.skus {
    let p = try! inv.product(sku)
    print("  " + p.label() + " " + cents(p.unitPrice) + " x\(inv.available(sku))")
}
print("stock value: \(cents(inv.valuation()))")
print("rules: " + rules.map { $0.title }.joined(separator: "; "))

let ana = Customer(name: "Ana")
let ben = Customer(name: "Ben", tier: .silver)
var nextID = 100
var orders: [Order] = []

func newOrder(_ c: borrowing Customer) -> Order {
    nextID += 1
    let o = Order(id: nextID, customer: copy c)
    orders.append(copy o)
    return o
}

func attempt(_ what: String, _ body: () throws(OrderError) -> Void) {
    do {
        try body()
    } catch {
        print("  ! \(what): \(error)")
    }
}

func ship(_ o: borrowing Order) {
    do {
        let r = try o.ship(inv, rules: rules)
        print("  shipped #\(o.id) to \(o.customer.name):")
        for l in r.lines { print("    " + l) }
    } catch {
        print("  ! ship #\(o.id): \(error)")
    }
}

for day in 1...4 {
    print("-- day \(day) --")
    switch day {
    case 1:
        let o = newOrder(ana)
        attempt("add") { try o.add("APL", 5, from: inv, day: day) }
        attempt("add") { try o.add("BRD", 3, from: inv, day: day) }
        attempt("add") { try o.add("MLK", 2, from: inv, day: day) }
        attempt("add") { try o.add("APL", 2, from: inv, day: day) }
        attempt("add") { try o.add("XYZ", 1, from: inv, day: day) }
        attempt("add") { try o.add("SOP", 9, from: inv, day: day) }
        attempt("place") { try o.place() }
        ship(o)
        let b = newOrder(ben)
        attempt("add") { try b.add("SOP", 4, from: inv, day: day) }
        attempt("add") { try b.add("YOG", 6, from: inv, day: day) }
        attempt("place") { try b.place() }
        print("  #\(b.id) placed, SOP available now \(inv.available("SOP"))")
    case 2:
        let c = newOrder(ana)
        attempt("add") { try c.add("SOP", 3, from: inv, day: day) }
        attempt("add") { try c.add("YOG", 4, from: inv, day: day) }
        attempt("ship before placing") { _ = try c.ship(inv, rules: rules) }
        attempt("cancel") { try c.cancel(inv) }
        attempt("cancel again") { try c.cancel(inv) }
        attempt("add after cancel") { try c.add("APL", 1, from: inv, day: day) }
        print("  SOP available after cancel: \(inv.available("SOP"))")
        let e = newOrder(ben)
        attempt("place empty") { try e.place() }
    case 3:
        ship(orders[1])
        let d = newOrder(ana)
        attempt("add") { try d.add("BRD", 7, from: inv, day: day) }
        attempt("add") { try d.add("MLK", 10, from: inv, day: day) }
        attempt("add") { try d.add("YOG", 1, from: inv, day: day) }
        attempt("add") { try d.add("APL", 20, from: inv, day: day) }
        attempt("place") { try d.place() }
        ship(d)
    default:
        let f = newOrder(ben)
        attempt("add") { try f.add("MLK", 1, from: inv, day: day) }
        attempt("add") { try f.add("BRD", 2, from: inv, day: day) }
        attempt("place") { try f.place() }
        ship(f)
        attempt("ship twice") { _ = try f.ship(inv, rules: rules) }
    }
}

print("-- summary --")
for o in orders {
    print("  #\(o.id) \(o.customer.name) \(o.status.rawValue) lines=\(o.lines.count) subtotal=\(cents(o.subtotal))")
}
for c in [ana, ben] {
    print("  \(c.name): spent \(cents(c.lifetimeSpend)), tier \(c.tier)")
}
print("low stock (< 5): " + inv.lowStock(threshold: 5).map { "\($0.0)=\($0.1)" }.joined(separator: ", "))
print("stock value: \(cents(inv.valuation()))")
print("movements: \(inv.movements.count), last: " + inv.movements.suffix(3).joined(separator: " | "))
var byCategory: [Category: Int] = [:]
for o in orders where o.status == .shipped {
    for l in o.lines { byCategory[l.category, default: 0] += l.subtotal }
}
for cat in Category.allCases {
    print("  \(cat.rawValue): \(cents(byCategory[cat, default: 0]))")
}
