// error: `Encodable` as a generic constraint needs serde
// Without serde, `Codable` is only a marker (docs/design/decisions/codable.md).
struct Point: Codable {
    var x: Int
}
func save<T: Encodable>(_ value: T) -> Int { 1 }
print(save(Point(x: 1)))
