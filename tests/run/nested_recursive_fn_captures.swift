// Recursive nested functions that capture a function value (a closure parameter, a local
// closure, an Array of closures): the function is lent to the lifted function as inout
func walk(_ g: [Int: [Int]], from s: Int, visit: (Int) -> Void) {
    var seen = Set<Int>()
    func dfs(_ n: Int) {
        guard seen.insert(n).inserted else { return }
        visit(n)
        for m in g[n] ?? [] { dfs(m) }
    }
    dfs(s)
}
var order: [Int] = []
walk([1: [2, 3], 2: [4], 3: [4], 4: [1]], from: 1) { order.append($0) }
print(order)
func solve(_ n: Int) -> Int {
    let weight = { (i: Int) -> Int in i % 3 + 1 }
    var best = 0
    func go(_ i: Int, _ acc: Int) {
        if i == n { best = max(best, acc); return }
        go(i + 1, acc + weight(i))
        go(i + 1, acc)
    }
    go(0, 0)
    return best
}
print(solve(5))
func applyAll(_ fs: [(Int) -> Int], _ x: Int) -> Int {
    func step(_ i: Int, _ v: Int) -> Int { i == fs.count ? v : step(i + 1, fs[i](v)) }
    return step(0, x)
}
print(applyAll([{ $0 + 1 }, { $0 * 10 }], 4))
func countIf<T>(_ xs: [T], _ p: (T) -> Bool) -> Int {
    func go(_ i: Int) -> Int { i == xs.count ? 0 : (p(xs[i]) ? 1 : 0) + go(i + 1) }
    return go(0)
}
print(countIf([1, 5, 7, 2]) { $0 > 3 })
func outer(_ f: (Int) -> Int) -> Int {
    func go(_ n: Int) -> Int { n == 0 ? f(0) : go(n - 1) }
    return go(2)
}
print(outer { $0 + 1 })
