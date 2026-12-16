// An inventory system with classes: products shared by reference between a catalog and
// warehouses, transfers, order fulfilment across warehouses, low-stock alerts through a stored
// closure, and an audit log.
// Ownership: a second reference to an object is made with `copy`, and a dictionary key used again
// is passed as `copy sku` (valid Swift 5.9+ on locals).
final class Product {
    let sku: String
    let name: String
    var priceCents: Int

    init(sku: String, name: String, priceCents: Int) {
        self.sku = sku
        self.name = name
        self.priceCents = priceCents
    }
}

final class Warehouse {
    let code: String
    var stock: [String: Int] = [:]

    init(code: String) {
        self.code = code
    }

    func quantity(of sku: borrowing String) -> Int {
        stock[copy sku] ?? 0
    }
}

struct OrderLine {
    let sku: String
    let quantity: Int
}

enum InventoryError: Error {
    case unknownProduct(String)
    case insufficient(sku: String, wanted: Int, available: Int)
}

final class Inventory {
    var catalog: [String: Product] = [:]
    var warehouses: [Warehouse] = []
    var log: [String] = []
    var lowStockThreshold = 3
    var onLowStock: ((String, Int) -> Void)? = nil

    func add(_ p: Product) {
        catalog[p.sku] = p
    }

    func receive(_ sku: String, _ qty: Int, at index: Int) throws {
        guard catalog[copy sku] != nil else {
            throw InventoryError.unknownProduct(sku)
        }
        warehouses[index].stock[copy sku, default: 0] += qty
        log.append("recv \(sku) x\(qty) @\(warehouses[index].code)")
    }

    func total(_ sku: borrowing String) -> Int {
        warehouses.reduce(0) { $0 + $1.quantity(of: sku) }
    }

    func transfer(_ sku: String, _ qty: Int, from a: Int, to b: Int) -> Bool {
        let src = warehouses[a]
        let dst = warehouses[b]
        guard src.quantity(of: sku) >= qty else {
            log.append("transfer failed \(sku)")
            return false
        }
        src.stock[copy sku]! -= qty
        dst.stock[copy sku, default: 0] += qty
        log.append("move \(sku) x\(qty) \(src.code)->\(dst.code)")
        return true
    }

    func fulfil(_ lines: [OrderLine]) throws -> Int {
        for i in 0..<lines.count {
            let sku = lines[i].sku
            guard catalog[copy sku] != nil else {
                throw InventoryError.unknownProduct(sku)
            }
            let available = total(sku)
            if available < lines[i].quantity {
                throw InventoryError.insufficient(sku: sku, wanted: lines[i].quantity, available: available)
            }
        }
        var cents = 0
        for line in lines {
            let sku = line.sku
            var remaining = line.quantity
            for w in warehouses where remaining > 0 {
                let take = min(remaining, w.quantity(of: sku))
                if take > 0 {
                    w.stock[copy sku]! -= take
                    remaining -= take
                    log.append("pick \(sku) x\(take) @\(w.code)")
                }
            }
            cents += line.quantity * catalog[copy sku]!.priceCents
            let left = total(sku)
            if left <= lowStockThreshold, let alert = onLowStock {
                alert(sku, left)
            }
        }
        return cents
    }
}

func money(_ cents: Int) -> String {
    let c = cents % 100
    return "$\(cents / 100).\(c < 10 ? "0" : "")\(c)"
}

let inv = Inventory()
inv.warehouses = [Warehouse(code: "NYC"), Warehouse(code: "SFO")]
let widget = Product(sku: "W1", name: "Widget", priceCents: 250)
inv.add(copy widget)
inv.add(Product(sku: "G7", name: "Gadget", priceCents: 1999))
var alerts: [String] = []
inv.onLowStock = { sku, left in
    print("ALERT: \(sku) down to \(left)")
}
do {
    try inv.receive("W1", 10, at: 0)
    try inv.receive("W1", 4, at: 1)
    try inv.receive("G7", 2, at: 1)
    try inv.receive("Z9", 1, at: 0)
} catch InventoryError.unknownProduct(let sku) {
    print("unknown product \(sku)")
}
print(inv.total("W1"), inv.total("G7"), inv.transfer("W1", 3, from: 0, to: 1), inv.transfer("G7", 1, from: 0, to: 1))
print(inv.warehouses.map { "\($0.code):\($0.quantity(of: "W1"))" })
widget.priceCents = 300
let orders: [[OrderLine]] = [
    [OrderLine(sku: "W1", quantity: 9), OrderLine(sku: "G7", quantity: 1)],
    [OrderLine(sku: "W1", quantity: 10)],
    [OrderLine(sku: "X", quantity: 1)],
    [OrderLine(sku: "W1", quantity: 4), OrderLine(sku: "G7", quantity: 1)],
]
for order in orders {
    do {
        let cents = try inv.fulfil(order)
        print("charged \(money(cents))")
    } catch InventoryError.insufficient(let sku, let wanted, let available) {
        print("cannot fulfil: \(sku) wanted \(wanted), have \(available)")
    } catch {
        print("failed: \(error)")
    }
}
print(inv.total("W1"), inv.total("G7"), inv.catalog["W1"]!.priceCents, inv.catalog["W1"]! === widget)
print(inv.log.count)
for entry in inv.log.suffix(5) {
    print(entry)
}
print(alerts.isEmpty)
