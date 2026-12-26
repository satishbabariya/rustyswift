// LRU cache with doubly linked list (classes, weak/unowned), generic
final class Node<K, V> { let key: K; var value: V; var prev: Node?; weak var next: Node?
    init(_ k: K, _ v: V) { key = k; value = v } }
final class LRU<K: Hashable, V> {
    private var map: [K: Node<K, V>] = [:]
    private var head: Node<K, V>?, tail: Node<K, V>?
    let cap: Int
    init(cap: Int) { self.cap = cap }
    private func unlink(_ n: Node<K, V>) {
        n.prev?.next = n.next; n.next?.prev = n.prev
        if head === n { head = n.next }; if tail === n { tail = n.prev }
        n.prev = nil; n.next = nil
    }
    private func pushFront(_ n: Node<K, V>) { n.next = head; head?.prev = n; head = n; if tail == nil { tail = n } }
    subscript(k: K) -> V? {
        get { guard let n = map[k] else { return nil }; unlink(n); pushFront(n); return n.value }
        set {
            if let n = map[k] { unlink(n); if let v = newValue { n.value = v; pushFront(n) } else { map[k] = nil }; return }
            guard let v = newValue else { return }
            let n = Node(k, v); map[k] = n; pushFront(n)
            if map.count > cap, let t = tail { unlink(t); map[t.key] = nil }
        }
    }
    var keys: [K] { var out: [K] = []; var c = head; while let n = c { out.append(n.key); c = n.next }; return out }
}
let c = LRU<String, Int>(cap: 3)
c["a"] = 1; c["b"] = 2; c["c"] = 3
print(c.keys, c["a"] ?? -1, c.keys)
c["d"] = 4; print(c.keys, c["b"] as Any)
c["c"] = nil; c["a"] = 10; print(c.keys, c["a"]!)
