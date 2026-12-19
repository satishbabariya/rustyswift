enum Priority: Int, Comparable, CaseIterable {
    case low = 1, medium, high
    static func < (a: Priority, b: Priority) -> Bool { a.rawValue < b.rawValue }
}
struct Task: Identifiable, Hashable {
    let id: Int
    var title: String
    var priority: Priority
    var tags: Set<String>
    var done = false
}
enum StoreError: Error, CustomStringConvertible {
    case notFound(Int)
    case duplicate(String)
    var description: String {
        switch self {
        case .notFound(let id): return "no task \(id)"
        case .duplicate(let t): return "duplicate \(t)"
        }
    }
}
protocol Repository {
    associatedtype Item: Identifiable
    func all() -> [Item]
    mutating func insert(_ item: Item) throws
}
struct TaskStore: Repository {
    private var items: [Int: Task] = [:]
    private var nextID = 1
    func all() -> [Task] { items.values.sorted { $0.id < $1.id } }
    mutating func insert(_ item: Task) throws {
        if items.values.contains(where: { $0.title == item.title }) { throw StoreError.duplicate(item.title) }
        items[item.id] = item
    }
    mutating func add(_ title: String, _ p: Priority, tags: String...) throws -> Task {
        let t = Task(id: nextID, title: title, priority: p, tags: Set(tags))
        try insert(t)
        nextID += 1
        return t
    }
    mutating func complete(_ id: Int) throws {
        guard var t = items[id] else { throw StoreError.notFound(id) }
        t.done = true
        items[id] = t
    }
    subscript(tag tag: String) -> [Task] { all().filter { $0.tags.contains(tag) } }
}
var store = TaskStore()
do {
    _ = try store.add("write docs", .medium, tags: "docs", "writing")
    _ = try store.add("fix bug", .high, tags: "code")
    _ = try store.add("review", .low, tags: "code", "team")
    _ = try store.add("fix bug", .low)
} catch let e as StoreError {
    print("error:", e)
}
do { try store.complete(9) } catch { print("error:", error) }
try? store.complete(2)
let byPriority = Dictionary(grouping: store.all(), by: \.priority)
for p in Priority.allCases.reversed() {
    let names = (byPriority[p] ?? []).map { $0.done ? "[x] \($0.title)" : "[ ] \($0.title)" }
    print(p, names.joined(separator: ", "))
}
print(store[tag: "code"].map(\.title))
let pending = store.all().lazy.filter { !$0.done }.map { $0.title.uppercased() }
print(Array(pending))
let maxP = store.all().max { $0.priority < $1.priority }
print(maxP?.title ?? "-")
let summary = store.all().reduce(into: [String: Int]()) { acc, t in
    for tag in t.tags { acc[tag, default: 0] += 1 }
}
print(summary.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }.joined(separator: " "))

struct Member: Identifiable { let id: String; var name: String }
final class Doc: Identifiable { let id: Int; init(id: Int) { self.id = id } }
func indexed<T: Identifiable>(_ xs: [T]) -> [T.ID: T] {
    var d: [T.ID: T] = [:]
    for x in xs { d[x.id] = x }
    return d
}
let us = [Member(id: "a", name: "Ann"), Member(id: "b", name: "Bob")]
let byID = indexed(us)
print(byID["b"]?.name ?? "-")
print(indexed([Doc(id: 4), Doc(id: 2)]).keys.sorted())

protocol Keyed { associatedtype K: Hashable; var key: K { get } }
final class Page: Keyed { let key: Int; init(key: Int) { self.key = key } }
func byKey<T: Keyed>(_ xs: [T]) -> [T.K: T] {
    var d: [T.K: T] = [:]
    for x in xs { d[x.key] = x }
    return d
}
print(byKey([Page(key: 4), Page(key: 2)]).keys.sorted())
