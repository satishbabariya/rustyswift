// Graph algorithms over adjacency dictionaries: breadth-first shortest path with parent links,
// a topological order by Kahn's algorithm with sorted tie-breaking, and cycle detection.
// Ownership: the graph is borrowed and the endpoints are copied where stored (valid Swift 5.9+).
func shortestPath(_ g: borrowing [String: [String]], from: String, to: String) -> [String]? {
    var parent: [String: String] = [:]
    var visited: Set<String> = [copy from]
    var queue = [from]
    var head = 0
    while head < queue.count {
        let node = queue[head]
        head += 1
        if node == to {
            var path = [copy to]
            var cur = copy to
            while let p = parent[cur] {
                path.append(p)
                cur = p
            }
            return path.reversed()
        }
        for next in g[node] ?? [] where !visited.contains(next) {
            visited.insert(next)
            parent[next] = copy node
            queue.append(next)
        }
    }
    return nil
}

func topoSort(_ g: [String: [String]]) -> [String]? {
    var indegree: [String: Int] = [:]
    for (k, vs) in copy g {
        indegree[k, default: 0] += 0
        for v in vs {
            indegree[v, default: 0] += 1
        }
    }
    var ready = indegree.filter { $0.value == 0 }.map { $0.key }.sorted()
    var order: [String] = []
    while !ready.isEmpty {
        let n = ready.removeFirst()
        order.append(copy n)
        for v in g[n] ?? [] {
            indegree[v]! -= 1
            if indegree[v] == 0 {
                ready.append(v)
                ready.sort()
            }
        }
    }
    return order.count == indegree.count ? order : nil
}

let roads = ["A": ["B", "C"], "B": ["D"], "C": ["D", "E"], "D": ["F"], "E": ["F"], "F": []]
print(shortestPath(roads, from: "A", to: "F") ?? [], shortestPath(roads, from: "D", to: "A") == nil)
let tasks = ["wake": ["shower", "coffee"], "shower": ["dress"], "coffee": ["dress"], "dress": ["leave"]]
print(topoSort(tasks) ?? [])
print(topoSort(["x": ["y"], "y": ["x"]]) == nil)
