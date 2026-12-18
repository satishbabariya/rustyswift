// A generic class names itself without arguments inside its body (`Node?` in `Node<Key, Value>`);
// `x as Any` prints an optional; a program's `extension Sequence` methods are typed on Arrays,
// Sets and Dictionaries.
final class Node<Key: Hashable, Value> {
    let key: Key
    var value: Value
    var prev: Node?
    var next: Node?
    init(key: Key, value: Value) { self.key = key; self.value = value }
    func linked(to other: Node) -> Node {
        next = other
        other.prev = self
        return other
    }
}

final class LRUCache<Key: Hashable, Value> {
    private let capacity: Int
    private var map: [Key: Node<Key, Value>] = [:]
    private var head: Node<Key, Value>?
    private var tail: Node<Key, Value>?
    private(set) var evictions = 0

    init(capacity: Int) { self.capacity = capacity }

    var count: Int { map.count }

    func get(_ key: Key) -> Value? {
        guard let node = map[key] else { return nil }
        unlink(node)
        insertFront(node)
        return node.value
    }

    func put(_ key: Key, _ value: Value) {
        if let node = map[key] {
            node.value = value
            unlink(node)
            insertFront(node)
            return
        }
        let node = Node(key: key, value: value)
        map[key] = node
        insertFront(node)
        if map.count > capacity, let last = tail {
            unlink(last)
            map[last.key] = nil
            evictions += 1
        }
    }

    private func insertFront(_ node: Node<Key, Value>) {
        node.next = head
        node.prev = nil
        head?.prev = node
        head = node
        if tail == nil { tail = node }
    }

    private func unlink(_ node: Node<Key, Value>) {
        if let p = node.prev { p.next = node.next } else { head = node.next }
        if let n = node.next { n.prev = node.prev } else { tail = node.prev }
        node.prev = nil
        node.next = nil
    }

    var keys: [Key] {
        var out: [Key] = []
        var n = head
        while let node = n {
            out.append(node.key)
            n = node.next
        }
        return out
    }
}

extension Sequence {
    func counted<K: Hashable>(by key: (Element) -> K) -> [K: Int] {
        var out: [K: Int] = [:]
        for e in self { out[key(e), default: 0] += 1 }
        return out
    }
    func tally() -> [Int: Int] { [1: 2, 3: 1] }
}

func wordFrequencies(_ text: String) -> [(String, Int)] {
    let words = text.lowercased()
        .split(whereSeparator: { !$0.isLetter })
        .map(String.init)
    return words.counted(by: { $0 })
        .sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }
        .map { ($0.key, $0.value) }
}

let cache = LRUCache<String, Int>(capacity: 2)
cache.put("a", 1)
cache.put("b", 2)
_ = cache.get("a")
cache.put("c", 3)
print(cache.keys, cache.get("b") as Any, cache.get("a") as Any, cache.evictions, cache.count)

let n = Node(key: 1, value: "one").linked(to: Node(key: 2, value: "two"))
print(n.key, n.prev?.value ?? "-")

for (w, c) in wordFrequencies("The cat and the hat. The END, and fin!").prefix(3) {
    print(w, c)
}
print(["x", "y"].tally().sorted { $0.value < $1.value }.map { $0.key })
print(Set([3, 1, 3]).counted(by: { $0 % 2 }).sorted { $0.key < $1.key }.map { "\($0.key):\($0.value)" })
print(["k": 1, "j": 2].counted(by: { $0.value > 1 }).sorted { !$0.key && $1.key }.map { $0.value })
