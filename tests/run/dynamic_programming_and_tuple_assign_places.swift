// dynamic programming + memo + 2D arrays + inout
func lcs(_ a: String, _ b: String) -> String {
    let x = Array(a), y = Array(b)
    var dp = Array(repeating: Array(repeating: 0, count: y.count + 1), count: x.count + 1)
    for i in 1...x.count { for j in 1...y.count { dp[i][j] = x[i-1] == y[j-1] ? dp[i-1][j-1] + 1 : max(dp[i-1][j], dp[i][j-1]) } }
    var i = x.count, j = y.count, out: [Character] = []
    while i > 0 && j > 0 { if x[i-1] == y[j-1] { out.append(x[i-1]); i -= 1; j -= 1 } else if dp[i-1][j] >= dp[i][j-1] { i -= 1 } else { j -= 1 } }
    return String(out.reversed())
}
func editDistance(_ a: String, _ b: String) -> Int {
    let x = Array(a.utf8), y = Array(b.utf8)
    var prev = Array(0...y.count)
    for i in 1...x.count {
        var cur = [i] + Array(repeating: 0, count: y.count)
        for j in 1...y.count { cur[j] = min(prev[j] + 1, cur[j-1] + 1, prev[j-1] + (x[i-1] == y[j-1] ? 0 : 1)) }
        prev = cur
    }
    return prev[y.count]
}
final class Memo { var cache: [Int: Int] = [:]; var calls = 0
    func ways(_ n: Int, _ coins: [Int]) -> Int {
        var dp = [1] + Array(repeating: 0, count: n)
        for c in coins where c <= n { for v in c...n { dp[v] += dp[v - c] } }
        return dp[n]
    }
    func collatz(_ n: Int) -> Int { calls += 1; if n == 1 { return 0 }; if let v = cache[n] { return v }
        let r = 1 + collatz(n % 2 == 0 ? n / 2 : 3 * n + 1); cache[n] = r; return r }
}
func knapsack(_ items: [(w: Int, v: Int)], cap: Int) -> (Int, [Int]) {
    var best = Array(repeating: Array(repeating: 0, count: cap + 1), count: items.count + 1)
    for (i, it) in items.enumerated() { for c in 0...cap { best[i+1][c] = best[i][c]; if it.w <= c { best[i+1][c] = max(best[i+1][c], best[i][c - it.w] + it.v) } } }
    var c = cap, chosen: [Int] = []
    for i in stride(from: items.count, to: 0, by: -1) where best[i][c] != best[i-1][c] { chosen.append(i - 1); c -= items[i-1].w }
    return (best[items.count][cap], chosen.reversed())
}
func rotate(_ m: inout [[Int]]) { let n = m.count; for i in 0..<n { for j in i+1..<n { (m[i][j], m[j][i]) = (m[j][i], m[i][j]) } }; for i in 0..<n { m[i].reverse() } }
print(lcs("AGGTAB", "GXTXAYB"), editDistance("kitten", "sitting"), editDistance("", "abc".isEmpty ? "" : "a"))
let m = Memo(); print(m.ways(100, [1, 5, 10, 25]), (1...30).map { m.collatz($0) }.max()!, m.calls < 400)
print(knapsack([(1, 1), (3, 4), (4, 5), (5, 7)], cap: 7))
var grid0 = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]; rotate(&grid0); print(grid0)
struct P { var x = 1, y = 2 }
final class C { var a = "a", b = "b"; var xs = [1, 2, 3] }
var p = P(); (p.x, p.y) = (p.y, p.x)
let c = C(); (c.a, c.b) = (c.b, c.a); (c.xs[0], c.xs[2]) = (c.xs[2], c.xs[0])
var d = ["k": 1]; var n = 0
(d["k"], n, _) = (5, 7, 9)
print(p.x, p.y, c.a, c.b, c.xs, d, n)
