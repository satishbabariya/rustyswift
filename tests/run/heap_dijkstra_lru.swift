struct Heap<T> {
    private var a: [T] = []
    private let less: (T, T) -> Bool
    init(by less: @escaping (T, T) -> Bool) { self.less = less }
    var count: Int { a.count }
    var peek: T? { a.first }
    mutating func push(_ x: T) {
        a.append(x)
        var i = a.count - 1
        while i > 0 {
            let p = (i - 1) / 2
            if less(a[i], a[p]) { a.swapAt(i, p); i = p } else { break }
        }
    }
    mutating func pop() -> T? {
        guard !a.isEmpty else { return nil }
        a.swapAt(0, a.count - 1)
        let top = a.removeLast()
        var i = 0
        while true {
            let l = 2 * i + 1, r = l + 1
            var m = i
            if l < a.count && less(a[l], a[m]) { m = l }
            if r < a.count && less(a[r], a[m]) { m = r }
            if m == i { break }
            a.swapAt(i, m); i = m
        }
        return top
    }
}
struct Edge { let to: Int; let w: Int }
func dijkstra(_ g: [[Edge]], from s: Int) -> [Int?] {
    var dist = [Int?](repeating: nil, count: g.count)
    var h = Heap<(Int, Int)>(by: { $0.0 < $1.0 })
    dist[s] = 0
    h.push((0, s))
    while let (d, u) = h.pop() {
        if let du = dist[u], d > du { continue }
        for e in g[u] {
            let nd = d + e.w
            if dist[e.to] == nil || nd < dist[e.to]! { dist[e.to] = nd; h.push((nd, e.to)) }
        }
    }
    return dist
}
var g: [[Edge]] = Array(repeating: [], count: 5)
for (u, v, w) in [(0, 1, 4), (0, 2, 1), (2, 1, 2), (1, 3, 1), (2, 3, 5)] { g[u].append(Edge(to: v, w: w)) }
print(dijkstra(g, from: 0).map { $0.map(String.init) ?? "inf" })
var h = Heap<String>(by: >)
for w in ["m", "z", "a", "q"] { h.push(w) }
var drained: [String] = []
while let x = h.pop() { drained.append(x) }
print(drained, h.count, h.peek == nil)
struct LRU<K: Hashable, V> {
    private var order: [K] = []
    private var store: [K: V] = [:]
    let capacity: Int
    init(capacity: Int) { self.capacity = capacity }
    mutating func get(_ k: K) -> V? {
        guard let v = store[k] else { return nil }
        order.removeAll { $0 == k }; order.append(k)
        return v
    }
    mutating func put(_ k: K, _ v: V) {
        if store[k] != nil { order.removeAll { $0 == k } }
        else if store.count == capacity, let old = order.first { order.removeFirst(); store[old] = nil }
        store[k] = v; order.append(k)
    }
    var keys: [K] { order }
}
var c = LRU<String, Int>(capacity: 2)
c.put("a", 1); c.put("b", 2); _ = c.get("a"); c.put("c", 3)
print(c.keys, c.get("b") as Any, c.get("a") ?? 0)
func binarySearch<T: Comparable>(_ xs: [T], _ x: T) -> Int? {
    var lo = 0, hi = xs.count - 1
    while lo <= hi {
        let mid = lo + (hi - lo) / 2
        if xs[mid] == x { return mid } else if xs[mid] < x { lo = mid + 1 } else { hi = mid - 1 }
    }
    return nil
}
print(binarySearch([1, 3, 5, 7, 9], 7) ?? -1, binarySearch(["a", "c"], "b") == nil)
let matrix = [[1, 2, 3], [4, 5, 6]]
let transposed = (0..<3).map { c in matrix.map { $0[c] } }
print(transposed, matrix.flatMap { $0 }.filter { $0.isMultiple(of: 2) })
print(stride(from: 10, to: 0, by: -3).map { $0 }, Array(1...4).reversed().map { $0 * 2 })
