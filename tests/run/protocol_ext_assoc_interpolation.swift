protocol Store {
    associatedtype Key: Hashable
    associatedtype Value
    subscript(key: Key) -> Value? { get set }
    var keys: [Key] { get }
}
struct MemStore<K: Hashable, V>: Store {
    private var data: [K: V] = [:]
    private var order: [K] = []
    init() {}
    subscript(key: K) -> V? {
        get { data[key] }
        set {
            if data[key] == nil { order.append(key) }
            data[key] = newValue
            if newValue == nil { order.removeAll { $0 == key } }
        }
    }
    var keys: [K] { order }
}
var st = MemStore<String, Int>()
st["a"] = 1
print(st.keys, st["a"] ?? 0)
extension Store {
    func dump() -> String {
        keys.map { "\($0)=\(self[$0].map { "\($0)" } ?? "nil")" }.joined(separator: ",")
    }
}
print(st.dump())
protocol Bag { associatedtype Item; var items: [Item] { get } }
extension Bag { func show() -> String { items.map { "<\($0)>" }.joined() } }
struct B: Bag { var items = [1, 2] }
print(B().show())
