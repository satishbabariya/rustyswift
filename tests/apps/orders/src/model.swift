// MARK: - Money

struct Money: Comparable, Hashable, CustomStringConvertible {
    var cents: Int

    init(cents: Int) { self.cents = cents }
    init(dollars: Int, cents: Int = 0) { self.cents = dollars * 100 + cents }

    static let zero = Money(cents: 0)

    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static func - (a: Money, b: Money) -> Money { Money(cents: a.cents - b.cents) }
    static func * (a: Money, n: Int) -> Money { Money(cents: a.cents * n) }
    static func += (a: inout Money, b: Money) { a.cents += b.cents }
    static func < (a: Money, b: Money) -> Bool { a.cents < b.cents }

    func percent(_ p: Int) -> Money { Money(cents: (cents * p + 50) / 100) }

    var description: String {
        let sign = cents < 0 ? "-" : ""
        let c = abs(cents)
        let frac = c % 100
        return "\(sign)$\(c / 100).\(frac < 10 ? "0" : "")\(frac)"
    }
}

// MARK: - Catalog

enum Category: String, CaseIterable, Comparable {
    case hardware, software, service

    static func < (a: Category, b: Category) -> Bool { a.rawValue < b.rawValue }
}

struct Product: Hashable, Identifiable {
    let id: String
    let name: String
    let category: Category
    let price: Money
    var taxable: Bool = true
}

protocol Repository {
    associatedtype Item: Identifiable
    func find(_ id: Item.ID) -> Item?
    var all: [Item] { get }
}

struct Catalog: Repository {
    private var items: [String: Product] = [:]

    init(_ products: [Product]) {
        for p in products { items[p.id] = p }
    }

    func find(_ id: String) -> Product? { items[id] }

    var all: [Product] { items.values.sorted { $0.id < $1.id } }
}

extension Repository {
    func findAll(_ ids: [Item.ID]) -> [Item] {
        ids.compactMap { find($0) }
    }
    var count: Int { all.count }
}

// MARK: - Stock

enum FulfilmentError: Error, Equatable, CustomStringConvertible {
    case unknownProduct(String)
    case outOfStock(id: String, wanted: Int, have: Int)
    case emptyOrder
    case creditLimit(Money)

    var description: String {
        switch self {
        case .unknownProduct(let id): return "unknown product \(id)"
        case let .outOfStock(id, wanted, have): return "out of stock: \(id) (wanted \(wanted), have \(have))"
        case .emptyOrder: return "order has no lines"
        case .creditLimit(let m): return "over credit limit by \(m)"
        }
    }
}

struct Warehouse {
    private(set) var stock: [String: Int] = [:]
    var lowWater = 3
    var log: [String] = []

    mutating func receive(_ id: String, _ qty: Int) {
        stock[id, default: 0] += qty
        log.append("+\(qty) \(id)")
    }

    mutating func take(_ id: String, _ qty: Int) throws(FulfilmentError) {
        let have = stock[id] ?? 0
        guard have >= qty else { throw .outOfStock(id: id, wanted: qty, have: have) }
        stock[id] = have - qty
        log.append("-\(qty) \(id)")
    }

    var lowItems: [String] {
        stock.filter { $0.value <= lowWater }.map { $0.key }.sorted()
    }
}

// MARK: - Orders

struct Line {
    let product: Product
    let quantity: Int
    var total: Money { product.price * quantity }
}

enum OrderState: Equatable {
    case pending
    case fulfilled(invoice: Int)
    case rejected(reason: String)
}

struct Customer: Hashable {
    let name: String
    let tier: Tier
    let creditLimit: Money

    enum Tier: Int, Comparable {
        case bronze = 0, silver, gold
        static func < (a: Tier, b: Tier) -> Bool { a.rawValue < b.rawValue }
        var discount: Int {
            switch self {
            case .bronze: return 0
            case .silver: return 5
            case .gold: return 10
            }
        }
    }
}

struct Order {
    let number: Int
    let customer: Customer
    var lines: [Line]
    var state: OrderState = .pending {
        didSet { history.append("\(oldValue) -> \(state)") }
    }
    var history: [String] = []

    var subtotal: Money { lines.reduce(.zero) { $0 + $1.total } }
    var discount: Money { subtotal.percent(customer.tier.discount) }
    var tax: Money {
        let taxable = lines.filter { $0.product.taxable }.reduce(Money.zero) { $0 + $1.total }
        return (taxable - taxable.percent(customer.tier.discount)).percent(8)
    }
    var total: Money { subtotal - discount + tax }
}
