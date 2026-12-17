/// One line of a customer order.
struct OrderLine {
    let sku: String
    let quantity: Int
}

struct Order {
    let id: Int
    let lines: [OrderLine]
}

enum PickError: Error, CustomStringConvertible {
    case unknownSku(String)
    case shortage(sku: String, wanted: Int, available: Int)

    var description: String {
        switch self {
        case .unknownSku(let sku): return "unknown sku \(sku)"
        case let .shortage(sku, wanted, available): return "short of \(sku): wanted \(wanted), have \(available)"
        }
    }
}

/// A walk through the floor that visits the bins an order needs, in floor order, so a picker
/// never doubles back. It is its own sequence: each step is a bin and what to take from it.
struct PickRoute: Sequence, IteratorProtocol {
    private var stops: [(Location, String, Int)]
    private var position = 0

    init(_ stops: [(Location, String, Int)]) {
        self.stops = stops.sorted { $0.0 < $1.0 }
    }

    mutating func next() -> (Location, String, Int)? {
        guard position < stops.count else { return nil }
        defer { position += 1 }
        return stops[position]
    }
}

extension Floor {
    /// Plans the route for `order`, or says why it cannot be filled. Nothing is taken yet.
    func route(for order: borrowing Order) throws(PickError) -> PickRoute {
        var stops: [(Location, String, Int)] = []
        for line in borrow order.lines {
            guard let at = location(of: line.sku), let stock = self[at] else {
                throw PickError.unknownSku(copy line.sku)
            }
            guard stock.quantity >= line.quantity else {
                throw PickError.shortage(sku: copy line.sku, wanted: line.quantity, available: stock.quantity)
            }
            stops.append((at, copy line.sku, line.quantity))
        }
        return PickRoute(stops)
    }

    /// Fills `order` all or nothing; returns the bins visited.
    mutating func fill(_ order: borrowing Order) throws(PickError) -> [Location] {
        var visited: [Location] = []
        for (at, sku, quantity) in try route(for: order) {
            _ = adjust(sku, by: -quantity)
            visited.append(at)
        }
        return visited
    }
}
