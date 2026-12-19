// An LRU cache: a generic class with a nested node class, a subscript setter that uses its
// index after passing it on (the index is copied, as Swift copies it)
final class LRU<K: Hashable, V> {
    private final class Node { let key: K; var val: V; var prev: Node?; var next: Node?
        init(_ k: K, _ v: V) { key = k; val = v } }
    private var map: [K: Node] = [:]
    private var head: Node?, tail: Node?
    let cap: Int
    init(capacity: Int) { cap = capacity }
    private func unlink(_ n: Node) {
        n.prev?.next = n.next; n.next?.prev = n.prev
        if head === n { head = n.next }; if tail === n { tail = n.prev }
        n.prev = nil; n.next = nil
    }
    private func pushFront(_ n: Node) { n.next = head; head?.prev = n; head = n; if tail == nil { tail = n } }
    subscript(k: K) -> V? {
        get { guard let n = map[k] else { return nil }; unlink(n); pushFront(n); return n.val }
        set {
            if let n = map[k] { unlink(n); map[k] = nil }
            guard let v = newValue else { return }
            let n = Node(k, v); pushFront(n); map[k] = n
            if map.count > cap, let t = tail { unlink(t); map[t.key] = nil }
        }
    }
    var keys: [K] { var out: [K] = []; var c = head; while let n = c { out.append(n.key); c = n.next }; return out }
}
let c = LRU<String, Int>(capacity: 2)
c["a"] = 1; c["b"] = 2; _ = c["a"]; c["c"] = 3
print(c.keys, c["b"] as Any, c["a"] ?? -1)
c["a"] = nil; print(c.keys)
