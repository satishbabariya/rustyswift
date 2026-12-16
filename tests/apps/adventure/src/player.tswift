final class Player {
    var location: String
    private(set) var inventory: [Item] = []
    var moves = 0
    var score = 0
    let capacity: Int

    init(at location: String, capacity: Int) {
        self.location = location
        self.capacity = capacity
    }

    var load: Int { inventory.reduce(0) { $0 + $1.weight } }

    var hasLight: Bool { inventory.contains { $0.lightSource } }

    func has(_ id: borrowing String) -> Bool {
        inventory.contains { $0.id == id }
    }

    /// Adds an item unless it is too heavy to carry.
    func pick(_ item: Item) -> Bool {
        if load + item.weight > capacity { return false }
        score += item.points
        inventory.append(item)
        return true
    }

    func drop(_ name: borrowing String) -> Item? {
        guard let i = inventory.firstIndex(where: { $0.name == name || $0.id == name }) else { return nil }
        let item = inventory.remove(at: i)
        score -= item.points
        return item
    }

    func inventoryText() -> String {
        if inventory.isEmpty { return "You carry nothing." }
        let names = inventory.map { $0.name }.sorted()
        return "You carry: " + names.joined(separator: ", ") + " (load \(load)/\(capacity))"
    }
}

/// What the player's state looked like at a save point.
struct Snapshot {
    let location: String
    let inventory: [Item]
    let score: Int
    let moves: Int
}
