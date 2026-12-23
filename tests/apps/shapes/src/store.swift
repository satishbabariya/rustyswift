/// A key-value store with primary associated types, so callers can write `any Store<String, Int>`.
protocol Store<Key, Value> {
    associatedtype Key: Hashable & Comparable
    associatedtype Value
    func value(for key: Key) -> Value?
    mutating func set(_ value: Value, for key: Key)
    var keys: [Key] { get }
}

extension Store {
    /// The stored pairs, in key order.
    func entries() -> [(Key, Value)] {
        keys.sorted().compactMap { k in value(for: k).map { (k, $0) } }
    }
    func value(for key: Key, default d: Value) -> Value { value(for: key) ?? d }
}

extension Store where Value: AdditiveArithmetic {
    mutating func add(_ amount: Value, to key: Key) {
        set(value(for: key, default: .zero) + amount, for: key)
    }
    func total() -> Value { keys.reduce(.zero) { $0 + (value(for: $1) ?? .zero) } }
}

struct MemoryStore<Key: Hashable & Comparable, Value>: Store {
    private var storage: [Key: Value] = [:]
    func value(for key: Key) -> Value? { storage[key] }
    mutating func set(_ value: Value, for key: Key) { storage[key] = value }
    var keys: [Key] { Array(storage.keys) }
}

/// A store that remembers only the last `limit` keys written.
struct RecentStore<Value>: Store {
    let limit: Int
    private var order: [String] = []
    private var storage: [String: Value] = [:]
    init(limit: Int) { self.limit = limit }
    func value(for key: String) -> Value? { storage[key] }
    mutating func set(_ value: Value, for key: String) {
        order.removeAll { $0 == key }
        order.append(key)
        storage[key] = value
        if order.count > limit {
            storage[order.removeFirst()] = nil
        }
    }
    var keys: [String] { order }
}

func makeTally() -> some Store<String, Int> {
    var s = MemoryStore<String, Int>()
    for w in ["a", "b", "a", "c", "a", "b"] { s.add(1, to: w) }
    return s
}

func report(_ store: any Store<String, Int>) -> String {
    store.entries().map { "\($0.0)=\($0.1)" }.joined(separator: " ")
}
