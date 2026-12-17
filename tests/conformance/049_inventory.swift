// An inventory keyed by name: optional binding on dictionary lookups, structs in dictionaries.
// Ownership: a dictionary subscript takes its key by value in rustyswift, so the key is passed as `copy name`.
struct Item {
    let name: String
    var quantity: Int
    let price: Double
    var total: Double { Double(quantity) * price }
}

struct Inventory {
    private var items: [String: Item] = [:]

    mutating func add(_ name: String, quantity: Int, price: Double) {
        if var existing = items[copy name] {
            existing.quantity += quantity
            items[copy name] = existing
        } else {
            items[copy name] = Item(name: name, quantity: quantity, price: price)
        }
    }

    mutating func remove(_ name: String, quantity: Int) -> Bool {
        guard var item = items[copy name], item.quantity >= quantity else { return false }
        item.quantity -= quantity
        if item.quantity == 0 {
            items[copy name] = nil
        } else {
            items[name] = item
        }
        return true
    }

    var totalValue: Double {
        items.values.reduce(0) { $0 + $1.total }
    }

    func report() -> [String] {
        items.values.sorted { $0.name < $1.name }.map { "\($0.name) x\($0.quantity) @ \($0.price) = \($0.total)" }
    }
}

var inv = Inventory()
inv.add("apple", quantity: 10, price: 0.5)
inv.add("pear", quantity: 4, price: 0.75)
inv.add("apple", quantity: 5, price: 0.5)
inv.add("melon", quantity: 1, price: 3.25)
print(inv.remove("pear", quantity: 2))
print(inv.remove("melon", quantity: 1))
print(inv.remove("kiwi", quantity: 1))
print(inv.remove("apple", quantity: 100))
for line in inv.report() {
    print(line)
}
print("total value: \(inv.totalValue)")
