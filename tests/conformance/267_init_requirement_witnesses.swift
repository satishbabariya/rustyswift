// Initializer requirements met by a struct's memberwise initializer, a generic failable throwing
// initializer in a larger `try` expression, `any P.Type` holding classes of a hierarchy, and
// `async` requirements called on `any P.Type`.

struct ParseError: Error {}

protocol Record {
    init(id: Int, name: String)
    init?(line: String) throws
    var id: Int { get }
    var name: String { get }
}

extension Record {
    var summary: String { "#\(id) \(name)" }
}

protocol Loadable {
    init(fetching id: Int) async
    static func load(_ id: Int) async -> Self
    func show() -> String
}

struct User: Record, Loadable {
    let id: Int
    var name: String
    static func load(_ id: Int) async -> User { User(id: id, name: "loaded") }
    func show() -> String { summary }
}

extension User {
    init(fetching id: Int) async { self.init(id: id, name: "fetched") }
    init?(line: String) throws {
        let parts = line.split(separator: ",")
        guard parts.count == 2 else { throw ParseError() }
        guard let n = Int(parts[0]) else { return nil }
        self.init(id: n, name: String(parts[1]))
    }
}

struct Note: Loadable {
    let text: String
    init(fetching id: Int) async { text = "note \(id)" }
    static func load(_ id: Int) async -> Note { await Note(fetching: id * 10) }
    func show() -> String { text }
}

class Item: Record {
    let id: Int
    let name: String
    required init(id: Int, name: String) { self.id = id; self.name = name }
    required init?(line: String) throws {
        guard !line.isEmpty else { throw ParseError() }
        guard let n = Int(line) else { return nil }
        id = n
        name = "item"
    }
    func kind() -> String { "item" }
}

final class Book: Item {
    override func kind() -> String { "book" }
}

func parse<T: Record>(_ t: T.Type, _ line: String) -> String {
    do {
        return try T(line: line).map { $0.summary } ?? "nil"
    } catch {
        return "error"
    }
}

print(parse(User.self, "7,ann"), parse(User.self, "x,bob"), parse(User.self, "oops"))
print(parse(Item.self, "3"), parse(Item.self, "z"), parse(Item.self, ""))

let made = User(id: 1, name: "cy")
print(made.summary)

let types: [any Record.Type] = [User.self, Item.self, Book.self]
for t in types {
    let r = t.init(id: 2, name: "two")
    let parsed = (try? t.init(line: "5")) ?? nil
    print(t, r.summary, parsed?.id ?? -1, (r as? Item)?.kind() ?? "struct")
}

let records: [any Record] = [made, Book(id: 4, name: "dune")]
for r in records {
    let t = type(of: r)
    print(t, t.init(id: r.id + 1, name: r.name).summary)
}

let loaders: [any Loadable.Type] = [User.self, Note.self]
for t in loaders {
    let a = await t.load(8)
    let b = await t.init(fetching: 9)
    print(t, a.show(), b.show())
}
