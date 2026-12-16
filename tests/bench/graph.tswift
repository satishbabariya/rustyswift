// dictionary and set workload: a random graph as [Int: [Int]], components found with a
// worklist and a Set of visited nodes, and degree statistics in another dictionary.
var seed = 7
func next() -> Int {
    seed = (seed &* 1103515245 &+ 12345) & 0x7fffffff
    return seed >> 8
}

let nodes = 600_000
let edges = 900_000
var adjacency: [Int: [Int]] = [:]
for _ in 0..<edges {
    let a = next() % nodes
    let b = next() % nodes
    adjacency[a, default: []].append(b)
    adjacency[b, default: []].append(a)
}

var visited = Set<Int>()
var sizes: [Int: Int] = [:]
var components = 0
for start in 0..<nodes {
    if visited.contains(start) {
        continue
    }
    components += 1
    visited.insert(start)
    var stack = [start]
    var size = 0
    while let node = stack.popLast() {
        size += 1
        for other in adjacency[node, default: []] {
            if !visited.contains(other) {
                visited.insert(other)
                stack.append(other)
            }
        }
    }
    sizes[size, default: 0] += 1
}

var degrees: [Int: Int] = [:]
for (_, list) in adjacency {
    degrees[list.count, default: 0] += 1
}
let largest = sizes.keys.max() ?? 0
print("components: \(components), largest: \(largest), singletons: \(sizes[1] ?? 0)")
for d in degrees.keys.sorted().prefix(6) {
    print("degree \(d): \(degrees[d]!)")
}
