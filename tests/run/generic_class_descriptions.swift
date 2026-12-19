final class LRUCache<Key: Hashable, Value> {
    private final class Node {
        let key: Key
        var value: Value
        var next: Node?
        weak var prev: Node?
        init(key: Key, value: Value) { self.key = key; self.value = value }
    }
    private var map: [Key: Node] = [:]
    private var head: Node?
    private var tail: Node?
    let capacity: Int
    private(set) var hits = 0, misses = 0
    init(capacity: Int) { precondition(capacity > 0); self.capacity = capacity }
    var count: Int { map.count }
    subscript(key: Key) -> Value? {
        get {
            guard let n = map[key] else { misses += 1; return nil }
            hits += 1
            moveToFront(n)
            return n.value
        }
        set {
            if let v = newValue { put(key, v) } else { remove(key) }
        }
    }
    func put(_ key: Key, _ value: Value) {
        if let n = map[key] { n.value = value; moveToFront(n); return }
        let n = Node(key: key, value: value)
        map[key] = n
        insertFront(n)
        if map.count > capacity, let t = tail { unlink(t); map[t.key] = nil }
    }
    func remove(_ key: Key) { if let n = map.removeValue(forKey: key) { unlink(n) } }
    private func insertFront(_ n: Node) {
        n.next = head; n.prev = nil
        head?.prev = n
        head = n
        if tail == nil { tail = n }
    }
    private func unlink(_ n: Node) {
        if let p = n.prev { p.next = n.next } else { head = n.next }
        if let nx = n.next { nx.prev = n.prev } else { tail = n.prev }
        n.next = nil; n.prev = nil
    }
    private func moveToFront(_ n: Node) { unlink(n); insertFront(n) }
    var keys: [Key] {
        var out: [Key] = []
        var cur = head
        while let c = cur { out.append(c.key); cur = c.next }
        return out
    }
}
extension LRUCache: CustomStringConvertible where Value: CustomStringConvertible {
    var description: String { keys.map { "\($0)" }.joined(separator: "->") }
}
let c = LRUCache<String, Int>(capacity: 3)
c["a"] = 1; c["b"] = 2; c["c"] = 3
_ = c["a"]
c["d"] = 4
print(c.keys, c.count)
print(c["b"] as Any, c["a"] ?? -1)
c["c"] = nil
print(c, c.hits, c.misses)
let results: [Result<Int, Error>] = [.success(1), .failure(NSErrorLike()), .success(3)]
struct NSErrorLike: Error {}
let sum = results.compactMap { try? $0.get() }.reduce(0, +)
print(sum)
struct Opaque {}
let o = LRUCache<Int, Opaque>(capacity: 2)
o.put(1, Opaque())
print(o)
print("\(c)!")
