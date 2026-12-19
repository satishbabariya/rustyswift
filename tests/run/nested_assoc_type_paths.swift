// associated types of associated types: `C.Element.ID`, `Item.ID` in a protocol
protocol Repository {
    associatedtype Item: Identifiable
    var items: [Item.ID: Item] { get set }
}
extension Repository {
    mutating func save(_ item: Item) { items[item.id] = item }
    func find(_ id: Item.ID) -> Item? { items[id] }
    var count: Int { items.count }
}
struct User: Identifiable {
    let id: Int
    var name: String
}
struct UserRepo: Repository {
    var items: [Int: User] = [:]
}
var repo = UserRepo()
repo.save(User(id: 1, name: "Ann"))
repo.save(User(id: 2, name: "Bob"))
repo.save(User(id: 1, name: "Ann B."))
print(repo.count, repo.find(1)?.name ?? "?", repo.find(3) == nil)
func ids<C: Collection>(_ c: C) -> [C.Element.ID] where C.Element: Identifiable {
    c.map { $0.id }
}
func key<T: Identifiable>(_ x: T) -> T.ID { x.id }
print(ids([User(id: 7, name: "a"), User(id: 9, name: "b")]), key(User(id: 4, name: "c")))
