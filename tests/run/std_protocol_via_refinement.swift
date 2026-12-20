// Conformances to standard protocols through a protocol that refines them (`struct K: Keyed`
// with `protocol Keyed: Hashable, Comparable`): synthesized as if the type named them
protocol Named: CustomStringConvertible {
    var name: String { get }
}
extension Named {
    var description: String { "<" + name + ">" }
}
struct Dog: Named { let name: String }
protocol Keyed: Hashable, Comparable {
    var key: Int { get }
}
struct K: Keyed {
    let key: Int
    static func < (a: K, b: K) -> Bool { a.key < b.key }
}
protocol Ident: Identifiable where ID == Int {}
struct Row: Ident { let id: Int }
protocol Seq: Sequence {}
struct Three: Seq, IteratorProtocol {
    var n = 0
    mutating func next() -> Int? { n += 1; return n <= 3 ? n : nil }
}
func show<T: CustomStringConvertible>(_ t: T) -> String { t.description }
print(Dog(name: "rex"), show(Dog(name: "a")))
let s: Set<K> = [K(key: 2), K(key: 1), K(key: 2)]
print(s.count, [K(key: 3), K(key: 1)].sorted().map { $0.key }, K(key: 1) == K(key: 1))
print(Row(id: 4).id, Array(Three()))
func ids<T: Identifiable>(_ xs: [T]) -> [T.ID] { xs.map { $0.id } }
print(ids([Row(id: 1), Row(id: 2)]))
