// Dynamic programming over arrays of characters: longest common subsequence with
// reconstruction, Levenshtein edit distance, coin-change counting, and a checked factorial
// that reports overflow with multipliedReportingOverflow.
func lcs(_ a: String, _ b: String) -> String {
    let x = Array(a)
    let y = Array(b)
    var dp = Array(repeating: Array(repeating: 0, count: y.count + 1), count: x.count + 1)
    for i in 0..<x.count {
        for j in 0..<y.count {
            if x[i] == y[j] {
                dp[i + 1][j + 1] = dp[i][j] + 1
            } else {
                dp[i + 1][j + 1] = max(dp[i][j + 1], dp[i + 1][j])
            }
        }
    }
    var i = x.count
    var j = y.count
    var out: [Character] = []
    while i > 0 && j > 0 {
        if x[i - 1] == y[j - 1] {
            out.append(x[i - 1])
            i -= 1
            j -= 1
        } else if dp[i - 1][j] >= dp[i][j - 1] {
            i -= 1
        } else {
            j -= 1
        }
    }
    return String(out.reversed())
}

func editDistance(_ a: String, _ b: String) -> Int {
    let x = Array(a)
    let y = Array(b)
    var prev = Array(0...y.count)
    for i in 0..<x.count {
        var cur = [i + 1]
        for j in 0..<y.count {
            if x[i] == y[j] {
                cur.append(prev[j])
            } else {
                cur.append(1 + min(prev[j], prev[j + 1], cur[j]))
            }
        }
        prev = cur
    }
    return prev[y.count]
}

func coinWays(_ amount: Int, _ coins: [Int]) -> Int {
    var ways = Array(repeating: 0, count: amount + 1)
    ways[0] = 1
    for c in coins {
        if c > amount {
            continue
        }
        for v in c...amount {
            ways[v] += ways[v - c]
        }
    }
    return ways[amount]
}

func checkedFactorial(_ n: Int) -> Int? {
    var acc = 1
    for k in stride(from: 2, through: n, by: 1) {
        let (r, overflow) = acc.multipliedReportingOverflow(by: k)
        if overflow {
            return nil
        }
        acc = r
    }
    return acc
}

print(lcs("ABCBDAB", "BDCABA"))
print(editDistance("kitten", "sitting"), editDistance("", "abc"), editDistance("flaw", "lawn"))
print(coinWays(10, [1, 2, 5]), coinWays(3, [2]), coinWays(0, [1]))
for n in [5, 20, 21] {
    if let f = checkedFactorial(n) {
        print("\(n)! = \(f)")
    } else {
        print("\(n)! overflows")
    }
}
