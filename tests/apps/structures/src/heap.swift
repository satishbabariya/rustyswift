/// A binary heap ordered by a comparison: `areInIncreasingOrder(a, b)` puts `a` nearer the top.
struct Heap<Element> {
    private var storage: [Element] = []
    private let areInIncreasingOrder: (Element, Element) -> Bool

    init(by areInIncreasingOrder: @escaping (Element, Element) -> Bool) {
        self.areInIncreasingOrder = areInIncreasingOrder
    }

    init<S: Sequence>(_ items: S, by areInIncreasingOrder: @escaping (Element, Element) -> Bool) where S.Element == Element {
        self.areInIncreasingOrder = areInIncreasingOrder
        storage = Array(items)
        var i = storage.count / 2 - 1
        while i >= 0 {
            siftDown(from: i)
            i -= 1
        }
    }

    var count: Int { storage.count }
    var isEmpty: Bool { storage.isEmpty }
    var top: Element? { storage.first }

    mutating func push(_ e: Element) {
        storage.append(e)
        siftUp(from: storage.count - 1)
    }

    @discardableResult
    mutating func pop() -> Element? {
        guard !storage.isEmpty else { return nil }
        storage.swapAt(0, storage.count - 1)
        let e = storage.removeLast()
        if !storage.isEmpty { siftDown(from: 0) }
        return e
    }

    private mutating func siftUp(from index: Int) {
        var child = index
        while child > 0 {
            let parent = (child - 1) / 2
            if areInIncreasingOrder(storage[child], storage[parent]) {
                storage.swapAt(child, parent)
                child = parent
            } else {
                return
            }
        }
    }

    private mutating func siftDown(from index: Int) {
        var parent = index
        while true {
            let left = 2 * parent + 1
            let right = left + 1
            var best = parent
            if left < storage.count && areInIncreasingOrder(storage[left], storage[best]) { best = left }
            if right < storage.count && areInIncreasingOrder(storage[right], storage[best]) { best = right }
            if best == parent { return }
            storage.swapAt(parent, best)
            parent = best
        }
    }

    /// Empties the heap in order.
    mutating func drain() -> [Element] {
        var out: [Element] = []
        while let e = pop() { out.append(e) }
        return out
    }
}

/// A min-priority queue of values with priorities.
struct PriorityQueue<Value, Priority: Comparable> {
    private struct Entry {
        let value: Value
        let priority: Priority
        let order: Int
    }
    private var heap = Heap<Entry>(by: { a, b in
        a.priority < b.priority || (a.priority == b.priority && a.order < b.order)
    })
    private var next = 0

    var isEmpty: Bool { heap.isEmpty }
    var count: Int { heap.count }

    mutating func insert(_ value: Value, priority: Priority) {
        heap.push(Entry(value: value, priority: priority, order: next))
        next += 1
    }

    mutating func popMin() -> (value: Value, priority: Priority)? {
        guard let e = heap.pop() else { return nil }
        return (e.value, e.priority)
    }
}

func heapSort<T: Comparable>(_ xs: [T], descending: Bool = false) -> [T] {
    let order: (T, T) -> Bool = descending ? { $0 > $1 } : { $0 < $1 }
    var h = Heap(xs, by: order)
    return h.drain()
}

func topK<T>(_ xs: [T], k: Int, by key: (T) -> Int) -> [T] {
    // a min-heap of the k largest so far
    var h = Heap<(Int, Int)>(by: { $0.0 < $1.0 || ($0.0 == $1.0 && $0.1 > $1.1) })
    for (i, x) in xs.enumerated() {
        h.push((key(x), i))
        if h.count > k { h.pop() }
    }
    return h.drain().reversed().map { xs[$0.1] }
}

struct Edge {
    let to: String
    let weight: Int
}

/// Shortest distances from `source`, and the path to each node.
func dijkstra(_ graph: [String: [Edge]], from source: String) -> (distances: [String: Int], previous: [String: String]) {
    var dist: [String: Int] = [source: 0]
    var prev: [String: String] = [:]
    var queue = PriorityQueue<String, Int>()
    queue.insert(source, priority: 0)
    while let (node, d) = queue.popMin() {
        if let best = dist[node], d > best { continue }
        for e in graph[node] ?? [] {
            let nd = d + e.weight
            if dist[e.to].map({ nd < $0 }) ?? true {
                dist[e.to] = nd
                prev[e.to] = node
                queue.insert(e.to, priority: nd)
            }
        }
    }
    return (dist, prev)
}

func path(to target: String, previous: [String: String]) -> [String] {
    var out = [target]
    var cur = target
    while let p = previous[cur] {
        out.append(p)
        cur = p
    }
    return out.reversed()
}
