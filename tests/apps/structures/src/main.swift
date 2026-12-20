// ---- heap and priority queue
print("== heap")
print(heapSort([9, 4, 7, 1, 8, 2, 2, 6]))
print(heapSort(["pear", "apple", "fig", "kiwi"], descending: true))
var h = Heap<Int>(by: >)
for x in [3, 17, 5, 11] { h.push(x) }
print("top", h.top ?? -1, "count", h.count)
print("drain", h.drain(), "empty", h.isEmpty)

struct Player {
    let name: String
    let score: Int
}
let players = [Player(name: "ann", score: 40), Player(name: "bob", score: 95), Player(name: "cy", score: 61),
               Player(name: "dee", score: 95), Player(name: "eve", score: 12), Player(name: "flo", score: 77)]
let best = topK(players, k: 3) { $0.score }
print("top3", best.map { "\($0.name):\($0.score)" }.joined(separator: " "))

var tasks = PriorityQueue<String, Int>()
tasks.insert("write report", priority: 3)
tasks.insert("fix outage", priority: 1)
tasks.insert("lunch", priority: 3)
tasks.insert("review", priority: 2)
while let (task, p) = tasks.popMin() {
    print("  [\(p)] \(task)")
}

let graph: [String: [Edge]] = [
    "A": [Edge(to: "B", weight: 4), Edge(to: "C", weight: 1)],
    "B": [Edge(to: "D", weight: 1)],
    "C": [Edge(to: "B", weight: 2), Edge(to: "D", weight: 5)],
    "D": [Edge(to: "E", weight: 3)],
    "E": [],
]
let (dist, prev) = dijkstra(graph, from: "A")
for node in dist.keys.sorted() {
    print("  \(node): \(dist[node]!) via \(path(to: node, previous: prev).joined(separator: "->"))")
}

// ---- LRU cache
print("== lru")
let cache = LRUCache<String, Int>(capacity: 3)
var evicted: [String] = []
cache.onEvict = { k, v in evicted.append("\(k):\(v)") }
cache.put("a", 1)
cache.put("b", 2)
cache.put("c", 3)
print(cache)
_ = cache.value(for: "a")
cache.put("d", 4)
print(cache, "evicted", evicted)
cache["b"] = 20
cache["c"] = nil
cache["e"] = 5
print(cache.keys, cache.keysFromTail)
print("b =", cache["b"] ?? -1, "zz =", cache["zz"] ?? -1)
cache.put("f", 6)
cache.put("g", 7)
print(cache, "evicted", evicted)
print("hits \(cache.hits) misses \(cache.misses)")

// a cache of objects: dropping the cache frees its nodes
final class Blob {
    let id: Int
    nonisolated(unsafe) static var live = 0
    init(id: Int) { self.id = id; Blob.live += 1 }
    deinit { Blob.live -= 1 }
}
do {
    let blobs = LRUCache<Int, Blob>(capacity: 2)
    for i in 1...4 { blobs.put(i, Blob(id: i)) }
    print("live blobs", Blob.live, "keys", blobs.keys)
}
print("live after", Blob.live)

// ---- trie
print("== trie")
var trie = Trie()
let words = ["car", "card", "care", "careful", "cart", "cat", "dog", "dot", "Card"]
for w in words { trie.insert(w) }
print("words", trie.wordCount)
print("car?", trie.contains("car"), "ca?", trie.contains("ca"), "CART?", trie.contains("CART"))
print("prefix car:", trie.countWords(withPrefix: "car"), "do:", trie.countWords(withPrefix: "do"), "x:", trie.countWords(withPrefix: "x"))
print(trie.complete("car"))
print(trie.complete("ca", limit: 3))
print(trie.complete("d"), trie.complete("z"))
var t2 = Trie()
for w in ["interstellar", "internet", "interval", "internal"] { t2.insert(w) }
print("common prefix:", t2.commonPrefix, "| empty trie:", "[" + Trie().commonPrefix + "]")
