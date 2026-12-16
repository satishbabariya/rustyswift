// An LRU cache class: a dictionary of values plus an array tracking recency, eviction of the
// least recently used key, and hit/miss statistics.
final class LRUCache {
    let capacity: Int
    var values: [String: Int] = [:]
    var order: [String] = []
    var hits = 0
    var misses = 0
    init(capacity: Int) {
        self.capacity = capacity
    }
    func touch(_ key: String) {
        if let i = order.firstIndex(of: key) {
            order.remove(at: i)
        }
        order.append(key)
    }
    func get(_ key: String) -> Int? {
        guard let v = values[key] else {
            misses += 1
            return nil
        }
        hits += 1
        touch(key)
        return v
    }
    func put(_ key: String, _ value: Int) {
        if values[key] == nil && values.count == capacity {
            let old = order.removeFirst()
            values[old] = nil
            print("evict", old)
        }
        values[key] = value
        touch(key)
    }
}

let cache = LRUCache(capacity: 3)
cache.put("a", 1)
cache.put("b", 2)
cache.put("c", 3)
print(cache.get("a") ?? -1)
cache.put("d", 4)
print(cache.get("b") ?? -1, cache.get("c") ?? -1)
cache.put("e", 5)
cache.put("c", 30)
print(cache.order, cache.values.keys.sorted())
print(cache.hits, cache.misses, cache.get("c")!)
