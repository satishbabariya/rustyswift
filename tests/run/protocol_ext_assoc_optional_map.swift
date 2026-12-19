protocol Lookup {
    associatedtype Key: Hashable
    associatedtype Value
    subscript(key: Key) -> Value? { get }
    var keys: [Key] { get }
}
struct Table: Lookup {
    var d: [String: Int] = ["a": 1]
    subscript(key: String) -> Int? { d[key] }
    var keys: [String] { Array(d.keys) }
}
extension Lookup {
    func dump() -> String {
        var s = ""
        for k in keys { if let v = self[k] { s += "\(k)=\(v)" } }
        return s
    }
    func dump2() -> String { keys.map { "\($0)=\(self[$0].map { "\($0)" } ?? "nil")" }.joined() }
}
print(Table().dump(), Table().dump2())
