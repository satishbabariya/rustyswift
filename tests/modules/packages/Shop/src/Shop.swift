public enum ShopError: Error, Equatable { case outOfStock(String), unknown(String) }
public protocol Priced { var price: Double { get } }
public struct Item: Priced, Hashable, CustomStringConvertible {
    public let sku: String; public let price: Double
    public init(sku: String, price: Double) { self.sku = sku; self.price = price }
    public var description: String { "\(sku)@\(price)" }
}
public struct Cart<T: Priced & Hashable> {
    public private(set) var lines: [T: Int] = [:]
    public init() {}
    public mutating func add(_ t: T, qty: Int = 1) { lines[t, default: 0] += qty }
    public var total: Double { lines.reduce(0) { $0 + $1.key.price * Double($1.value) } }
}
public final class Warehouse {
    private var stock: [String: Int]
    public init(_ stock: [String: Int]) { self.stock = stock }
    public func take(_ sku: String, _ n: Int) throws -> Int {
        guard let have = stock[sku] else { throw ShopError.unknown(sku) }
        guard have >= n else { throw ShopError.outOfStock(sku) }
        stock[sku] = have - n; return have - n
    }
}
open class Discount { public init() {}; open func apply(_ x: Double) -> Double { x }; open var name: String { "none" } }
public extension Array where Element: Priced {
    var cheapest: Element? { self.min { $0.price < $1.price } }
    // `internal`: stays inside Shop
    internal var priciest: Element? { self.max { $0.price < $1.price } }
}
public func spread(_ xs: [Item]) -> Double { (xs.priciest?.price ?? 0.0) - (xs.cheapest?.price ?? 0.0) }
public func receipt<T: Priced>(_ xs: [T], discount: Discount) -> String {
    let sum = xs.reduce(0.0) { $0 + $1.price }
    return "\(discount.name): \(discount.apply(sum))"
}
