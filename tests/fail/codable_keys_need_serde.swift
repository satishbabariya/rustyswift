// error: `CodingKeys` needs serde: add serde to the package's dependencies
// Without serde, `Codable` is only a marker (docs/design/decisions/codable.md).
struct User: Codable {
    var userName: String
    enum CodingKeys: String, CodingKey {
        case userName = "user_name"
    }
}
print(User(userName: "ann").userName)
