protocol Observable: AnyObject {
    associatedtype Value
    var value: Value { get set }
}
extension Observable {
    func set(_ v: Value) { value = v }
    func check(_ f: (Value) -> Bool) -> Bool { f(value) }
}
final class DBox: Observable { var value: Double; init(_ v: Double) { value = v } }
final class Box<T>: Observable { var value: T; init(_ v: T) { value = v } }
let a = DBox(1.5); a.set(2); print(a.value, a.check { $0 > 1 })
let b = Box(1.5); b.set(2); print(b.value, b.check { $0 > 1 })
protocol Watchable: AnyObject {
    associatedtype Value
    var value: Value { get set }
    var observers: [(Value) -> Void] { get set }
}
extension Watchable {
    func observe(_ f: @escaping (Value) -> Void) { observers.append(f) }
    func set(_ v: Value) { value = v; observers.forEach { $0(v) } }
}
final class WBox<T>: Watchable {
    var value: T
    var observers: [(T) -> Void] = []
    init(_ v: T) { value = v }
}
let temp = WBox(20.5)
var readings: [String] = []
temp.observe { readings.append("t=\($0)") }
temp.observe { if $0 > 30 { readings.append("hot!") } }
temp.set(25); temp.set(31)
print(readings, temp.value)
final class Debouncer {
    private var pending: [() -> Void] = []
    func schedule(_ f: @escaping () -> Void) { pending.append(f) }
    func flush() -> Int { let n = pending.count; pending.forEach { $0() }; pending.removeAll(); return n }
}
let d = Debouncer()
var hits = 0
for i in 1...3 { d.schedule { hits += i } }
print(d.flush(), hits, d.flush())
func makeCounter() -> (inc: () -> Int, reset: () -> Void) {
    var n = 0
    return ({ n += 1; return n }, { n = 0 })
}
let c = makeCounter()
_ = c.inc(); _ = c.inc()
print(c.inc()); c.reset(); print(c.inc())
protocol Cache {
    associatedtype Key: Hashable
    associatedtype Value
    var storage: [Key: Value] { get set }
    var capacity: Int { get }
}
extension Cache {
    mutating func put(_ k: Key, _ v: Value) {
        if storage.count >= capacity, storage[k] == nil, let victim = storage.keys.first { storage[victim] = nil }
        storage[k] = v
    }
    func get(_ k: Key) -> Value? { storage[k] }
    func all(where p: (Value) -> Bool) -> [Key] { storage.filter { p($0.value) }.map(\.key) }
}
struct ScoreCache: Cache { var storage: [String: Double] = [:]; let capacity = 2 }
var sc = ScoreCache()
sc.put("a", 1.5); sc.put("b", 3)
print(sc.get("b") ?? 0, sc.all { $0 > 2 }, sc.storage.count)
sc.put("c", 9)
print(sc.storage.count, sc.get("c")!)
