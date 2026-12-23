// A protocol extension's default member reading a static requirement through `Self`, on a
// protocol also used as an existential.
protocol Entity {
    static var kind: String { get }
    var name: String { get }
}

extension Entity {
    var label: String { "\(Self.kind) \(name)" }
    func tagged(_ t: String) -> String { "[\(t)] " + label }
}

struct User: Entity { static var kind: String { "User" }; var name: String }
struct Group: Entity { static let kind = "Group"; var name: String }

let all: [any Entity] = [User(name: "a"), Group(name: "admins")]
for e in all { print(e.label) }
print(User(name: "b").tagged("x"))
