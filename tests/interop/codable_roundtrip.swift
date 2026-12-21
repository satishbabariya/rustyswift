// `Codable` through serde (docs/design/decisions/codable.md): structs, enums with payloads and
// raw values, nested types, optionals, arrays, dictionaries, `CodingKeys` renames and skips, a
// generic constraint, and the round trip through serde_json.
import serde_json

enum Role: String, Codable {
    case admin
    case guest = "visitor"
}

enum Priority: Int, Codable {
    case low = 1
    case high = 5
}

enum Shape: Codable {
    case circle(radius: Double)
    case rect(width: Double, height: Double)
    case point
}

struct Team: Codable {
    struct Member: Codable {
        var name: String
        var role: Role
        var email: String?
    }
    var title: String
    var members: [Member]
    var scores: [String: Int]
    var tags: Set<String>
    var priority: Priority
    var shapes: [Shape]
}

struct User: Codable {
    var userName: String
    var id: Int
    var cache: [Int] = [7]
    let version = 2

    enum CodingKeys: String, CodingKey {
        case userName = "user_name"
        case id
        case version
    }
}

struct Box<T: Codable>: Codable {
    var value: T
}

struct Event {
    var name: String
    var at: Int
}
extension Event: Codable {}

// a derive the type writes itself is not repeated; serde's attributes still apply
@derive(serde.Serialize, PartialEq)
@serde(rename_all: "UPPERCASE")
struct Settings: Codable {
    var darkMode: Bool
    var fontSize: Int
}

func encode<T: Encodable>(_ value: T) throws -> String {
    try serde_json.to_string(value)
}

func decode<T: Decodable>(_ text: String) throws -> T {
    try serde_json.from_str(text)
}

func run() throws {
    let team = Team(title: "core",
                    members: [Team.Member(name: "ann", role: .admin, email: "ann@example.com"),
                              Team.Member(name: "bob", role: .guest, email: nil)],
                    scores: ["ann": 3],
                    tags: ["x"],
                    priority: .high,
                    shapes: [.circle(radius: 1.5), .rect(width: 2, height: 3), .point])
    let json = try serde_json.to_string(team)
    print(json)
    let back: Team = try serde_json.from_str(json)
    print(back.title, back.members.count, back.members[1].email == nil, back.members[1].role == .guest,
          back.scores["ann"]!, back.tags.contains("x"), back.priority == .high, back.shapes.count)

    let user = User(userName: "ann", id: 7)
    print(try serde_json.to_string(user))
    let u: User = try serde_json.from_str("{\"user_name\":\"bob\",\"id\":3,\"version\":9,\"cache\":[1]}")
    print(u.userName, u.id, u.cache, u.version)

    print(try encode(Box(value: [1, 2])))
    let b: Box<String> = try decode("{\"value\":\"hi\"}")
    print(b.value)
    let e: Event = try decode("{\"name\":\"launch\",\"at\":12}")
    print(e.name, e.at, try encode(e))

    let s: Settings = try decode("{\"DARKMODE\":true,\"FONTSIZE\":12}")
    print(try encode(s), s == Settings(darkMode: true, fontSize: 12))

    let pretty = try serde_json.to_string_pretty(Team.Member(name: "cy", role: .admin, email: nil))
    print(pretty)
}

do {
    try run()
} catch {
    print("unexpected:", error)
}

// decoding errors are serde_json's, thrown as `any Error`
for text in ["{\"user_name\":\"x\"}", "\"owner\"", "7"] {
    do {
        if text.hasPrefix("{") {
            let _: User = try serde_json.from_str(text)
        } else if text.hasPrefix("\"") {
            let _: Role = try serde_json.from_str(text)
        } else {
            let _: Priority = try serde_json.from_str(text)
        }
    } catch {
        print("error:", error)
    }
}
