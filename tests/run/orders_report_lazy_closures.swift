struct Order { let id: Int; let items: [(sku: String, qty: Int, price: Double)]; var shipped = false }
extension Order {
    var total: Double { items.reduce(0) { $0 + Double($1.qty) * $1.price } }
    var skus: [String] { items.map(\.sku) }
}
var orders = [
    Order(id: 1, items: [("A", 2, 9.99), ("B", 1, 5.0)]),
    Order(id: 2, items: [("A", 1, 9.99)]),
    Order(id: 3, items: [("C", 4, 2.5), ("B", 2, 5.0)]),
]
orders[1].shipped = true
let revenue = orders.map(\.total).reduce(0, +)
print("revenue:", (revenue * 100).rounded() / 100)
let qtyBySku = orders.flatMap(\.items).reduce(into: [String: Int]()) { $0[$1.sku, default: 0] += $1.qty }
print(qtyBySku.sorted(by: { $0.key < $1.key }).map { "\($0.key)x\($0.value)" })
let pending = orders.filter { !$0.shipped }.sorted { $0.total > $1.total }
print(pending.map(\.id), pending.first.map { "\($0.id): \($0.total)" } ?? "none")
let bigSpenders = orders.lazy.filter { $0.total > 15 }.map(\.id)
print(Array(bigSpenders))
let summary = orders.map { o in "#\(o.id) [\(o.skus.joined(separator: "+"))] \(o.shipped ? "shipped" : "pending")" }
summary.forEach { print($0) }
let (cheap, pricey) = orders.reduce(into: ([Int](), [Int]())) { acc, o in o.total < 15 ? acc.0.append(o.id) : acc.1.append(o.id) }
print(cheap, pricey)
let firstBig = orders.lazy.filter { $0.total > 20 }.first
print(firstBig?.id ?? -1, orders.lazy.map { $0.items.count }.max() ?? 0)
let letters2: [Character] = ["q", "r"]
print(letters2.lazy.first(where: { _ in true }) ?? "-", letters2.lazy.first ?? "-", letters2.lazy.filter { $0 > "z" }.first ?? "-")
print([3, 1, 2].lazy.map { $0 * 2 }.max() ?? 0)
