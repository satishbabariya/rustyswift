/// A node of the cache's recency list: the strong link goes forward, the back-pointer is weak,
/// so the list has no reference cycles.
final class ListNode<Key: Hashable, Value> {
    let key: Key
    var value: Value
    var next: ListNode<Key, Value>?
    weak var prev: ListNode<Key, Value>?

    init(key: Key, value: Value) {
        self.key = key
        self.value = value
    }
}

final class LRUCache<Key: Hashable, Value>: CustomStringConvertible {
    typealias Node = ListNode<Key, Value>

    let capacity: Int
    private var map: [Key: Node] = [:]
    private var head: Node?
    private var tail: Node?
    private(set) var hits = 0
    private(set) var misses = 0
    var onEvict: ((Key, Value) -> Void)?

    init(capacity: Int) {
        precondition(capacity > 0, "capacity must be positive")
        self.capacity = capacity
    }

    var count: Int { map.count }

    subscript(key: Key) -> Value? {
        get { value(for: key) }
        set {
            if let v = newValue {
                put(key, v)
            } else {
                remove(key)
            }
        }
    }

    func value(for key: Key) -> Value? {
        guard let node = map[key] else {
            misses += 1
            return nil
        }
        hits += 1
        moveToFront(node)
        return node.value
    }

    func put(_ key: Key, _ value: Value) {
        if let node = map[key] {
            node.value = value
            moveToFront(node)
            return
        }
        let node = Node(key: key, value: value)
        map[key] = node
        pushFront(node)
        if map.count > capacity, let last = tail {
            unlink(last)
            map[last.key] = nil
            onEvict?(last.key, last.value)
        }
    }

    @discardableResult
    func remove(_ key: Key) -> Value? {
        guard let node = map.removeValue(forKey: key) else { return nil }
        unlink(node)
        return node.value
    }

    /// Keys from most to least recently used.
    var keys: [Key] {
        var out: [Key] = []
        var cur = head
        while let n = cur {
            out.append(n.key)
            cur = n.next
        }
        return out
    }

    /// Keys from least to most recently used, following the weak back-pointers.
    var keysFromTail: [Key] {
        var out: [Key] = []
        var cur = tail
        while let n = cur {
            out.append(n.key)
            cur = n.prev
        }
        return out
    }

    var description: String {
        let items = keys.map { k in "\(k)=\(map[k]!.value)" }
        return "LRU(\(count)/\(capacity))[" + items.joined(separator: ", ") + "]"
    }

    private func pushFront(_ node: Node) {
        node.next = head
        node.prev = nil
        head?.prev = node
        head = node
        if tail == nil { tail = node }
    }

    private func unlink(_ node: Node) {
        let p = node.prev
        let n = node.next
        if let p { p.next = n } else { head = n }
        if let n { n.prev = p } else { tail = p }
        node.next = nil
        node.prev = nil
    }

    private func moveToFront(_ node: Node) {
        if head === node { return }
        unlink(node)
        pushFront(node)
    }
}
