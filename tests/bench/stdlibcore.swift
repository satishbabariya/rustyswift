// The functions that `stdlib/` defines in RustySwift (docs/design/proposals/stdlib-in-rustyswift.md)
// in hot loops: min/max/sqrt/floor/ceil, partition(by:), stride with precondition, and the Set
// algebra over Ints and Strings, with `borrow` arguments.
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

func sets(_ n: Int, _ rounds: Int) {
    var rng = Lcg(state: 13)
    var xs: [Int] = []
    var words: [String] = []
    var a = Set<Int>()
    var b = Set<Int>()
    var sa = Set<String>()
    var sb = Set<String>()
    for i in 0..<n {
        let v = rng.next() % (2 * n)
        xs.append(v)
        words.append("w\(v)")
        if i % 2 == 0 {
            a.insert(v)
            sa.insert("w\(v)")
        } else {
            b.insert(v)
            sb.insert("w\(v)")
        }
    }
    var check = 0
    for _ in 0..<rounds {
        check = check &+ a.union(borrow b).count &+ a.intersection(borrow b).count &+ a.symmetricDifference(borrow xs).count
        check = check &+ sa.union(borrow sb).count &+ sa.intersection(borrow words).count &+ sa.subtracting(borrow sb).count
        var m = copy sa
        m.formUnion(borrow words)
        m.subtract(borrow sb)
        check = check &+ m.count
        if a.isSubset(of: borrow b) { check = check &+ 1 }
        if sa.isSuperset(of: borrow sb) { check = check &+ 2 }
        if sb.isDisjoint(with: borrow words) { check = check &+ 3 }
    }
    print(check)
}

numbers(30_000_000)
partitions(1_000_000, 200)
strides(1_000_000, 100)
sets(20_000, 40)
