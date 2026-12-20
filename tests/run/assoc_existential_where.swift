// a protocol whose `where` clause fixes an inherited associated type (`where Item == Int`)
protocol Base { associatedtype Item; func get() -> Item; mutating func put(_ x: Item) }
protocol Fixed: Base where Item == Int { var n: Int { get } }
struct F: Fixed {
    var v = 1
    func get() -> Int { v }
    mutating func put(_ x: Int) { v = x }
    var n: Int { 10 }
}
func bump<T: Fixed>(_ x: T) -> Int { x.get() + x.n }
var f: any Fixed = F()
f.put(5)
print(f.get() + 1, f.n, bump(f))
let b: any Base = f
print(b.get())
// a constrained extension (`where Value: AdditiveArithmetic`) of a protocol with an `any`
protocol Tally<Key, Value> {
    associatedtype Key: Hashable & Comparable
    associatedtype Value
    func value(for key: Key) -> Value?
    var keys: [Key] { get }
}
extension Tally where Value: AdditiveArithmetic {
    func total() -> Value { keys.reduce(.zero) { $0 + (value(for: $1) ?? .zero) } }
}
struct Counts: Tally {
    var d: [String: Int]
    func value(for key: String) -> Int? { d[key] }
    var keys: [String] { d.keys.sorted() }
}
let t: any Tally<String, Int> = Counts(d: ["a": 2, "b": 3])
let u: any Tally = Counts(d: ["c": 1])
print(t.total(), t.keys, u.keys)
