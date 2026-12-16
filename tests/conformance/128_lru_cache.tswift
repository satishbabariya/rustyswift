// An LRU cache built from classes: a generic doubly linked list of nodes (strong next, weak
// prev) plus a dictionary from keys to nodes, O(1) get/put, eviction with a callback,
// statistics, and a cache shared by two owners.
// Ownership: keys used after a call are passed as `copy`; a second reference uses `copy` (valid Swift 5.9+).
final class Node<K: Hashable, V> {
    let key: K
    var value: V
    var next: Node<K, V>?
    weak var prev: Node<K, V>?

    init(key: K, value: V) {
        self.key = key
        self.value = value
    }
}

final class LRUCache<K: Hashable, V> {
    let capacity: Int
    private var map: [K: Node<K, V>] = [:]
    private var head: Node<K, V>?
    private var tail: Node<K, V>?
    var hits = 0
    var misses = 0
    var onEvict: ((K, V) -> Void)? = nil

    init(capacity: Int) {
        self.capacity = capacity
    }

    var count: Int { map.count }

    private func unlink(_ n: Node<K, V>) {
        let p = n.prev
        let nx = n.next
        if let pn = copy p {
            pn.next = copy nx
        } else {
            head = copy nx
        }
        if let nn = copy nx {
            nn.prev = p
        } else {
            tail = p
        }
        n.next = nil
        n.prev = nil
    }

    private func pushFront(_ n: Node<K, V>) {
        n.next = head
        n.prev = nil
        if let h = head {
            h.prev = n
        } else {
            tail = copy n
        }
        head = n
    }

    func get(_ key: K) -> V? {
        guard let n = map[key] else {
            misses += 1
            return nil
        }
        hits += 1
        unlink(copy n)
        pushFront(copy n)
        return n.value
    }

    func put(_ key: K, _ value: V) {
        if let n = map[copy key] {
            n.value = value
            unlink(copy n)
            pushFront(n)
            return
        }
        let n = Node(key: copy key, value: value)
        map[key] = copy n
        pushFront(n)
        if map.count > capacity, let last = tail {
            unlink(copy last)
            map[last.key] = nil
            if let f = onEvict {
                f(last.key, last.value)
            }
        }
    }

    func keysByRecency() -> [K] {
        var out: [K] = []
        var cur = head
        while let c = cur {
            out.append(c.key)
            cur = c.next
        }
        return out
    }

    func keysOldestFirst() -> [K] {
        var out: [K] = []
        var cur = tail
        while let c = cur {
            out.append(c.key)
            cur = c.prev
        }
        return out
    }
}

let cache = LRUCache<String, Int>(capacity: 3)
cache.onEvict = { k, v in
    print("evict \(k)=\(v)")
}
cache.put("a", 1)
cache.put("b", 2)
cache.put("c", 3)
print(cache.keysByRecency(), cache.get("a") ?? -1)
cache.put("d", 4)
print(cache.keysByRecency(), cache.keysOldestFirst())
print(cache.get("b") ?? -1, cache.get("c") ?? -1)
cache.put("a", 10)
cache.put("e", 5)
print(cache.keysByRecency(), cache.count)
let shared = copy cache
shared.put("f", 6)
print(cache.keysByRecency(), cache.get("a")!, cache.hits, cache.misses)

func lookup(_ n: Int, _ squares: borrowing LRUCache<Int, [Int]>, _ computed: inout Int) -> [Int] {
    if let v = squares.get(n) {
        return v
    }
    computed += 1
    let v = (1...n).map { $0 * $0 }
    squares.put(n, copy v)
    return v
}
let squares = LRUCache<Int, [Int]>(capacity: 2)
var computed = 0
print(lookup(3, squares, &computed), lookup(4, squares, &computed), lookup(3, squares, &computed))
print(lookup(5, squares, &computed), lookup(4, squares, &computed))
print(computed, squares.hits, squares.misses, squares.keysOldestFirst())
