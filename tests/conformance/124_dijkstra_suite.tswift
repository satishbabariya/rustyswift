// A graph algorithm suite: a generic binary min-heap, Dijkstra with path reconstruction,
// breadth-first hop counts, and Kahn's topological sort with deterministic tie-breaking.
// Ownership: node names used after a call are passed as `copy` (valid Swift 5.9+ on locals).
struct MinHeap<T: Comparable> {
    private var items: [T] = []

    var isEmpty: Bool { items.isEmpty }
    var count: Int { items.count }

    mutating func push(_ x: T) {
        items.append(x)
        var i = items.count - 1
        while i > 0 {
            let parent = (i - 1) / 2
            if items[i] < items[parent] {
                items.swapAt(i, parent)
                i = parent
            } else {
                break
            }
        }
    }

    mutating func pop() -> T? {
        if items.isEmpty {
            return nil
        }
        items.swapAt(0, items.count - 1)
        let top = items.removeLast()
        var i = 0
        while true {
            let l = 2 * i + 1
            let r = l + 1
            var smallest = i
            if l < items.count && items[l] < items[smallest] { smallest = l }
            if r < items.count && items[r] < items[smallest] { smallest = r }
            if smallest == i { break }
            items.swapAt(i, smallest)
            i = smallest
        }
        return top
    }
}

struct Edge {
    let to: String
    let weight: Int
}

struct QItem: Comparable {
    let dist: Int
    let node: String

    static func < (a: QItem, b: QItem) -> Bool {
        a.dist != b.dist ? a.dist < b.dist : a.node < b.node
    }
}

struct Graph {
    var adj: [String: [Edge]] = [:]
    var nodes: Set<String> = []

    mutating func add(_ from: String, _ to: String, _ w: Int) {
        nodes.insert(copy from)
        nodes.insert(copy to)
        adj[from, default: []].append(Edge(to: to, weight: w))
    }

    func neighbors(_ n: borrowing String) -> [Edge] {
        adj[copy n] ?? []
    }

    func dijkstra(from source: String) -> (dist: [String: Int], prev: [String: String]) {
        var dist: [String: Int] = [copy source: 0]
        var prev: [String: String] = [:]
        var heap = MinHeap<QItem>()
        heap.push(QItem(dist: 0, node: source))
        while let item = heap.pop() {
            let node = item.node
            if item.dist > dist[copy node, default: Int.max] {
                continue
            }
            for e in neighbors(node) {
                let nd = item.dist + e.weight
                let to = e.to
                if nd < dist[copy to, default: Int.max] {
                    dist[copy to] = nd
                    prev[copy to] = copy node
                    heap.push(QItem(dist: nd, node: to))
                }
            }
        }
        return (dist, prev)
    }

    func hops(from source: String) -> [String: Int] {
        var seen: [String: Int] = [copy source: 0]
        var queue = [source]
        var head = 0
        while head < queue.count {
            let n = queue[head]
            head += 1
            for e in neighbors(n) {
                let to = e.to
                if seen[copy to] == nil {
                    seen[copy to] = seen[copy n]! + 1
                    queue.append(to)
                }
            }
        }
        return seen
    }

    func topoSort() -> [String]? {
        var indegree: [String: Int] = [:]
        for n in nodes.sorted() {
            indegree[n] = 0
        }
        for from in adj.keys.sorted() {
            for e in neighbors(from) {
                indegree[e.to]! += 1
            }
        }
        var ready = MinHeap<String>()
        for n in indegree.keys.sorted() where indegree[copy n]! == 0 {
            ready.push(n)
        }
        var order: [String] = []
        while let n = ready.pop() {
            order.append(n)
            for e in neighbors(n) {
                let to = e.to
                indegree[copy to]! -= 1
                if indegree[copy to]! == 0 {
                    ready.push(to)
                }
            }
        }
        return order.count == nodes.count ? order : nil
    }
}

func path(to target: String, _ prev: borrowing [String: String]) -> String {
    var out = [target]
    var cur = out[0]
    while let p = prev[cur] {
        out.append(p)
        cur = p
    }
    return out.reversed().joined(separator: "->")
}

var g = Graph()
let edges: [(String, String, Int)] = [
    ("A", "B", 4), ("A", "C", 2), ("B", "C", 5), ("B", "D", 10), ("C", "E", 3),
    ("E", "D", 4), ("D", "F", 11), ("E", "F", 20), ("G", "F", 1),
]
for (a, b, w) in edges {
    g.add(a, b, w)
}
let (dist, prev) = g.dijkstra(from: "A")
for n in g.nodes.sorted() {
    if let d = dist[copy n] {
        print(n, d, path(to: n, prev))
    } else {
        print(n, "unreachable")
    }
}
let h = g.hops(from: "A")
print(h.keys.sorted().map { "\($0)=\(h[$0]!)" }.joined(separator: " "))
print(g.topoSort()!.joined(separator: " "))
g.add("F", "A", 1)
print(g.topoSort() == nil, g.dijkstra(from: "G").dist["B"]!)
var heap = MinHeap<Int>()
for x in [5, 3, 9, 1, 7, 1, 8] {
    heap.push(x)
}
var drained: [Int] = []
while let x = heap.pop() {
    drained.append(x)
}
print(drained, heap.isEmpty)
