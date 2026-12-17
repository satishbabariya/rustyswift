enum Category: String, CaseIterable, Comparable {
    case tools, paint, garden, electrical

    static func < (a: Category, b: Category) -> Bool { a.rawValue < b.rawValue }
}

struct Item: Hashable, Comparable, CustomStringConvertible {
    let sku: String
    let name: String
    let category: Category
    /// price in cents
    let price: Int

    static func < (a: Item, b: Item) -> Bool { a.sku < b.sku }

    var description: String { "\(sku) \(name)" }
}

struct Stock: CustomStringConvertible {
    let item: Item
    var quantity: Int
    var reorderLevel: Int

    var value: Int { item.price * quantity }
    var needsReorder: Bool { quantity <= reorderLevel }

    var description: String { "\(item.sku) x\(quantity)" }
}

func dollars(_ cents: Int) -> String {
    let c = cents % 100
    return "$\(cents / 100).\(c < 10 ? "0" : "")\(c)"
}
