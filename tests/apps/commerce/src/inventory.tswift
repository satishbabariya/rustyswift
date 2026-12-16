public enum StockError: Error, Equatable, CustomStringConvertible {
    case unknownSKU(String)
    case insufficient(sku: String, available: Int, requested: Int)
    case expired(String)

    public var description: String {
        switch self {
        case .unknownSKU(let s): return "unknown SKU \(s)"
        case .insufficient(let s, let a, let r): return "only \(a) of \(s) available, \(r) requested"
        case .expired(let s): return "\(s) is past its sell-by day"
        }
    }
}

/// Stock levels with reservations: a reserved unit is not available to other orders until it is
/// released or shipped.
public final class Inventory {
    private var products: [String: any Stockable] = [:]
    private var onHand: [String: Int] = [:]
    private var reserved: [String: Int] = [:]
    public private(set) var movements: [String] = []

    public init() {}

    public func add(_ p: any Stockable, quantity: Int) {
        let sku = p.sku
        products[copy sku] = p
        onHand[copy sku, default: 0] += quantity
        movements.append("+\(quantity) \(sku)")
    }

    public func product(_ sku: borrowing String) throws(StockError) -> any Stockable {
        guard let p = products[sku] else { throw StockError.unknownSKU(copy sku) }
        return p
    }

    public func available(_ sku: borrowing String) -> Int {
        onHand[sku, default: 0] - reserved[sku, default: 0]
    }

    public func reserve(_ sku: String, _ n: Int, day: Int) throws(StockError) {
        let p = try product(sku)
        if !p.sellable(on: day) { throw StockError.expired(copy sku) }
        let a = available(sku)
        if a < n { throw StockError.insufficient(sku: copy sku, available: a, requested: n) }
        reserved[copy sku, default: 0] += n
        movements.append("reserve \(n) \(sku)")
    }

    public func release(_ sku: String, _ n: Int) {
        reserved[copy sku, default: 0] -= n
        movements.append("release \(n) \(sku)")
    }

    public func ship(_ sku: String, _ n: Int) {
        reserved[copy sku, default: 0] -= n
        onHand[copy sku, default: 0] -= n
        movements.append("ship \(n) \(sku)")
    }

    /// SKUs whose available stock is below `threshold`, sorted.
    public func lowStock(threshold: Int) -> [(String, Int)] {
        var out: [(String, Int)] = []
        for sku in onHand.keys.sorted() where available(sku) < threshold {
            out.append((copy sku, available(sku)))
        }
        return out
    }

    public var skus: [String] { products.keys.sorted() }

    public func valuation() -> Int {
        var total = 0
        for (sku, n) in borrow onHand { total += products[sku]!.unitPrice * n }
        return total
    }
}
