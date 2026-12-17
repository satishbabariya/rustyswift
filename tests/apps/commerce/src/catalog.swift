/// Anything with a price in cents.
public protocol Priced {
    var name: String { get }
    var unitPrice: Int { get }
}

extension Priced {
    public func price(quantity: Int) -> Int { unitPrice * quantity }
}

public enum Category: String, CaseIterable {
    case produce, dairy, bakery, household
}

/// Something the shop keeps in stock. rustyswift has no subclassing, so the two kinds of product
/// share behaviour through this protocol and its extension.
public protocol Stockable: Priced {
    var sku: String { get }
    var category: Category { get }
    func sellable(on day: Int) -> Bool
    func priceOn(day: Int) -> Int
    func label() -> String
}

extension Stockable {
    public func sellable(on day: Int) -> Bool { true }
    public func priceOn(day: Int) -> Int { unitPrice }
    public func label() -> String { "\(sku) \(name)" }
}

public final class Product: Stockable {
    public let sku: String
    public let name: String
    public let category: Category
    public let unitPrice: Int

    public init(sku: String, name: String, category: Category, unitPrice: Int) {
        self.sku = sku
        self.name = name
        self.category = category
        self.unitPrice = unitPrice
    }
}

/// A product with a sell-by day; it is half price on its last day.
public final class Perishable: Stockable {
    public let sku: String
    public let name: String
    public let category: Category
    public let unitPrice: Int
    public let sellBy: Int

    public init(sku: String, name: String, category: Category, unitPrice: Int, sellBy: Int) {
        self.sku = sku
        self.name = name
        self.category = category
        self.unitPrice = unitPrice
        self.sellBy = sellBy
    }

    public func sellable(on day: Int) -> Bool { day <= sellBy }

    public func label() -> String { "\(sku) \(name) (sell by day \(sellBy))" }

    public func priceOn(day: Int) -> Int { day == sellBy ? unitPrice / 2 : unitPrice }
}

public func cents(_ c: Int) -> String {
    let sign = c < 0 ? "-" : ""
    let a = abs(c)
    return sign + "$\(a / 100)." + (a % 100 < 10 ? "0" : "") + "\(a % 100)"
}
