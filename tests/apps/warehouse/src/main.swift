let catalog: [Item] = [
    Item(sku: "T-100", name: "hammer", category: .tools, price: 1299),
    Item(sku: "T-205", name: "wrench set", category: .tools, price: 3450),
    Item(sku: "P-010", name: "white paint", category: .paint, price: 2199),
    Item(sku: "P-011", name: "primer", category: .paint, price: 1599),
    Item(sku: "G-300", name: "hose", category: .garden, price: 2499),
    Item(sku: "E-042", name: "extension cord", category: .electrical, price: 1875),
    Item(sku: "E-007", name: "bulbs", category: .electrical, price: 650),
]

print("== sorted catalog ==")
var skus = SortedList(catalog.map { $0.sku })
print(skus)
print("count \(skus.count), first \(skus.first!), last \(skus.last!), middle \(skus[skus.count / 2])")
skus.insert("G-301")
skus.insert("A-001")
print("after inserts:", skus)
print("contains P-011:", skus.contains("P-011"), "contains Z-9:", skus.contains("Z-9"))
print("removed T-100:", skus.remove("T-100"), "again:", skus.remove("T-100"))
print("E..P:", skus.range("E", "P~"))
print("reversed:", Array(skus.reversed()).joined(separator: " "))
let prices = SortedList(catalog.map { $0.price })
print("cheapest three:", prices.prefix(3).map { dollars($0) }, "median:", dollars(prices[prices.count / 2]))

print("== floor ==")
var floor = Floor(aisles: 3, shelves: 3)
let quantities = ["T-100": 12, "T-205": 3, "P-010": 20, "P-011": 4, "G-300": 7, "E-042": 2, "E-007": 40]
for item in catalog {
    guard let spot = floor.firstFree else { break }
    floor[spot] = Stock(item: copy item, quantity: quantities[item.sku] ?? 0, reorderLevel: 5)
}
print(floor.map)
print("bins: \(floor.count), stocked: \(floor.stocked.count), free at \(floor.firstFree.map { $0.description } ?? "none")")
print("units: \(floor.stocked.totalUnits), value: \(dollars(floor.stocked.totalValue))")

print("== movements ==")
let moves: [(String, Int)] = [("T-205", -3), ("E-007", -15), ("X-1", 5), ("P-011", 6), ("G-300", -2)]
for (sku, delta) in moves {
    let ok = floor.adjust(sku, by: delta)
    let where_ = floor.location(of: sku).map { "\($0)" } ?? "gone"
    print("\(sku) \(delta > 0 ? "+" : "")\(delta): \(ok ? "ok" : "unknown"), now at \(where_)")
}
print(floor.map)

print("== reports ==")
let stock = floor.stocked
let reorder = stock.filter { $0.needsReorder }.map { $0.item.sku }
print("reorder:", reorder)
for s in top(3, of: stock, by: { $0.value }) {
    print("  \(s.item.name): \(dollars(s.value))")
}
let byCategory = Dictionary(grouping: stock, by: { $0.item.category })
for category in byCategory.keys.sorted() {
    let entries = byCategory[category]!
    print("\(category.rawValue): \(entries.count) skus, \(entries.totalUnits) units, \(dollars(entries.totalValue))")
}
let aisleRuns = runs(floor.indices.filter { floor[$0] != nil }, by: { $0.aisle })
print("stocked bins per aisle:", aisleRuns.map { "\($0.0):\($0.1)" }.joined(separator: " "))
let firstPaint = floor.firstIndex { $0?.item.category == .paint }
print("first paint bin:", firstPaint.map { "\($0)" } ?? "none")
let locations = SortedList(floor.indices.filter { floor[$0]?.needsReorder == true })
print("low bins:", locations.map { $0.description }.joined(separator: ", "))

print("== orders ==")
let orders = [
    Order(id: 1, lines: [OrderLine(sku: "E-007", quantity: 5), OrderLine(sku: "T-100", quantity: 2)]),
    Order(id: 2, lines: [OrderLine(sku: "P-010", quantity: 1), OrderLine(sku: "Z-999", quantity: 1)]),
    Order(id: 3, lines: [OrderLine(sku: "B-1", quantity: 1)]),
    Order(id: 4, lines: [OrderLine(sku: "E-042", quantity: 3)]),
    Order(id: 5, lines: [OrderLine(sku: "P-011", quantity: 10), OrderLine(sku: "G-300", quantity: 5), OrderLine(sku: "P-010", quantity: 4)]),
]
var filled = 0
var problems: [String] = []
for order in borrow orders {
    do {
        let visited = try floor.fill(order)
        filled += 1
        print("order \(order.id): picked from \(visited.map { $0.description }.joined(separator: " -> "))")
    } catch {
        // `fill` throws only `PickError`s (typed throws), so `error` is one
        problems.append("order \(order.id): \(error)")
    }
}
print("filled \(filled) of \(orders.count)")
for p in problems {
    print("  " + p)
}
print(floor.map)
print("left: \(floor.stocked.totalUnits) units in \(floor.stocked.count) bins, \(dollars(floor.stocked.totalValue))")
