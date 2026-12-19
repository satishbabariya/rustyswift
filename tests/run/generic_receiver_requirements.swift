// Protocol requirements called on a generic `R: P` or `some P` value: their results
// (`r.all().count`), `where R.Model == User` in type inference, and a mutating requirement on a
// class's or struct's generic property, which changes the property itself
protocol Repository {
    associatedtype Model: Identifiable
    func all() -> [Model]
    mutating func save(_ m: Model)
}
struct User: Identifiable, Equatable { let id: Int; var name: String }
struct MemoryRepo<M: Identifiable>: Repository where M.ID == Int {
    private var store: [Int: M] = [:]
    func all() -> [M] { store.keys.sorted().compactMap { store[$0] } }
    mutating func save(_ m: M) { store[m.id] = m }
}
final class Counter { var count = 0 }

final class Service<R: Repository> where R.Model == User {
    private var repo: R
    init(repo: R) { self.repo = repo }
    func register(_ name: String) -> User {
        let u = User(id: repo.all().count + 1, name: name)
        repo.save(u)
        return u
    }
    var names: [String] { repo.all().map(\.name) }
}
struct Holder<R: Repository> where R.Model == User {
    var repo: R
    mutating func add(_ n: String) { repo.save(User(id: repo.all().count + 10, name: n)) }
}
func fill<R: Repository>(_ r: R, _ m: R.Model) -> Int where R.Model == User {
    var local = r
    local.save(m)
    return local.all().count + r.all().count
}
func size(_ r: some Repository) -> Int { r.all().count }

let svc = Service(repo: MemoryRepo<User>())
_ = svc.register("ann")
let bob = svc.register("bob")
print(svc.names, bob.id)
var h = Holder(repo: MemoryRepo<User>())
h.add("x"); h.add("y")
print(h.repo.all().map(\.name), h.repo.all().map(\.id))
print(fill(MemoryRepo<User>(), User(id: 1, name: "z")), size(h.repo))
print(Counter().count)
