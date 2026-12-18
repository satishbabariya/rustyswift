// An inventory / order system: protocols with associated types, generic repositories,
// class hierarchies, observers, error handling.
protocol Entity {
    associatedtype ID: Hashable
    var id: ID { get }
}

enum RepoError: Error, CustomStringConvertible {
    case notFound(String)
    case duplicate(String)
    var description: String {
        switch self {
        case .notFound(let k): return "not found: \(k)"
        case .duplicate(let k): return "duplicate: \(k)"
        }
    }
}

final class Repository<T: Entity> {
    private var items: [T.ID: T] = [:]
    private(set) var log: [String] = []
    func insert(_ item: T) throws {
        guard items[item.id] == nil else { throw RepoError.duplicate("\(item.id)") }
        items[item.id] = item
        log.append("insert \(item.id)")
    }
    func get(_ id: T.ID) throws -> T {
        guard let x = items[id] else { throw RepoError.notFound("\(id)") }
        return x
    }
    func update(_ id: T.ID, _ change: (inout T) -> Void) throws {
        guard var x = items[id] else { throw RepoError.notFound("\(id)") }
        change(&x)
        items[id] = x
        log.append("update \(id)")
    }
    var all: [T] { Array(items.values) }
    var count: Int { items.count }
}

struct Product: Entity, Equatable {
    let id: String
    var name: String
    var price: Double
    var stock: Int
}

struct Order: Entity {
    let id: Int
    var lines: [(sku: String, qty: Int)]
    var status: Status = .pending
    enum Status: String { case pending, paid, shipped }
}

class Observer {
    var events: [String] = []
    func notify(_ e: String) { events.append(e) }
}
class AuditObserver: Observer {
    override func notify(_ e: String) {
        super.notify("[audit] " + e)
    }
}

let products = Repository<Product>()
let orders = Repository<Order>()
let obs: Observer = AuditObserver()

do {
    try products.insert(Product(id: "A1", name: "Widget", price: 2.5, stock: 10))
    try products.insert(Product(id: "B2", name: "Gadget", price: 10, stock: 3))
    try products.insert(Product(id: "A1", name: "Dup", price: 0, stock: 0))
} catch let e as RepoError {
    print("error:", e)
}

func place(_ order: Order) throws -> Double {
    var total = 0.0
    for line in order.lines {
        let p = try products.get(line.sku)
        guard p.stock >= line.qty else { throw RepoError.notFound("stock for \(line.sku)") }
        try products.update(line.sku) { $0.stock -= line.qty }
        total += p.price * Double(line.qty)
    }
    try orders.insert(order)
    obs.notify("order \(order.id) total \(total)")
    return total
}

for o in [Order(id: 1, lines: [("A1", 4), ("B2", 1)]), Order(id: 2, lines: [("B2", 5)]), Order(id: 3, lines: [("Z9", 1)])] {
    do {
        let t = try place(o)
        print("order \(o.id): \(t)")
    } catch {
        print("order \(o.id) failed: \(error)")
    }
}
try? orders.update(1) { $0.status = .paid }
print(try! orders.get(1).status.rawValue, orders.count)
print(products.all.sorted { $0.id < $1.id }.map { "\($0.name)=\($0.stock)" })
print(obs.events, products.log)
let expensive = products.all.filter { $0.price > 5 }.map(\.name)
print(expensive)
class Box<T> { var v: T; init(_ v: T) { self.v = v }; func show() -> String { "\(v)" } }
print(Box(3).show())
protocol E { associatedtype ID: Hashable; var id: ID { get } }
struct P: E { let id: String }
struct S<T: E> { let x: T; func show() -> String { "\(x.id)" } }
print(S(x: P(id: "q")).show())
func f<T: E>(_ x: T) -> String { "\(x.id)" }
print(f(P(id: "r")))
