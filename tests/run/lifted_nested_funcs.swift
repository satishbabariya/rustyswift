// recursive nested functions that capture the enclosing function's variables
protocol Graph {
    associatedtype Node: Hashable
    func neighbors(_ n: Node) -> [Node]
}
struct DepGraph: Graph {
    var edges: [String: [String]]
    func neighbors(_ n: String) -> [String] { edges[n] ?? [] }
}
func topoSort<G: Graph>(_ g: G, roots: [G.Node]) -> [G.Node] {
    var seen = Set<G.Node>()
    var out: [G.Node] = []
    func visit(_ n: G.Node) {
        if seen.contains(n) { return }
        seen.insert(n)
        for m in g.neighbors(n) { visit(m) }
        out.append(n)
    }
    for r in roots { visit(r) }
    return out
}
let g = DepGraph(edges: ["app": ["net", "ui"], "ui": ["core"], "net": ["core", "tls"], "tls": ["core"]])
print(topoSort(g, roots: ["app"]))

func fibCalls(_ n: Int) -> (Int, Int) {
    var calls = 0
    var memo: [Int: Int] = [:]
    func fib(_ k: Int) -> Int {
        calls += 1
        if k < 2 { return k }
        if let v = memo[k] { return v }
        let v = fib(k - 1) + fib(k - 2)
        memo[k] = v
        return v
    }
    let r = fib(n)
    return (r, calls)
}
print(fibCalls(30))

struct Counter { var hits = 0; mutating func hit() { hits += 1 } }
enum ParseError: Error { case tooDeep(Int) }
func depth(_ s: String, limit: Int) throws -> Int {
    let chars = Array(s)
    var i = 0
    var counter = Counter()
    func group(_ level: Int) throws -> Int {
        counter.hit()
        if level > limit { throw ParseError.tooDeep(level) }
        var best = level
        while i < chars.count {
            let c = chars[i]
            i += 1
            if c == "(" { best = max(best, try group(level + 1)) } else if c == ")" { return best }
        }
        return best
    }
    let d = try group(0)
    print("groups", counter.hits)
    return d
}
print(try depth("(()(()))()", limit: 5))
do { _ = try depth("((((x))))", limit: 2) } catch { print("error:", error) }

func permutations(_ xs: [Int]) -> [[Int]] {
    var result: [[Int]] = []
    var current: [Int] = []
    var used = Array(repeating: false, count: xs.count)
    func go() {
        if current.count == xs.count { result.append(current); return }
        for i in 0..<xs.count where !used[i] {
            used[i] = true
            current.append(xs[i])
            go()
            current.removeLast()
            used[i] = false
        }
    }
    go()
    return result
}
print(permutations([1, 2, 3]))
