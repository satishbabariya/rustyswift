// fannkuch-redux: permutations and prefix reversals on small Int arrays (Benchmarks Game).
func fannkuch(_ n: Int) -> (checksum: Int, maxFlips: Int) {
    var perm1 = Array(0..<n)
    var perm = [Int](repeating: 0, count: n)
    var count = [Int](repeating: 0, count: n)
    var maxFlips = 0
    var checksum = 0
    var permCount = 0
    var r = n
    while true {
        while r != 1 {
            count[r - 1] = r
            r -= 1
        }
        for i in 0..<n {
            perm[i] = perm1[i]
        }
        var flips = 0
        var k = perm[0]
        while k != 0 {
            var i = 0
            var j = k
            while i < j {
                perm.swapAt(i, j)
                i += 1
                j -= 1
            }
            flips += 1
            k = perm[0]
        }
        if flips > maxFlips {
            maxFlips = flips
        }
        checksum += permCount % 2 == 0 ? flips : -flips
        while true {
            if r == n {
                return (checksum, maxFlips)
            }
            let first = perm1[0]
            for i in 0..<r {
                perm1[i] = perm1[i + 1]
            }
            perm1[r] = first
            count[r] -= 1
            if count[r] > 0 {
                break
            }
            r += 1
        }
        permCount += 1
    }
}

let n = 11
let result = fannkuch(n)
print(result.checksum)
print("Pfannkuchen(\(n)) = \(result.maxFlips)")
