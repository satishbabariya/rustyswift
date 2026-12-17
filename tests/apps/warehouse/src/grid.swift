import Foundation

/// A bin position: aisle, then shelf.
struct Location: Comparable, Hashable, Copyable, CustomStringConvertible {
    let aisle: Int
    let shelf: Int

    static func < (a: Location, b: Location) -> Bool {
        a.aisle != b.aisle ? a.aisle < b.aisle : a.shelf < b.shelf
    }

    var description: String { "\(Character(UnicodeScalar(UInt8(65 + aisle))))\(shelf + 1)" }
}

/// The warehouse floor: aisles of shelves, each shelf holding one stock entry or nothing.
/// As a Collection it visits every bin, aisle by aisle, with a `Location` as its index.
struct Floor: Collection {
    let aisles: Int
    let shelves: Int
    private var bins: [[Stock?]]

    init(aisles: Int, shelves: Int) {
        self.aisles = aisles
        self.shelves = shelves
        bins = Array(repeating: Array(repeating: nil, count: shelves), count: aisles)
    }

    var startIndex: Location { Location(aisle: 0, shelf: 0) }
    var endIndex: Location { Location(aisle: aisles, shelf: 0) }

    func index(after i: Location) -> Location {
        i.shelf + 1 < shelves ? Location(aisle: i.aisle, shelf: i.shelf + 1) : Location(aisle: i.aisle + 1, shelf: 0)
    }

    subscript(position: Location) -> Stock? {
        get { bins[position.aisle][position.shelf] }
        set { bins[position.aisle][position.shelf] = newValue }
    }

    /// The first empty bin, aisle by aisle.
    var firstFree: Location? {
        indices.first { self[$0] == nil }
    }

    func location(of sku: borrowing String) -> Location? {
        indices.first { self[$0]?.item.sku == sku }
    }

    mutating func adjust(_ sku: borrowing String, by delta: Int) -> Bool {
        guard let at = location(of: sku), var stock = self[at] else { return false }
        stock.quantity += delta
        self[at] = stock.quantity > 0 ? stock : nil
        return true
    }

    /// One line per aisle: `[label:quantity]`, `.` for an empty bin.
    var map: String {
        (0..<aisles).map { a in
            (0..<shelves).map { s in
                let loc = Location(aisle: a, shelf: s)
                guard let stock = self[loc] else { return "  .   " }
                let label = "\(loc):\(stock.quantity)"
                return String((label + String(repeating: " ", count: 6)).prefix(6))
            }.joined(separator: "|")
        }.joined(separator: "\n")
    }
}
