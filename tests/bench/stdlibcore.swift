// The functions that `stdlib/` defines in RustySwift (docs/design/proposals/stdlib-in-rustyswift.md)
// in hot loops: min/max/sqrt/floor/ceil, partition(by:), and stride with precondition.
struct Lcg {
    var state: Int
    mutating func next() -> Int {
        state = state &* 6364136223846793005 &+ 1442695040888963407
        return (state >> 33) & 0xffff
    }
}

func numbers(_ n: Int) {
    var rng = Lcg(state: 7)
    var lo = Int.max
    var hi = Int.min
    var spread = 0
    var acc = 0.0
    for _ in 0..<n {
        let a = rng.next()
        let b = rng.next()
        let c = rng.next()
        lo = min(lo, a)
        hi = max(hi, b)
        spread = spread &+ max(a, b, c) &- min(a, b, c, hi)
        let d = Double(a)
        acc += sqrt(d) + floor(d / 3.0) - ceil(d / 7.0) + min(d, 100.0)
    }
    print(lo, hi, spread, acc)
}

func partitions(_ n: Int, _ rounds: Int) {
    var rng = Lcg(state: 11)
    var xs: [Int] = []
    for _ in 0..<n {
        xs.append(rng.next())
    }
    var check = 0
    for r in 0..<rounds {
        let pivot = (r * 7919) & 0xffff
        let p = xs.partition(by: { $0 >= pivot })
        check = check &+ p &+ xs[p / 2]
    }
    print(check)
}

func strides(_ n: Int, _ rounds: Int) {
    var total = 0
    for r in 1...rounds {
        for i in stride(from: 0, to: n, by: r) {
            precondition(i < n, "out of range")
            total = total &+ i
        }
        for i in stride(from: n, through: 0, by: -r) {
            total = total &- i / 2
        }
    }
    var acc = 0.0
    for x in stride(from: 0.0, through: Double(n), by: 0.5) {
        acc += x
    }
    print(total, acc)
}

numbers(30_000_000)
partitions(1_000_000, 200)
strides(1_000_000, 100)
