enum Priority: Int, Comparable, CaseIterable {
    case low = 1, medium, high
    static func < (a: Priority, b: Priority) -> Bool { a.rawValue < b.rawValue }
    var label: String {
        switch self {
        case .low: return "L"
        case .medium: return "M"
        case .high: return "H"
        }
    }
}
struct Task: Hashable, CustomStringConvertible {
    let id: Int
    var title: String
    var priority: Priority
    var tags: Set<String>
    var done = false
    var description: String { "#\(id) [\(priority.label)] \(title)\(done ? " ✓" : "")" }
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
final class TaskStore {
    private var tasks: [Int: Task] = [:]
    private var nextId = 1
    var onChange: ((Task) -> Void)?
    @discardableResult
    func add(_ title: String, priority: Priority = .medium, tags: Set<String> = []) throws -> Task {
        if tasks.values.contains(where: { $0.title == title }) { throw StoreError.duplicate(title) }
        let t = Task(id: nextId, title: title, priority: priority, tags: tags)
        tasks[nextId] = t
        nextId += 1
        onChange?(t)
        return t
    }
    func complete(_ id: Int) throws {
        guard var t = tasks[id] else { throw StoreError.notFound(id) }
        t.done = true
        tasks[id] = t
        onChange?(t)
    }
    func list(where pred: (Task) -> Bool = { _ in true }) -> [Task] {
        tasks.values.filter(pred).sorted { ($0.priority, $1.id) > ($1.priority, $0.id) }
    }
    var tagCounts: [String: Int] {
        var c: [String: Int] = [:]
        for t in tasks.values { for tag in t.tags { c[tag, default: 0] += 1 } }
        return c
    }
}
let store = TaskStore()
var events: [String] = []
store.onChange = { events.append("changed \($0.id)") }
do {
    try store.add("write docs", priority: .low, tags: ["docs"])
    try store.add("fix bug", priority: .high, tags: ["code", "urgent"])
    try store.add("review", tags: ["code"])
    try store.complete(2)
    try store.add("fix bug")
} catch let e as StoreError {
    print("error:", e)
} catch {
    print("other", error)
}
do { try store.complete(42) } catch { print("error:", error) }
for t in store.list() { print(t) }
print(store.list { !$0.done }.map(\.id))
print(store.tagCounts.sorted { $0.key < $1.key }.map { "\($0.key):\($0.value)" }.joined(separator: " "))
print(events)
print(Priority.allCases.map(\.label), Priority.high > .low)
let grouped = Dictionary(grouping: store.list(), by: \.priority)
for p in Priority.allCases.reversed() { print(p, grouped[p]?.count ?? 0) }
