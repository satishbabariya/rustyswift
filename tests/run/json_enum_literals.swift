// JSON-like value enum with literal protocols, subscripts, recursive printing
enum JSON: Equatable, CustomStringConvertible, ExpressibleByIntegerLiteral, ExpressibleByStringLiteral, ExpressibleByArrayLiteral, ExpressibleByDictionaryLiteral, ExpressibleByBooleanLiteral, ExpressibleByNilLiteral {
    case null, bool(Bool), num(Int), str(String), arr([JSON]), obj([String: JSON])
    init(integerLiteral v: Int) { self = .num(v) }
    init(stringLiteral v: String) { self = .str(v) }
    init(arrayLiteral xs: JSON...) { self = .arr(xs) }
    init(dictionaryLiteral kvs: (String, JSON)...) { self = .obj(Dictionary(uniqueKeysWithValues: kvs)) }
    init(booleanLiteral b: Bool) { self = .bool(b) }
    init(nilLiteral: ()) { self = .null }
    subscript(key: String) -> JSON? { if case .obj(let d) = self { return d[key] }; return nil }
    subscript(i: Int) -> JSON? { if case .arr(let a) = self, a.indices.contains(i) { return a[i] }; return nil }
    var description: String {
        switch self {
        case .null: return "null"
        case .bool(let b): return b ? "true" : "false"
        case .num(let n): return String(n)
        case .str(let s): return "\"\(s)\""
        case .arr(let a): return "[" + a.map(\.description).joined(separator: ",") + "]"
        case .obj(let d): return "{" + d.keys.sorted().map { "\"\($0)\":\(d[$0]!)" }.joined(separator: ",") + "}"
        }
    }
    var depth: Int {
        switch self {
        case .arr(let a): return 1 + (a.map(\.depth).max() ?? 0)
        case .obj(let d): return 1 + (d.values.map(\.depth).max() ?? 0)
        default: return 0
        }
    }
}
let doc: JSON = ["name": "rusty", "tags": ["swift", "rust"], "stars": 42, "meta": ["ok": true, "none": nil, "nested": [[1, 2], [3]]]]
print(doc)
print(doc["tags"]?[1] ?? .null, doc["meta"]?["nested"]?[0]?[1] ?? .null, doc["missing"] == nil, doc.depth)
print(doc["stars"] == 42, JSON.arr([1, "a"]) == [1, "a"])
