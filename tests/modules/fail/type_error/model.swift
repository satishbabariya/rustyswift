struct Item {
    var price: Int
}

// The error is in this file, not in main.swift.
func total(of items: [Item]) -> Int {
    items.map { $0.price }.reduce(0, +) + "tax"
}
