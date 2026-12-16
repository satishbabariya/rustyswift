// Ownership: `copy` (valid Swift 5.9+) gives each order task its own reference to the actor,
// and the group its own copy of the order list.
// An inventory actor shared by concurrent order tasks. Each order reserves stock atomically
// (a check and an update with no suspension point between them), so no item is oversold
// however the orders interleave. The report only shows totals and sorted lists.
enum OrderError: Error, CustomStringConvertible {
    case unknownItem(String)
    case outOfStock(String, wanted: Int, left: Int)

    var description: String {
        switch self {
        case .unknownItem(let item): return "unknown item \(item)"
        case .outOfStock(let item, let wanted, let left): return "\(item): wanted \(wanted), \(left) left"
        }
    }
}

actor Inventory {
    var stock: [String: Int]
    var log: [String] = []

    init(_ stock: [String: Int]) {
        self.stock = stock
    }

    func reserve(_ item: String, _ count: Int) throws -> Int {
        guard let left = stock[item] else { throw OrderError.unknownItem(item) }
        guard left >= count else { throw OrderError.outOfStock(item, wanted: count, left: left) }
        stock[item] = left - count
        log.append("\(item) x\(count)")
        return left - count
    }

    func restock(_ item: String, _ count: Int) {
        stock[item, default: 0] += count
    }

    func snapshot() -> [String] {
        stock.keys.sorted().map { "\($0)=\(stock[$0]!)" }
    }

    func reservations() -> Int {
        log.count
    }
}

struct Order {
    let id: Int
    let item: String
    let count: Int
}

let inventory = Inventory(["apple": 10, "pear": 4, "plum": 0])
var orders: [Order] = []
for i in 0..<12 {
    let items = ["apple", "pear", "plum", "kiwi"]
    orders.append(Order(id: i, item: items[i % 4], count: 1 + i % 3))
}

let results: [(Int, String)] = await withTaskGroup(of: (Int, String).self) { group in
    for order in copy orders {
        let inv = copy inventory
        group.addTask {
            await Task.yield()
            do {
                _ = try await inv.reserve(order.item, order.count)
                return (order.id, "ok")
            } catch is OrderError {
                return (order.id, "rejected")
            } catch {
                return (order.id, "error")
            }
        }
    }
    var all: [(Int, String)] = []
    for await r in group {
        all.append(r)
    }
    return all.sorted { $0.0 < $1.0 }
}

// which pear orders win depends on the interleaving, but not how many, and nothing is lost
var acceptedCount = 0
var reserved: [String: Int] = [:]
for order in orders where results[order.id].1 == "ok" {
    acceptedCount += 1
    reserved[order.item, default: 0] += order.count
}
print("accepted:", acceptedCount, "of", results.count)
let left = await inventory.stock
for (item, initial) in [("apple", 10), ("pear", 4), ("plum", 0)] {
    print(item, left[item]! + reserved[item, default: 0] == initial)
}
print("reservations logged:", await inventory.reservations())

// orders for unknown items are rejected whatever the timing
for (id, status) in results where id % 4 == 3 {
    print("order \(id): \(status)")
}

await inventory.restock("plum", 5)
await inventory.restock("fig", 2)
do {
    _ = try await inventory.reserve("plum", 6)
} catch {
    print(error)
}
print(try await inventory.reserve("plum", 5))
print(await inventory.snapshot().filter { !$0.hasPrefix("pear") })
