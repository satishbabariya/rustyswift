protocol Entity: Identifiable where ID == Int { var name: String { get } }
protocol Repository {
    associatedtype Model: Entity
    var all: [Model] { get }
    mutating func save(_ m: Model)
    func find(_ id: Int) -> Model?
}
extension Repository {
    func find(_ id: Int) -> Model? { all.first { $0.id == id } }
    func names(where pred: (Model) -> Bool = { _ in true }) -> [String] { all.filter(pred).map(\.name) }
}
struct Customer: Entity { let id: Int; var name: String; var vip = false }
struct Product: Entity { let id: Int; let name: String; let price: Int }
struct MemoryRepo<M: Entity>: Repository {
    private var store: [Int: M] = [:]
    var all: [M] { store.values.sorted { $0.id < $1.id } }
    mutating func save(_ m: M) { store[m.id] = m }
}
func seed<R: Repository>(_ r: inout R, _ items: [R.Model]) { items.forEach { r.save($0) } }
func report<R: Repository>(_ r: R) -> String where R.Model == Product { "\(r.all.count) products, \(r.all.map(\.price).reduce(0, +)) total" }
var customers = MemoryRepo<Customer>()
seed(&customers, [Customer(id: 2, name: "bob"), Customer(id: 1, name: "ann", vip: true), Customer(id: 3, name: "cid")])
var c = customers.find(3)!; c.name = "cyd"; customers.save(c)
print(customers.names(), customers.names { $0.vip }, customers.find(9)?.name ?? "-")
var products = MemoryRepo<Product>()
seed(&products, (1...4).map { Product(id: $0, name: "p\($0)", price: $0 * 25) })
print(report(products), products.names { $0.price > 50 })
struct Pair<A, B> { let a: A; let b: B }
extension Pair: Equatable where A: Equatable, B: Equatable {}
extension Pair: CustomStringConvertible where A: CustomStringConvertible, B: CustomStringConvertible { var description: String { "<\(a)|\(b)>" } }
print(Pair(a: 1, b: "x") == Pair(a: 1, b: "x"), Pair(a: 2, b: 3.5))
func zipWith<S1: Sequence, S2: Sequence, R>(_ a: S1, _ b: S2, _ f: (S1.Element, S2.Element) -> R) -> [R] { zip(a, b).map(f) }
print(zipWith([1, 2, 3], ["a", "b", "c"]) { String(repeating: $1, count: $0) }, zipWith(1...3, stride(from: 10, to: 40, by: 10), +))
