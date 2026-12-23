// Sendable classes: a final class whose stored properties are all `let`s of Sendable types
// conforms to `Sendable`, so it satisfies a `T: Sendable` constraint and can be shared with a
// task. Value types are Sendable when everything they store is.
protocol Priced: Sendable {
    var price: Int { get }
}

final class Product: Priced, Equatable, CustomStringConvertible {
    let name: String
    let price: Int
    let tags: [String]
    init(name: String, price: Int, tags: [String] = []) {
        self.name = name
        self.price = price
        self.tags = tags
    }
    func discounted(by percent: Int) -> Product {
        Product(name: name, price: price * (100 - percent) / 100, tags: tags + ["sale"])
    }
    func same() -> Product { self }
    var description: String { "\(name) $\(price)" }
    static func == (a: Product, b: Product) -> Bool { a.name == b.name && a.price == b.price }
}

final class Catalog<Item: Priced>: Sendable {
    let items: [Item]
    init(_ items: [Item]) { self.items = items }
    var total: Int { items.reduce(0) { $0 + $1.price } }
    func adding(_ item: Item) -> Catalog<Item> { Catalog(items + [item]) }
}

final class Version {
    let major: Int
    let minor: Int
    init(major: Int, minor: Int) { self.major = major; self.minor = minor }
}
extension Version: Sendable {}

struct Order: Sendable {
    let id: Int
    let product: Product
}
struct Line { var count: Int; var product: Product }

func share<T: Sendable>(_ value: T) -> T { value }
func cheapest<P: Priced>(_ xs: [P]) -> Int { xs.map { $0.price }.min() ?? 0 }

let pen = Product(name: "pen", price: 200, tags: ["office"])
let sale = pen.discounted(by: 25)
print(pen, sale, sale.tags)
print(pen.same() === pen, share(pen) === pen, pen == Product(name: "pen", price: 200))
let catalog = Catalog([pen, sale])
let bigger = catalog.adding(Product(name: "ink", price: 50))
print(catalog.total, bigger.total, bigger.items.count, cheapest(bigger.items))
let v = share(Version(major: 6, minor: 1))
print("\(v.major).\(v.minor)")
let order = share(Order(id: 1, product: sale))
let line = share(Line(count: 3, product: pen))
print(order.id, order.product, line.count * line.product.price)
let prices: [any Priced] = [pen, sale]
print(prices.map { $0.price })

func priceInTask(_ p: Product) async -> Int {
    let task = Task { p.price * 2 }
    return await task.value
}
print(await priceInTask(pen))
