// associated types bounded by Hashable, Comparable, Equatable (`any Hashable`), also in a protocol's `where` clause
protocol Keyed {
    associatedtype Key: Hashable
    associatedtype Rank: Comparable
    associatedtype Tag: Equatable & CustomStringConvertible
    var key: Key { get }
    func rank() -> Rank
    var tags: [Tag] { get }
}
struct K: Keyed {
    var key: String { "k1" }
    func rank() -> Int { 3 }
    var tags: [Int] { [1, 2] }
}
struct P: Keyed {
    var key: Int { 7 }
    func rank() -> Double { 1.5 }
    var tags: [String] { ["x"] }
}
func show<T: Keyed>(_ t: T) -> String { "\(t.key) \(t.rank())" }
let ks: [any Keyed] = [K(), P()]
for k in ks {
    print(k.key, k.rank(), k.tags, show(k))
}
let k0 = ks[0].key
print(k0 as? String ?? "?", k0 is Int)
let r: any Comparable = ks[1].rank()
print(r)
protocol Store<Key> where Key: Hashable {
    associatedtype Key
    associatedtype Value
    func get(_ k: Key) -> Value?
    var keys: [Key] { get }
}
struct M: Store {
    var d: [String: Int]
    func get(_ k: String) -> Int? { d[k] }
    var keys: [String] { d.keys.sorted() }
}
func first<S: Store>(_ s: S) -> String { "\(s.get(s.keys[0]) as Any)" }
let s: any Store = M(d: ["a": 1, "b": 2])
print(s.keys, first(s))
let t: any Store<String> = M(d: ["z": 9])
print(t.get("z") ?? "none", t.keys)
