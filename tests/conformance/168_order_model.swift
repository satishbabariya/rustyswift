// Data modelling without Codable: an order system of nested structs and a String-backed enum,
// computed totals, validated status transitions, and a summary grouped by status.
enum Status: String {
    case pending, paid, shipped, cancelled
    func canMove(to next: Status) -> Bool {
        switch (self, next) {
        case (.pending, .paid), (.pending, .cancelled), (.paid, .shipped), (.paid, .cancelled):
            return true
        default:
            return false
        }
    }
}

struct Item {
    let sku: String
    let price: Int
    let qty: Int
    var subtotal: Int { price * qty }
}

struct Order {
    let id: Int
    var items: [Item]
    var status: Status = .pending
    var total: Int { items.reduce(0) { $0 + $1.subtotal } }
    mutating func move(to next: Status) -> Bool {
        guard status.canMove(to: next) else {
            return false
        }
        status = next
        return true
    }
}

var orders = [
    Order(id: 1, items: [Item(sku: "A", price: 300, qty: 2)]),
    Order(id: 2, items: [Item(sku: "B", price: 150, qty: 1), Item(sku: "C", price: 25, qty: 4)]),
    Order(id: 3, items: []),
]
print(orders[0].move(to: .paid), orders[0].move(to: .shipped), orders[0].move(to: .paid))
print(orders[1].move(to: .shipped), orders[1].move(to: .cancelled))
for o in copy orders {
    print(o.id, o.status.rawValue, o.total, o.items.map { $0.sku })
}
var byStatus: [String: Int] = [:]
for o in orders {
    byStatus[o.status.rawValue, default: 0] += o.total
}
print(byStatus.sorted { $0.key < $1.key }.map { "\($0.key): \($0.value)" })
print(Status(rawValue: "paid") != nil, Status(rawValue: "lost") == nil)
